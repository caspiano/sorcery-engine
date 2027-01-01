//! Boards and moves shared by the card FAQ tests.
pub use sorcery_engine::StaticScriptRegistry;
pub use sorcery_engine::cards::{CardId, Keywords, card_by_name};
pub use sorcery_engine::effects::summon_token_at;
pub use sorcery_engine::engine::{
    Action, Activation, AttackTarget, CastSource, CemeteryCard, DeckChoice, DeckSpec, Picks, apply_action_with, create_game_in_format,
};
pub use sorcery_engine::grid::{Loc, Region, Region::{Surface, Underground, Underwater, Void}};
pub use sorcery_engine::state::{Artifact, Aura, GameFormat, GameState, Phase, Site, Unit};
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::ecs::query::{View, validate_world};

pub fn card(name: &str) -> CardId {
    card_by_name(name).unwrap_or_else(|| panic!("unknown card {name}"))
}

pub fn at(sq: u8, region: Region) -> Loc {
    Loc { sq, region }
}

/// Player 0's main phase with empty hands, 20 extra mana each and the Avatars on squares 2 and 17.
/// Player 0 has every site but 15 to 19. Site `sq` is a Valley, Pond, Wasteland or Spire by `sq % 4`.
pub fn realm() -> GameState {
    realm_for("Sorcerer", "Sorcerer")
}

pub fn realm_for(first: &str, second: &str) -> GameState {
    let deck = |avatar| DeckSpec {
        avatar: card(avatar), atlas: vec![card("Valley"); 15], spellbook: vec![card("Foot Soldier"); 30], collection: vec![],
    };
    let mut state = create_game_in_format([deck(first), deck(second)], 17, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for sq in 0..20 {
        site(&mut state, sq, u8::from(sq >= 15), ["Valley", "Pond", "Wasteland", "Spire"][usize::from(sq % 4)]);
    }
    for (player, sq) in [(0, 2), (1, 17)] {
        state.players[player].hand.clear();
        let avatar = state.players[player].avatar_unit_id;
        unit_mut(&mut state, avatar).sq = sq;
        state.gain_mana(player as u8, 20);
    }
    state
}

pub fn site(state: &mut GameState, sq: u8, player: u8, name: &str) {
    state.sites[usize::from(sq)] = Some(Site::played(card(name), player, sq));
}

pub fn void(state: &mut GameState, squares: &[u8]) {
    for &sq in squares { state.sites[usize::from(sq)] = None; }
}

/// A minion that has been in the realm since before this turn.
pub fn put(state: &mut GameState, name: &str, player: u8, place: Loc) -> u16 {
    let id = summon_token_at(state, name, player, place.sq, place.region).unwrap();
    unit_mut(state, id).entered_turn = 1;
    id
}

pub fn artifact(state: &mut GameState, name: &str, player: u8, place: Loc, bearer: Option<u16>) -> u16 {
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id, card: card(name), owner: player, controller: player, sq: place.sq, region: place.region, carried_by: bearer, tapped: false, facing: 0,
    });
    id
}

pub fn avatar(state: &GameState, player: u8) -> u16 {
    state.players[usize::from(player)].avatar_unit_id
}

#[track_caller]
pub fn unit(state: &GameState, id: u16) -> &Unit {
    &state.units[state.unit_index(id).expect("unit in the realm")]
}

#[track_caller]
pub fn unit_mut(state: &mut GameState, id: u16) -> &mut Unit {
    let index = state.unit_index(id).expect("unit in the realm");
    &mut state.units[index]
}

pub fn alive(state: &GameState, id: u16) -> bool {
    sorcery_engine::effects::unit_is_alive(state, id)
}

/// The newest unit with this name.
#[track_caller]
pub fn named(state: &GameState, name: &str) -> u16 {
    state.units.iter().filter(|unit| unit.card == card(name)).map(|unit| unit.id).max().unwrap_or_else(|| panic!("no {name} in the realm"))
}

pub fn offers(state: &GameState, player: u8) -> Vec<Action> {
    expand_actions_with(state, player, &StaticScriptRegistry::build())
}

/// Take an offered action, and check that the realm is still sound.
#[track_caller]
pub fn act(state: &mut GameState, player: u8, action: Action) {
    let offered = offers(state, player);
    assert!(offered.contains(&action), "{action:?} isn't offered: {offered:?}");
    apply_action_with::<true, _>(state, player, action, &StaticScriptRegistry::build(), &mut vec![]).unwrap();
    assert!(validate_world(View::new(state)).is_ok());
}

/// Move a unit by the shortest route. The route itself is only offered where a card on the way could react to it.
#[track_caller]
pub fn walk(state: &mut GameState, player: u8, unit_id: u16, dest: Loc) {
    let direct = Action::MoveUnit { unit_id, dest };
    let offered = offers(state, player);
    if offered.contains(&direct) { return act(state, player, direct); }
    let routes: Vec<_> = offered.into_iter().filter_map(|action| match action {
        Action::MoveByPath { unit_id: mover, path, attack: None } if mover == unit_id && path.steps().last() == Some(dest) => {
            Some((path.steps().count(), action))
        }
        _ => None,
    }).collect();
    let shortest = routes.iter().map(|&(steps, _)| steps).min().unwrap_or_else(|| panic!("no route to {dest:?}"));
    let found: Vec<_> = routes.iter().filter(|&&(steps, _)| steps == shortest).collect();
    assert_eq!(found.len(), 1, "{found:?}");
    act(state, player, found[0].1);
}

/// Take the only offered action that fits.
#[track_caller]
pub fn act_on(state: &mut GameState, player: u8, fits: impl Fn(&Action) -> bool) {
    let offered = offers(state, player);
    let found: Vec<_> = offered.iter().copied().filter(|action| fits(action)).collect();
    assert_eq!(found.len(), 1, "{found:?} fit among {offered:?}");
    act(state, player, found[0]);
}

/// Put a card in hand as the only one there.
pub fn hold(state: &mut GameState, player: u8, name: &str) {
    state.players[usize::from(player)].hand = vec![card(name)];
}

pub fn cast_minion(state: &mut GameState, name: &str, place: Loc) -> u16 {
    hold(state, 0, name);
    act(state, 0, Action::CastMinion { hand_idx: 0, sq: place.sq, region: place.region });
    named(state, name)
}

/// Cast a Magic from player 0's Avatar.
#[track_caller]
pub fn cast_magic(state: &mut GameState, name: &str, target_sq: Option<u8>, target_unit: Option<u16>) {
    hold(state, 0, name);
    let caster_id = avatar(state, 0);
    act(state, 0, Action::CastMagic { hand_idx: 0, caster_id, target_sq, target_unit });
}

pub fn cast_aura(state: &mut GameState, name: &str, anchor_sq: u8) {
    hold(state, 0, name);
    act(state, 0, Action::CastAura { hand_idx: 0, anchor_sq });
}

/// Apply what follows from the board as it stands, such as deaths and drowning.
pub fn settle(state: &mut GameState) {
    sorcery_engine::engine::check_state_based_with::<false, _>(state, &StaticScriptRegistry::build(), &mut vec![]);
}

/// End the turn and draw a spell, up to the next player's main phase.
pub fn pass_turn(state: &mut GameState) {
    let player = state.active_player;
    act(state, player, Action::EndTurn);
    act(state, 1 - player, Action::DrawChoice { deck: DeckChoice::Spellbook });
}
