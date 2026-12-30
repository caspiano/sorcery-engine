//! Codex FAQ, Free City: it attacks and defends "normally", as if it were a
//! 3 power unit, while remaining a site. Strike damage to it is lost by its
//! controller's Avatar, and damage never destroys it.
use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{Action, DeckSpec, apply_action_with, create_game_in_format};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{Artifact, GameFormat, GameState, Mutation, Phase, Site};

const HERE: u8 = 7;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

/// Free City belongs to player 1 for a defense and to player 0 for an attack.
fn realm(city: u8) -> GameState {
    let deck = || DeckSpec { avatar: card("Sorcerer"), atlas: vec![], spellbook: vec![], collection: vec![] };
    let mut state = create_game_in_format([deck(), deck()], 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Spire"), 0, sq as u8));
    }
    state.sites[usize::from(HERE)] = Some(Site::played(card("Free City"), city, HERE));
    for (player, sq) in [(0, 0), (1, 19)] {
        let slot = state.unit_index(state.players[player].avatar_unit_id).unwrap();
        state.units[slot].sq = sq;
        state.units[slot].life = 10;
    }
    state
}

fn unit(state: &mut GameState, name: &str, player: u8, power: i16) -> u16 {
    let id = summon_token_at(state, name, player, HERE, Region::Surface).unwrap();
    let slot = state.unit_index(id).unwrap();
    state.units[slot].entered_turn = 1;
    state.units[slot].power_mod = (power - state.unit_attack(&state.units[slot])) as i8;
    id
}

fn equip(state: &mut GameState, name: &str, sq: u8, carried_by: Option<u16>) {
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id, card: card(name), owner: 0, controller: 0, sq,
        region: Region::Surface, carried_by, tapped: false, facing: 0,
    });
}

fn offers(state: &GameState) -> Vec<Action> {
    expand_actions_with(state, state.action_player(), &StaticScriptRegistry::build())
}

fn act(state: &mut GameState, action: Action) {
    assert!(offers(state).contains(&action), "missing {action:?}");
    let player = state.action_player();
    apply_action_with::<false, _>(state, player, action, &StaticScriptRegistry::build(), &mut vec![]).unwrap();
}

/// Attack Free City. The site defends, with the guard if there is one, and the
/// attacker deals `to_guard` to the guard and the rest to the site.
fn attack(state: &mut GameState, attacker_id: u16, guard: Option<u16>, to_guard: i16) {
    act(state, Action::AttackSite { attacker_id, sq: HERE });
    act(state, Action::DefendWithSite);
    let units = guard.map_or(0, |id| 1 << state.unit_index(id).unwrap());
    act(state, Action::Defend { units });
    if let Some(target_id) = guard {
        // The attacker may die before it can split its strike. With a Lance
        // it must assign points to a unit before the site can take the rest.
        if to_guard > 0 && state.has_pending_response() {
            act(state, Action::AllocateDamage { target_id, amount: to_guard });
        }
        if offers(state).contains(&Action::StrikeDefendingSite) {
            act(state, Action::StrikeDefendingSite);
        }
    }
    assert!(!state.has_pending_response());
}

fn life(state: &GameState) -> [i16; 2] {
    [0, 1].map(|player| state.avatar_of(player).unwrap().life)
}

fn damage(state: &GameState, id: u16) -> Option<i16> {
    state.unit_index(id).map(|slot| state.units[slot].damage)
}

#[test]
fn striking_a_defender_heals_but_striking_the_defending_site_does_not() {
    let mut state = realm(1);
    let galahad = unit(&mut state, "Sir Galahad", 0, 5);
    let guard = unit(&mut state, "Bosk Troll", 1, 5);
    attack(&mut state, galahad, Some(guard), 4);
    assert_eq!(life(&state), [14, 9]);
    assert_eq!(damage(&state, guard), Some(4));
    assert_eq!(damage(&state, galahad), None, "five from the guard and three from the site");

    let mut state = realm(1);
    let galahad = unit(&mut state, "Sir Galahad", 0, 5);
    attack(&mut state, galahad, None, 0);
    assert_eq!(life(&state), [10, 5]);
    assert_eq!(damage(&state, galahad), Some(3));
}

