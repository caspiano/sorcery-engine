//! What a card remembers for a while counts for all of that time, and for none after it.
use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{EffectCtx, deal_damage_from_effect, summon_token_at};
use sorcery_engine::engine::{Action, Activation, DeckSpec, Penalty, apply_action_with, create_game_in_format};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site, Unit};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap_or_else(|| panic!("unknown card: {name}"))
}

/// Player 0 has the turn. Each player controls 2 rows of sites that give every element between them.
fn realm(avatar: &str) -> GameState {
    let deck = |avatar| DeckSpec {
        avatar: card(avatar),
        atlas: vec![card("Valley"); 30],
        spellbook: vec![card("Foot Soldier"); 60],
        collection: vec![],
    };
    let mut state = create_game_in_format([deck(avatar), deck("Sorcerer")], 7, 0, GameFormat::Constructed);
    (state.phase, state.turn) = (Phase::Main, 3);
    let names = ["Windmill", "Stream", "Valley", "Windmill", "Stream"];
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card(names[sq % 5]), u8::from(sq >= 10), sq as u8));
    }
    for (player, sq) in [(0, 2), (1, 17)] {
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

fn put(state: &mut GameState, name: &str, player: u8, sq: u8) -> u16 {
    let id = summon_token_at(state, name, player, sq, Region::Surface).unwrap();
    let unit = unit_mut(state, id);
    (unit.entered_turn, unit.card) = (1, card(name));
    id
}

fn actions(state: &GameState) -> Vec<Action> {
    expand_actions_with(state, state.action_player(), &StaticScriptRegistry::build())
}

fn act(state: &mut GameState, action: Action) {
    let player = state.action_player();
    apply_action_with::<false, _>(state, player, action, &StaticScriptRegistry::build(), &mut Vec::new())
        .unwrap_or_else(|error| panic!("{action:?}: {error}"));
}

/// Ends the turn and answers what comes up until the other player's main phase.
fn end_turn(state: &mut GameState) {
    act(state, Action::EndTurn);
    while state.phase != Phase::Main {
        let first = actions(state)[0];
        act(state, first);
    }
}

fn hurt(state: &mut GameState, id: u16, amount: i16) {
    let ctx = EffectCtx {
        source_card: card("Zap!"), source_unit: None, controller: state.active_player, sq: unit(state, id).sq,
        region: Region::Surface, target_unit: Some(id), target_sq: None,
    };
    deal_damage_from_effect(state, &ctx, [(id, amount)]);
}

fn cast_at(state: &mut GameState, name: &str, caster_id: u16, target: u16) {
    state.players[0].hand.insert(0, card(name));
    let cast = actions(state).into_iter().find(|action| matches!(*action,
        Action::CastMagic { hand_idx: 0, caster_id: caster, target_unit: Some(unit), .. } if caster == caster_id && unit == target));
    act(state, cast.unwrap_or_else(|| panic!("{name} can be cast")));
}

// Gnarled Laborers untap "the first time they take damage each turn", also on the enemy's turn.
#[test]
fn gnarled_laborers_untap_again_on_each_turn() {
    let mut state = realm("Sorcerer");
    let laborers = put(&mut state, "Gnarled Laborers", 0, 7);
    for _ in 0..3 {
        for untaps in [true, false] {
            unit_mut(&mut state, laborers).tapped = true;
            hurt(&mut state, laborers, 1);
            assert_eq!(unit(&state, laborers).tapped, !untaps);
        }
        end_turn(&mut state);
    }
}

#[test]
fn a_mover_of_mountains_swaps_again_on_its_next_turn() {
    let mut state = realm("Sorcerer");
    let mover = put(&mut state, "Mover of Mountains", 0, 7);
    let swap = |state: &GameState| actions(state).into_iter().find(|action| {
        matches!(action, Action::ActivateAbility { source_id, ability: Activation::SwapSites { .. } } if *source_id == mover)
    });
    for _ in 0..2 {
        let swaps = swap(&state).expect("once on each of your turns");
        act(&mut state, swaps);
        assert_eq!(swap(&state), None);
        end_turn(&mut state);
        assert_eq!(swap(&state), None, "only on your turn");
        end_turn(&mut state);
    }
}

#[test]
fn a_merlins_staff_counts_only_the_spells_of_this_turn() {
    let mut state = realm("Sorcerer");
    let soldier = put(&mut state, "Foot Soldier", 0, 2);
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id, card: card("Merlin's Staff"), owner: 0, controller: 0, sq: 2, region: Region::Surface,
        carried_by: Some(soldier), tapped: false, facing: 0,
    });
    let plain = state.unit_power(&unit(&state, soldier));
    for _ in 0..2 {
        let victim = put(&mut state, "Bosk Troll", 1, 3);
        cast_at(&mut state, "Arc Lightning", soldier, victim);
        assert_eq!(state.unit_power(&unit(&state, soldier)), plain + 1);
        end_turn(&mut state);
        assert_eq!(state.unit_power(&unit(&state, soldier)), plain, "on the enemy's turn");
        end_turn(&mut state);
        assert_eq!(state.unit_power(&unit(&state, soldier)), plain, "on the next turn");
    }
}

