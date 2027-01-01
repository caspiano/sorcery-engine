//! Codex, "Modifying Damage": the active player applies all of their damage
//! modifiers in an order they choose, then the other player does the same.

use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{deal_damage_to_unit_id, summon_token_at};
use sorcery_engine::engine::{
    Action, DamageModifier, DamageRedirect, DeckSpec, Picks, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{CardinalDirection, Region};
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};

const TARGET: u8 = 8;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let deck = || DeckSpec { avatar: card("Sorcerer"), atlas: vec![], spellbook: vec![], collection: vec![] };
    let mut state = create_game_in_format([deck(), deck()], 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Spire"), 0, sq as u8));
    }
    for (player, sq) in [(0, 0), (1, 19)] {
        let slot = state.unit_index(state.players[player].avatar_unit_id).unwrap();
        state.units[slot].sq = sq;
    }
    state
}

fn summon(state: &mut GameState, name: &str, controller: u8, sq: u8) -> u16 {
    let id = summon_token_at(state, name, controller, sq, Region::Surface).unwrap();
    let slot = state.unit_index(id).unwrap();
    state.units[slot].entered_turn = 1;
    id
}

/// An opposing minion that survives every hit here.
fn target(state: &mut GameState) -> u16 {
    let id = summon(state, "Bosk Troll", 1, TARGET);
    let slot = state.unit_index(id).unwrap();
    state.units[slot].power_mod = 20;
    id
}

fn artifact(state: &mut GameState, name: &str, owner: u8, sq: u8, carried_by: Option<u16>) -> u16 {
    let id = state.next_id;
    state.next_id += 1;
    state.artifacts.push(Artifact {
        id,
        card: card(name),
        owner,
        controller: owner,
        sq,
        region: Region::Surface,
        carried_by,
        tapped: false,
        facing: 0,
    });
    id
}

fn offers(state: &GameState, player: u8) -> Vec<Action> {
    expand_actions_with(state, player, &StaticScriptRegistry::build())
}

#[track_caller]
fn act(state: &mut GameState, player: u8, action: Action) {
    assert!(offers(state, player).contains(&action), "{action:?}");
    apply_action_with::<false, _>(state, player, action, &StaticScriptRegistry::build(), &mut vec![]).unwrap();
}

/// Play Smoldering Hollow at 12, which is near the target.
fn hollow(state: &mut GameState, player: u8) {
    let active = std::mem::replace(&mut state.active_player, player);
    state.sites[12] = None;
    let avatar = state.unit_index(state.players[usize::from(player)].avatar_unit_id).unwrap();
    state.units[avatar].tapped = false;
    // A player may only expand from their own sites.
    state.sites[13] = Some(Site::played(card("Spire"), player, 13));
    state.players[usize::from(player)].hand = vec![card("Smoldering Hollow")];
    act(state, player, Action::AvatarPlaySite { hand_idx: 0, sq: 12 });
    state.active_player = active;
}

fn zap(state: &mut GameState, target: u16) {
    let slot = state.unit_index(target).unwrap();
    let target_sq = Some(state.units[slot].sq);
    state.gain_mana(0, 5);
    state.players[0].hand = vec![card("Zap!")];
    let caster_id = state.players[0].avatar_unit_id;
    act(state, 0, Action::CastMagic { hand_idx: 0, caster_id, target_sq, target_unit: Some(target) });
}

fn damage(state: &GameState, id: u16) -> i16 {
    state.units[state.unit_index(id).unwrap()].damage
}

fn modifiers(state: &GameState, player: u8) -> Vec<DamageModifier> {
    offers(state, player)
        .into_iter()
        .map(|action| match action {
            Action::ChooseDamageModifier { modifier, .. } => modifier,
            other => panic!("unexpected offer {other:?}"),
        })
        .collect()
}

#[test]
fn the_active_players_modifiers_apply_before_the_opponents() {
    // One damage, plus one from the Hollow, doubled by the Prophet.
    for (hollow_player, prophet_player, expected) in [(0, 1, 4), (1, 0, 3)] {
        let mut state = realm();
        let target = target(&mut state);
        hollow(&mut state, hollow_player);
        summon(&mut state, "Doomsday Prophet", prophet_player, 7);

        let mut immediate = state.clone();
        deal_damage_to_unit_id(&mut immediate, target, 1);
        assert_eq!(damage(&immediate, target), expected);

        zap(&mut state, target);
        assert!(state.players[0].cemetery.contains(&card("Zap!")), "no choice interrupts the spell");
        assert_eq!(damage(&state, target), expected);
    }
}