#[test]
fn gift_of_the_raven_heals_when_a_site_defends() {
    let mut state = realm(1);
    let attacker = unit(&mut state, "Bosk Troll", 0, 6);
    let guard = unit(&mut state, "Bosk Troll", 1, 5);
    state.gain_mana(0, 2);
    state.players[0].spellbook = vec![card("Zap!")].into();
    state.players[0].hand = vec![card("Gift of the Raven")];
    let caster_id = state.players[0].avatar_unit_id;
    act(&mut state, Action::CastMagic { hand_idx: 0, caster_id, target_sq: None, target_unit: Some(attacker) });
    attack(&mut state, attacker, Some(guard), 4);
    assert_eq!(life(&state), [14, 8]);
}

#[test]
fn first_strikes_come_before_the_site_strikes() {
    // The attacker kills the guard first, then only the site strikes back.
    let mut state = realm(1);
    let attacker = unit(&mut state, "Albespine Pikemen", 0, 5);
    let guard = unit(&mut state, "Bosk Troll", 1, 4);
    attack(&mut state, attacker, Some(guard), 4);
    assert_eq!((damage(&state, attacker), damage(&state, guard)), (Some(3), None));
    assert_eq!(life(&state), [10, 9]);

    // The guard kills the attacker first, so nothing reaches the site.
    let mut state = realm(1);
    let attacker = unit(&mut state, "Bosk Troll", 0, 4);
    let guard = unit(&mut state, "Bosk Troll", 1, 3);
    equip(&mut state, "Lance", HERE, Some(guard));
    attack(&mut state, attacker, Some(guard), 0);
    assert_eq!((damage(&state, attacker), damage(&state, guard)), (None, Some(0)));
    assert_eq!(life(&state), [10, 10]);
}

#[test]
fn lethal_kills_defenders_and_a_lance_waits_for_a_unit() {
    let mut state = realm(1);
    let attacker = unit(&mut state, "Bosk Troll", 0, 5);
    let slot = state.unit_index(attacker).unwrap();
    state.units[slot].mutation = Some(Mutation::Lethal);
    let guard = unit(&mut state, "Bosk Troll", 1, 9);
    attack(&mut state, attacker, Some(guard), 1);
    assert_eq!(damage(&state, guard), None);
    assert_eq!(life(&state), [10, 6]);

    for guarded in [false, true] {
        let mut state = realm(1);
        let attacker = unit(&mut state, "Bosk Troll", 0, 5);
        equip(&mut state, "Lance", HERE, Some(attacker));
        let guard = guarded.then(|| unit(&mut state, "Bosk Troll", 1, 6));
        attack(&mut state, attacker, guard, 6);
        assert_eq!(state.artifacts.iter().any(|artifact| artifact.card == card("Lance")), !guarded);
        // With a Lance, six damage kills the guard before it can strike.
        assert_eq!(damage(&state, attacker), Some(3));
        assert_eq!(life(&state), if guarded { [10, 10] } else { [10, 5] });
    }
}

#[test]
fn damage_modifiers_apply_to_a_sites_strike() {
    let at = Loc { sq: HERE, region: Region::Surface };
    for (artifact, expected) in [("Mask of Mayhem", 6), ("Golden Harp", 3)] {
        // The Harp only limits units.
        let mut state = realm(1);
        let attacker = unit(&mut state, "Bosk Troll", 0, 9);
        equip(&mut state, artifact, HERE, None);
        attack(&mut state, attacker, None, 0);
        assert_eq!(damage(&state, attacker), Some(expected), "defending beside {artifact}");
        assert_eq!(life(&state), if artifact == "Golden Harp" { [10, 8] } else { [10, 1] });

        let mut state = realm(0);
        let target_id = unit(&mut state, "Bosk Troll", 1, 9);
        equip(&mut state, artifact, HERE, None);
        act(&mut state, Action::SiteAttack { at, target_id });
        assert_eq!(damage(&state, target_id), Some(expected), "attacking beside {artifact}");
        assert_eq!(life(&state), if artifact == "Golden Harp" { [8, 10] } else { [1, 10] });
    }
}
