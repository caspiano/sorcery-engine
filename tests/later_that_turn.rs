//! What a card did still counts after something unrelated has happened.
use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{EffectCtx, deal_damage_from_effect, kill_unit_id, summon_token_at};
use sorcery_engine::engine::{Action, Activation, DeckSpec, apply_action_with, check_state_based_with, create_game_in_format};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site, Unit};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap_or_else(|| panic!("unknown card: {name}"))
}

/// Player 0 has the turn and controls a Valley on every square but 1 and 5. Their Avatar is at 2.
fn realm() -> GameState {
    let deck = || DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![card("Valley"); 15],
        spellbook: vec![card("Foot Soldier"); 30],
        collection: vec![card("Ghoul")],
    };
    let mut state = create_game_in_format([deck(), deck()], 7, 0, GameFormat::Constructed);
    (state.phase, state.turn) = (Phase::Main, 3);
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = (![1, 5].contains(&sq)).then(|| Site::played(card("Valley"), 0, sq as u8));
    }
    for (player, sq) in [(0, 2), (1, 19)] {
        let avatar = state.players[player].avatar_unit_id;
        unit_mut(&mut state, avatar).sq = sq;
        state.players[player].hand.clear();
        state.gain_mana(player as u8, 20);
    }
    state
}

fn unit_mut(state: &mut GameState, id: u16) -> &mut Unit {
    let index = state.unit_index(id).unwrap();
    &mut state.units[index]
}

fn unit(state: &GameState, id: u16) -> Unit {
    state.units[state.unit_index(id).expect("in the realm")]
}

/// A card of its own, not a token, that can act.
fn put(state: &mut GameState, name: &str, player: u8, sq: u8) -> u16 {
    let id = summon_token_at(state, name, player, sq, Region::Surface).unwrap();
    let unit = unit_mut(state, id);
    (unit.entered_turn, unit.card) = (1, card(name));
    id
}

fn find(state: &GameState, name: &str) -> Option<Unit> {
    state.units.iter().find(|unit| unit.card == card(name)).copied()
}

fn actions(state: &GameState) -> Vec<Action> {
    expand_actions_with(state, 0, &StaticScriptRegistry::build())
}

fn act(state: &mut GameState, action: Action) {
    apply_action_with::<false, _>(state, 0, action, &StaticScriptRegistry::build(), &mut Vec::new())
        .unwrap_or_else(|error| panic!("{action:?}: {error}"));
}

/// Casts a minion in a far corner.
fn meanwhile(state: &mut GameState) {
    state.players[0].hand.insert(0, card("Eltham Townsfolk"));
    act(state, Action::CastMinion { hand_idx: 0, sq: 15, region: Region::Surface });
}

fn kill(state: &mut GameState, id: u16) {
    kill_unit_id(state, id);
    check_state_based_with::<false, _>(state, &StaticScriptRegistry::build(), &mut Vec::new());
    assert!(state.unit_index(id).is_none());
}

#[test]
fn a_hollow_one_stays_awake() {
    let mut state = realm();
    let hollow = put(&mut state, "Hollow One", 0, 7);
    let soldier = put(&mut state, "Foot Soldier", 1, 6);
    meanwhile(&mut state);
    assert!(unit(&state, hollow).is_disabled());
    kill(&mut state, soldier);
    meanwhile(&mut state);
    assert!(!unit(&state, hollow).is_disabled());
}

#[test]
fn gnarled_laborers_untap_only_once() {
    let mut state = realm();
    let laborers = put(&mut state, "Gnarled Laborers", 0, 7);
    for untaps in [true, false] {
        unit_mut(&mut state, laborers).tapped = true;
        let ctx = EffectCtx {
            source_card: card("Zap!"), source_unit: None, controller: 1, sq: 7, region: Region::Surface,
            target_unit: Some(laborers), target_sq: None,
        };
        deal_damage_from_effect(&mut state, &ctx, [(laborers, 1)]);
        assert_eq!(unit(&state, laborers).tapped, !untaps);
        meanwhile(&mut state);
    }
}

#[test]
fn a_ghoul_keeps_the_deathrite_it_was_given() {
    let mut state = realm();
    let linger = put(&mut state, "Those Who Linger", 0, 7);
    kill(&mut state, linger);
    let ghoul = find(&state, "Ghoul").expect("from the collection");
    meanwhile(&mut state);
    kill(&mut state, ghoul.id);
    assert_eq!(find(&state, "Skeleton").map(|skeleton| skeleton.sq), Some(7));
}

#[test]
fn nosferatu_returns_only_once() {
    let mut state = realm();
    let nosferatu = put(&mut state, "Nosferatu", 0, 7);
    kill(&mut state, nosferatu);
    let back = find(&state, "Nosferatu").expect("resummoned");
    meanwhile(&mut state);
    kill(&mut state, back.id);
    assert_eq!(find(&state, "Nosferatu").map(|unit| unit.id), None);
    assert!(state.players[0].banished.contains(&card("Nosferatu")));
}

#[test]
fn frontier_settlers_never_get_their_ability_back() {
    let mut state = realm();
    let settlers = put(&mut state, "Frontier Settlers", 0, 6);
    let play = |id: u16| move |action: &Action| matches!(action, Action::ActivateAbility { source_id, ability: Activation::PlayAtlas { .. } } if *source_id == id);
    let first = actions(&state).into_iter().find(play(settlers)).expect("a site to play");
    act(&mut state, first);
    meanwhile(&mut state);
    let at = unit(&state, settlers).sq;
    (state.sites[0], state.sites[10]) = (None, None);
    unit_mut(&mut state, settlers).tapped = false;
    let others = put(&mut state, "Frontier Settlers", 0, at);
    assert!(actions(&state).iter().any(play(others)));
    assert!(!actions(&state).iter().any(play(settlers)));
}

// As a copy of another Snail it is still the same minion, which has used this ability.
#[test]
fn an_assimilator_snail_that_copies_another_has_used_its_ability() {
    let mut state = realm();
    let snail = put(&mut state, "Assimilator Snail", 0, 7);
    state.players[0].cemetery.extend([card("Assimilator Snail"), card("Foot Soldier")]);
    let copy = |action: &Action| matches!(action, Action::ActivateAbility { source_id, ability: Activation::CopyDeadMinion { .. } } if *source_id == snail);
    act(&mut state, Action::ActivateAbility { source_id: snail, ability: Activation::CopyDeadMinion { owner: 0, index: 0 } });
    meanwhile(&mut state);
    assert!(!actions(&state).iter().any(copy));
}

#[test]
fn thumb_screws_count_every_spell_this_turn() {
    let mut state = realm();
    let avatar = state.players[0].avatar_unit_id;
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id, card: card("Thumb Screws"), owner: 1, controller: 1, sq: 2, region: Region::Surface, carried_by: None, tapped: false, facing: 0,
    });
    let life = unit(&state, avatar).life;
    for lost in [1, 3, 6] {
        meanwhile(&mut state);
        assert_eq!(unit(&state, avatar).life, life - lost);
    }
}