#[test]
fn a_player_orders_their_own_modifiers() {
    for controller in [0, 1] {
        let mut state = realm();
        let target = target(&mut state);
        hollow(&mut state, controller);
        let prophet = summon(&mut state, "Doomsday Prophet", controller, 7);
        zap(&mut state, target);

        assert!(offers(&state, 1 - controller).is_empty());
        let offered = modifiers(&state, controller);
        assert_eq!(offered.len(), 2);
        let double = DamageModifier::Unit { unit_id: prophet };
        let increase = *offered.iter().find(|&&modifier| modifier != double).unwrap();
        assert!(matches!(increase, DamageModifier::Area { .. }));

        let registry = StaticScriptRegistry::build();
        let pass = Action::ChooseDamageRedirect { from: target, choice: None };
        let mut refused = state.clone();
        assert!(apply_action_with::<false, _>(&mut refused, controller, pass, &registry, &mut vec![]).is_err());
        let wrong = Action::ChooseDamageModifier {
            unit_id: target,
            modifier: DamageModifier::Artifact { artifact_id: prophet },
        };
        assert!(apply_action_with::<false, _>(&mut refused, controller, wrong, &registry, &mut vec![]).is_err());
        assert_eq!(modifiers(&refused, controller), offered);

        for (first, expected) in [(increase, 4), (double, 3)] {
            let mut state = state.clone();
            act(&mut state, controller, Action::ChooseDamageModifier { unit_id: target, modifier: first });
            assert_eq!(damage(&state, target), expected);
            assert!(state.players[0].cemetery.contains(&card("Zap!")));
        }
    }
}

#[test]
fn damage_that_cannot_wait_uses_the_controllers_better_order() {
    for (controller, expected) in [(0, 4), (1, 3)] {
        let mut state = realm();
        let target = target(&mut state);
        hollow(&mut state, controller);
        summon(&mut state, "Doomsday Prophet", controller, 7);
        deal_damage_to_unit_id(&mut state, target, 1);
        assert_eq!(damage(&state, target), expected);
    }
}

#[test]
fn separate_copies_each_apply_once_without_asking() {
    let mut state = realm();
    let target = target(&mut state);
    summon(&mut state, "Doomsday Prophet", 0, 7);
    summon(&mut state, "Doomsday Prophet", 0, 9);
    zap(&mut state, target);
    assert_eq!(damage(&state, target), 4);
}

#[test]
fn a_player_chooses_whether_to_double_damage_before_redirecting_it() {
    let mut state = realm();
    let avatar = state.players[1].avatar_unit_id;
    let slot = state.unit_index(avatar).unwrap();
    state.units[slot].sq = 7;
    let bruin = summon(&mut state, "Bruin", 1, 8);
    let prophet = summon(&mut state, "Doomsday Prophet", 1, 6);
    zap(&mut state, avatar);

    let redirect = Action::ChooseDamageRedirect {
        from: avatar,
        choice: Some(DamageRedirect::Printed { unit_id: bruin }),
    };
    let double = Action::ChooseDamageModifier {
        unit_id: avatar,
        modifier: DamageModifier::Unit { unit_id: prophet },
    };
    assert_eq!(offers(&state, 1), [redirect, double]);
    for (first, expected) in [(redirect, 1), (double, 2)] {
        let mut state = state.clone();
        act(&mut state, 1, first);
        assert_eq!(damage(&state, bruin), expected);
        assert_eq!(state.avatar_of(1).unwrap().life, 20);
    }
}

fn fight(harp: u8, mask: u8) -> (GameState, u16, [u16; 2]) {
    let mut state = realm();
    let attacker = summon(&mut state, "Foot Soldier", 0, TARGET);
    let defender = summon(&mut state, "Foot Soldier", 1, TARGET);
    for id in [attacker, defender] {
        let slot = state.unit_index(id).unwrap();
        state.units[slot].power_mod = 9;
    }
    // Nobody controls either artifact, so each owner applies theirs.
    let harp = artifact(&mut state, "Golden Harp", harp, TARGET, None);
    let mask = artifact(&mut state, "Mask of Mayhem", mask, TARGET, None);
    act(&mut state, 0, Action::AttackUnit { attacker_id: attacker, target_id: defender });
    if offers(&state, 1).contains(&Action::Defend { units: Picks::NONE }) {
        act(&mut state, 1, Action::Defend { units: Picks::NONE });
    }
    (state, defender, [harp, mask])
}

#[test]
fn fights_apply_uncontrolled_artifacts_in_player_order() {
    // Ten damage doubles and then drops to two, or drops to two and then doubles.
    let (state, defender, _) = fight(1, 0);
    assert_eq!(damage(&state, defender), 2);
    let (state, defender, _) = fight(0, 1);
    assert_eq!(damage(&state, defender), 4);
}

