//! "Magics only have a temporary effect on the game and go to the cemetery after being resolved"
//! (Codex, Magic). Every Magic card ends the same way, whatever it did and whoever cast it.
use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, CardType, card_by_name};
use sorcery_engine::effects::{conjure_artifact_for, summon_token_at};
use sorcery_engine::engine::{Action, CastSource, DeckSpec, apply_action_with, create_game_in_format};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site, Unit};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap_or_else(|| panic!("unknown card: {name}"))
}

fn unit_mut(state: &mut GameState, id: u16) -> &mut Unit {
    let index = state.unit_index(id).unwrap();
    &mut state.units[index]
}

fn put(state: &mut GameState, name: &str, player: u8, sq: u8) -> u16 {
    let id = summon_token_at(state, name, player, sq, Region::Surface).unwrap();
    unit_mut(state, id).entered_turn = 1;
    id
}

/// A realm with something for nearly every spell to affect. Returns the Wind Sylph on square 7.
fn realm() -> (GameState, u16) {
    let deck = || DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![card("Valley"); 15],
        spellbook: vec![card("Foot Soldier"); 30],
        collection: vec![card("Hellhounds")],
    };
    let mut state = create_game_in_format([deck(), deck()], 7, 0, GameFormat::Constructed);
    (state.phase, state.turn) = (Phase::Main, 3);
    for (sq, site) in state.sites.iter_mut().enumerate() {
        let name = ["Spire", "Arid Desert", "Stream", "Valley"][sq % 4];
        *site = (sq != 9).then(|| Site::played(card(name), u8::from(sq >= 17), sq as u8));
    }
    for (player, sq) in [(0, 2), (1, 17)] {
        let avatar = state.players[player].avatar_unit_id;
        unit_mut(&mut state, avatar).sq = sq;
        state.players[player].hand = vec![card("Valley"), card("Foot Soldier")];
        state.players[player].cemetery.push(card("Bosk Troll"));
        state.players[player].cemetery.push(card("Skeleton"));
        state.gain_mana(player as u8, 200);
    }
    let sylph = put(&mut state, "Wind Sylph", 0, 7);
    unit_mut(&mut state, sylph).power_mod = 90;
    for (name, player, sq) in [
        ("Bosk Troll", 0, 7), ("Bosk Troll", 0, 2), ("Sea Witch", 0, 8), ("Bone Rabble", 0, 6),
        ("Foot Soldier", 1, 7), ("Bosk Troll", 1, 8), ("Bosk Troll", 1, 12), ("Sea Witch", 1, 17),
    ] {
        put(&mut state, name, player, sq);
    }
    conjure_artifact_for(&mut state, "Toolbox", 1, 7, Region::Surface, None);
    conjure_artifact_for(&mut state, "Toolbox", 0, 8, Region::Surface, None);
    (state, sylph)
}

fn casts(state: &GameState, caster: u16) -> Vec<Action> {
    expand_actions_with(state, 0, &StaticScriptRegistry::build()).into_iter().filter(|action| match *action {
        Action::CastMagic { hand_idx, caster_id, .. } => hand_idx == 0 && caster_id == caster,
        Action::CastSpell { source: CastSource::Hand(0), caster_id, .. } => caster_id == caster,
        Action::CastSpellFrom { source: CastSource::Hand(0), caster_id, .. } => caster_id == caster,
        _ => false,
    }).collect()
}

fn piles(state: &GameState, spell: CardId) -> usize {
    state.players.iter().map(|player| {
        player.cemetery.iter().filter(|&&card| card == spell).count()
            + player.banished.iter().filter(|&&card| card == spell).count()
    }).sum()
}

struct Ended {
    /// It was already in a pile when its first choice opened.
    early: bool,
    piles: usize,
    /// The Wind Sylph was offered her push.
    pushed: bool,
    /// She can use her ability, and there's another unit where she is.
    can_push: bool,
    unfinished: bool,
}

/// Cast the spell and answer each choice with the offer at `pick`.
fn play(mut state: GameState, spell: CardId, cast: Action, pick: usize) -> Ended {
    let registry = StaticScriptRegistry::build();
    apply_action_with::<false, _>(&mut state, 0, cast, &registry, &mut Vec::new())
        .unwrap_or_else(|error| panic!("{}: {cast:?}: {error}", spell.def().name));
    let early = state.has_pending_response() && piles(&state, spell) > 0;
    let mut pushed = false;
    for _ in 0..80 {
        let Some(player) = state.response_player() else { break };
        let offers = expand_actions_with(&state, player, &registry);
        if offers.contains(&Action::ChooseEntity { entity_id: None }) && offers.iter().any(|offer| matches!(offer, Action::ChooseUnitStep { .. })) {
            pushed = true;
        }
        let Some(&reply) = offers.get(pick.min(offers.len().saturating_sub(1))) else { break };
        apply_action_with::<false, _>(&mut state, player, reply, &registry, &mut Vec::new())
            .unwrap_or_else(|error| panic!("{}: {reply:?}: {error}", spell.def().name));
    }
    let can_push = state.units.iter().find(|unit| unit.card == card("Wind Sylph")).is_some_and(|sylph| {
        !sylph.is_disabled() && !sylph.silenced && state.units.iter().any(|unit| {
            unit.id != sylph.id && (unit.sq, unit.region) == (sylph.sq, sylph.region)
        })
    });
    Ended { early, piles: piles(&state, spell), pushed, can_push, unfinished: state.has_pending_response() }
}

fn magics() -> impl Iterator<Item = CardId> {
    (0..).map_while(|index: usize| CardId::try_from(index).ok()).filter(|card| card.def().card_type == CardType::Magic)
}

/// Call `check` for each Magic card that `caster` can cast here, each way of answering it, and up to 4 targets.
/// Returns how many different cards that was.
fn sweep(base: &GameState, caster: u16, mut check: impl FnMut(&str, Ended)) -> usize {
    magics().filter(|&spell| {
        let mut state = base.clone();
        state.players[0].hand.insert(0, spell);
        let casts = casts(&state, caster);
        for &cast in casts.iter().step_by(casts.len().div_ceil(4).max(1)) {
            for pick in [0, usize::MAX] {
                check(&format!("{}: {cast:?}, offer {pick}", spell.def().name), play(state.clone(), spell, cast, pick));
            }
        }
        !casts.is_empty()
    }).count()
}

#[test]
fn every_magic_card_stays_out_of_the_cemetery_until_it_has_resolved() {
    let (state, _) = realm();
    let mut wrong = Vec::new();
    let cards = sweep(&state, state.players[0].avatar_unit_id, |cast, end| {
        // Chaoswish can be copied without end.
        if end.early || end.piles != usize::from(!end.unfinished) {
            wrong.push(format!("{cast}: early {}, in {} piles", end.early, end.piles));
        }
    });
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(cards > 150, "only {cards} cards were cast");
}

/// "After Wind Sylph casts a Magic spell, she may push a unit here one step."
#[test]
fn wind_sylph_may_push_after_any_magic_spell_she_casts() {
    let (state, sylph) = realm();
    let mut wrong = Vec::new();
    let cards = sweep(&state, sylph, |cast, end| {
        if !end.pushed && end.can_push && !end.unfinished {
            wrong.push(cast.to_string());
        }
    });
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(cards > 50, "only {cards} cards were cast");
}