// Encased until the Frost Mage's next turn: disabled, and it takes no damage.
#[test]
fn ice_stops_damage_until_the_frost_mages_next_turn() {
    let mut state = realm("Frost Mage");
    let mage = state.players[0].avatar_unit_id;
    let troll = put(&mut state, "Bosk Troll", 1, 3);
    act(&mut state, Action::ActivateAbility {
        source_id: mage,
        ability: Activation::Printed { slot: 0, target_sq: None, target_unit: Some(troll) },
    });
    for encased in [true, true, false] {
        assert_eq!(unit(&state, troll).is_disabled(), encased);
        hurt(&mut state, troll, 1);
        assert_eq!(unit(&state, troll).damage, i16::from(!encased));
        if encased { end_turn(&mut state); }
    }
}

#[test]
fn a_kiss_of_judas_lasts_for_one_turn() {
    let mut state = realm("Sorcerer");
    let (caster, victim) = (state.players[0].avatar_unit_id, state.players[1].avatar_unit_id);
    unit_mut(&mut state, victim).sq = 8;
    let attackers = [(); 2].map(|()| put(&mut state, "Foot Soldier", 0, 8));
    put(&mut state, "Foot Soldier", 1, 8);
    cast_at(&mut state, "Kiss of Judas", caster, victim);
    let attack = |attacker_id| Action::AttackUnit { attacker_id, target_id: victim };
    let mut again = state.clone();
    act(&mut state, attack(attackers[0]));
    assert_eq!(state.pending_declared_draw_source(), Some(card("Kiss of Judas")));
    for _ in 0..2 { end_turn(&mut again); }
    act(&mut again, attack(attackers[1]));
    assert_eq!(again.pending_declared_draw_source(), None);
    assert!(actions(&again).iter().any(|action| matches!(action, Action::Defend { .. })), "and it can be defended again");
}

// The copy ends, and so does the record of it. A later copy starts from the Snail itself.
#[test]
fn an_assimilator_snail_is_itself_between_copies() {
    let mut state = realm("Sorcerer");
    let snail = put(&mut state, "Assimilator Snail", 0, 7);
    for form in ["Bosk Troll", "Bosk Troll", "Foot Soldier"] {
        state.players[0].cemetery.clear();
        state.players[0].cemetery.push(card(form));
        act(&mut state, Action::ActivateAbility { source_id: snail, ability: Activation::CopyDeadMinion { owner: 0, index: 0 } });
        assert_eq!(unit(&state, snail).card, card(form));
        end_turn(&mut state);
        assert_eq!(unit(&state, snail).card, card(form), "until your next turn");
        end_turn(&mut state);
        assert_eq!(unit(&state, snail).card, card("Assimilator Snail"));
        #[cfg(feature = "serde")]
        assert!(!serde_json::to_string(&state).unwrap().contains("becomings"));
    }
}

#[test]
fn a_witchs_curse_weakens_until_her_next_turn() {
    let mut state = realm("Witch");
    let (witch, victim) = (state.players[0].avatar_unit_id, state.players[1].avatar_unit_id);
    let plain = state.unit_power(&unit(&state, victim));
    act(&mut state, Action::activate(witch, Activation::ApplyPenalty { target_id: victim, penalty: Penalty::Power }));
    for cursed in [true, true, false] {
        assert_eq!(state.unit_power(&unit(&state, victim)) < plain, cursed);
        if cursed { end_turn(&mut state); }
    }
}

// "The next time target ally strikes a unit this turn, heal that much damage. Draw a spell."
#[test]
fn a_gift_of_the_raven_is_lost_after_its_turn() {
    let mut state = realm("Sorcerer");
    let caster = state.players[0].avatar_unit_id;
    let troll = put(&mut state, "Bosk Troll", 0, 7);
    let enemies = [(); 2].map(|()| put(&mut state, "Foot Soldier", 1, 7));
    unit_mut(&mut state, caster).life = 10;
    cast_at(&mut state, "Gift of the Raven", caster, troll);
    let attack = |state: &mut GameState, target_id| {
        act(state, Action::AttackUnit { attacker_id: troll, target_id });
        while state.action_player() == 1 { act(state, Action::Defend { units: Default::default() }); }
        assert!(state.unit_index(target_id).is_none(), "struck down");
        unit(state, caster).life
    };
    let mut later = state.clone();
    assert!(attack(&mut state, enemies[0]) > 10);
    for _ in 0..2 { end_turn(&mut later); }
    assert_eq!(attack(&mut later, enemies[0]), 10);
}