#[test]
fn the_owner_orders_uncontrolled_artifacts_for_each_strike() {
    let (state, defender, [harp, mask]) = fight(0, 0);
    let artifact = |artifact_id| DamageModifier::Artifact { artifact_id };
    for (first, expected) in [(harp, 4), (mask, 2)] {
        let mut state = state.clone();
        // The two strikes are separate hits, so each asks for its own order.
        while let Some(&Action::ChooseDamageModifier { unit_id, modifier }) = offers(&state, 0).iter().find(|action| {
            matches!(action, Action::ChooseDamageModifier { modifier, .. } if *modifier == artifact(first))
        }) {
            act(&mut state, 0, Action::ChooseDamageModifier { unit_id, modifier });
        }
        assert!(!offers(&state, 0).iter().any(|action| matches!(action, Action::ChooseDamageModifier { .. })));
        assert_eq!(damage(&state, defender), expected);
    }
}

#[test]
fn strikes_outside_a_fight_and_area_effects_use_the_same_modifiers() {
    let mut state = realm();
    let striker = summon(&mut state, "Foot Soldier", 0, TARGET);
    let slot = state.unit_index(striker).unwrap();
    state.units[slot].power_mod = 4;
    let target = target(&mut state);
    artifact(&mut state, "Golden Harp", 1, TARGET, None);
    let mut increased = state.clone();
    sorcery_engine::engine::strike_unit(&mut state, striker, target);
    assert_eq!(damage(&state, target), 2);

    // The active player's Hollow applies before the opponent's Harp.
    hollow(&mut increased, 0);
    sorcery_engine::engine::strike_unit(&mut increased, striker, target);
    assert_eq!(damage(&increased, target), 2);
    increased.artifacts.clear();
    sorcery_engine::engine::strike_unit(&mut increased, striker, target);
    assert_eq!(damage(&increased, target), 2 + 5 + 1);
}

#[test]
fn a_ranged_strike_resumes_after_its_modifiers_are_ordered() {
    let mut state = realm();
    let shooter = summon(&mut state, "Belmotte Longbowmen", 0, 7);
    let slot = state.unit_index(shooter).unwrap();
    state.units[slot].power_mod = 9;
    let target = target(&mut state);
    let harp = artifact(&mut state, "Golden Harp", 0, 7, None);
    // The strike is near the Mask. The shooter must be outside its mandatory attack radius.
    let mask = artifact(&mut state, "Mask of Mayhem", 0, 9, None);
    let shoot = Action::ShootRanged { unit_id: shooter, direction: CardinalDirection::East };
    act(&mut state, 0, shoot);
    let artifact = |artifact_id| DamageModifier::Artifact { artifact_id };
    assert_eq!(modifiers(&state, 0), [artifact(mask), artifact(harp)]);
    for (first, expected) in [(harp, 4), (mask, 2)] {
        let mut state = state.clone();
        act(&mut state, 0, Action::ChooseDamageModifier { unit_id: target, modifier: artifact(first) });
        assert_eq!(damage(&state, target), expected);
        assert!(!state.has_pending_response());
    }
}

fn soldier(state: &mut GameState, player: u8, power: i8) -> u16 {
    let id = summon(state, "Foot Soldier", player, TARGET);
    let slot = state.unit_index(id).unwrap();
    state.units[slot].power_mod = power - 1;
    id
}

fn critical(state: &mut GameState) {
    state.sites[0] = Some(Site::played(card("Active Volcano"), 0, 0));
    state.gain_mana(0, 5);
    state.players[0].hand = vec![card("Critical Strike")];
    let caster_id = state.players[0].avatar_unit_id;
    act(state, 0, Action::CastMagic { hand_idx: 0, caster_id, target_sq: None, target_unit: None });
}

#[test]
fn critical_strike_doubles_the_next_attack_only() {
    for (casts, expected) in [(0, 6), (1, 12), (2, 24)] {
        let mut state = realm();
        let attackers = [0, 1].map(|_| soldier(&mut state, 0, 6));
        let defender = soldier(&mut state, 1, 100);
        for _ in 0..casts {
            critical(&mut state);
        }
        for (attacker_id, expected) in attackers.into_iter().zip([expected, expected + 6]) {
            act(&mut state, 0, Action::AttackUnit { attacker_id, target_id: defender });
            assert_eq!(damage(&state, defender), expected);
        }
    }
}

#[test]
fn critical_strike_waits_for_an_allied_strike() {
    let mut state = realm();
    let attacker = soldier(&mut state, 0, 44);
    let defender = summon(&mut state, "White Knight", 1, TARGET); // 3 attack, 5 defence
    let slot = state.unit_index(defender).unwrap();
    state.units[slot].power_mod = 40;
    // The bearer strikes first. That enemy strike neither doubles nor spends the effect.
    artifact(&mut state, "Rhongomyniad", 1, TARGET, Some(defender));
    critical(&mut state);
    let mut plain = state.clone();
    act(&mut state, 0, Action::AttackUnit { attacker_id: attacker, target_id: defender });
    assert_eq!(damage(&state, attacker), 43);
    assert!(state.unit_index(defender).is_none(), "88 damage is lethal and 44 is not");

    // Once another ally has spent it, the same attack leaves the Knight alive.
    let warmup = soldier(&mut plain, 1, 100);
    let ally = soldier(&mut plain, 0, 1);
    act(&mut plain, 0, Action::AttackUnit { attacker_id: ally, target_id: warmup });
    act(&mut plain, 1, Action::Defend { units: Picks::NONE });
    act(&mut plain, 0, Action::AttackUnit { attacker_id: attacker, target_id: defender });
    act(&mut plain, 1, Action::Defend { units: Picks::NONE });
    assert_eq!(damage(&plain, defender), 44);
}

#[test]
fn critical_strike_doubles_each_share_of_a_split_strike() {
    let mut state = realm();
    let attacker = soldier(&mut state, 0, 6);
    let [target, guard] = [0, 1].map(|_| soldier(&mut state, 1, 100));
    critical(&mut state);
    act(&mut state, 0, Action::AttackUnit { attacker_id: attacker, target_id: target });
    let defend = offers(&state, 1)
        .into_iter()
        .find(|action| matches!(action, Action::Defend { units } if !units.is_empty()))
        .unwrap();
    act(&mut state, 1, defend);
    if offers(&state, 1).contains(&Action::StayInFight { stay: true }) {
        act(&mut state, 1, Action::StayInFight { stay: true });
    }
    // The attacker divides its printed power, not the doubled damage.
    let largest = offers(&state, 0)
        .into_iter()
        .filter_map(|action| match action {
            Action::AllocateDamage { amount, .. } => Some(amount),
            _ => None,
        })
        .max();
    assert_eq!(largest, Some(6));
    act(&mut state, 0, Action::AllocateDamage { target_id: target, amount: 4 });
    assert_eq!([target, guard].map(|id| damage(&state, id)), [8, 4]);
}

#[test]
fn an_undefended_site_strike_does_not_spend_critical_strike() {
    let mut state = realm();
    state.sites[usize::from(TARGET)] = Some(Site::played(card("Spire"), 1, TARGET));
    let [first, second] = [0, 1].map(|_| soldier(&mut state, 0, 6));
    critical(&mut state);
    act(&mut state, 0, Action::AttackSite { attacker_id: first, sq: TARGET });
    if offers(&state, 1).contains(&Action::Defend { units: Picks::NONE }) {
        act(&mut state, 1, Action::Defend { units: Picks::NONE });
    }
    assert_eq!(state.avatar_of(1).unwrap().life, 14);
    let defender = soldier(&mut state, 1, 100);
    act(&mut state, 0, Action::AttackUnit { attacker_id: second, target_id: defender });
    assert_eq!(damage(&state, defender), 12);
}

#[test]
fn critical_strike_applies_when_the_attacked_site_joins_the_fight() {
    for (casts, expected) in [(0, 4), (1, 8)] {
        let mut state = realm();
        state.sites[usize::from(TARGET)] = Some(Site::played(card("Free City"), 1, TARGET));
        let attacker = soldier(&mut state, 0, 6);
        let guard = soldier(&mut state, 1, 100);
        for _ in 0..casts {
            critical(&mut state);
        }
        act(&mut state, 0, Action::AttackSite { attacker_id: attacker, sq: TARGET });
        act(&mut state, 1, Action::DefendWithSite);
        let defend = offers(&state, 1)
            .into_iter()
            .find(|action| matches!(action, Action::Defend { units } if !units.is_empty()))
            .unwrap();
        act(&mut state, 1, defend);
        act(&mut state, 0, Action::AllocateDamage { target_id: guard, amount: 4 });
        if offers(&state, 0).contains(&Action::StrikeDefendingSite) {
            act(&mut state, 0, Action::StrikeDefendingSite);
        }
        assert_eq!(damage(&state, guard), expected);
        assert_eq!(state.avatar_of(1).unwrap().life, 18, "the site takes only its own share");
    }
}
