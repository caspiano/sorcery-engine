use super::*;
use sorcery_engine::engine::AttackTarget;

fn move_to(id: u16, sq: u8) -> Action {
    Action::MoveUnit {
        unit_id: id,
        dest: surface(sq),
    }
}

fn finish_move(id: u16, target: Option<AttackTarget>) -> Action {
    Action::ChooseMoveAttack {
        attacker_id: id,
        target,
    }
}

fn intercept(id: u16) -> Action {
    Action::Intercept { unit_id: Some(id) }
}

fn defend(state: &GameState, id: u16) -> Action {
    Action::Defend {
        units: 1 << state.unit_index(id).unwrap(),
    }
}

// Defend depends on the location of the attack and the defender's own movement.
// An untapped defender may join in place even when it is Immobile.
#[test]
fn defense_range_matches_each_movement_mode_from_every_square() {
    for player in 0..=1 {
        for name in [
            "Bosk Troll",
            "Rimland Nomads",
            "Grain Sparrow",
            "Pudge Butcher",
        ] {
            for sq in 0..20 {
                let (dx, dy) = ((sq % 5u8).abs_diff(2), (sq / 5u8).abs_diff(1));
                let in_range = match name {
                    "Grain Sparrow" => dx.max(dy) <= 1,
                    "Rimland Nomads" => dx + dy <= 2,
                    "Pudge Butcher" => dx + dy == 0,
                    _ => dx + dy <= 1,
                };
                for tapped in [false, true] {
                    let mut state = realm(player);
                    let other = 1 - player;
                    let attacker_id = minion(&mut state, "Bosk Troll", player, 7);
                    let guard = minion(&mut state, name, other, sq);
                    get_mut(&mut state, guard).tapped = tapped;
                    state.sites[7] = Some(Site::played(card("Valley"), other, 7));
                    let action = defend(&state, guard);
                    act(
                        &mut state,
                        player,
                        Action::AttackSite { attacker_id, sq: 7 },
                    );
                    assert_eq!(
                        choices(&state, other).contains(&action),
                        !tapped && in_range,
                        "{name} at {sq}, tapped {tapped}, active {player}"
                    );
                    if !tapped && in_range {
                        act(&mut state, other, action);
                        assert_eq!(state.avatar_of(other).unwrap().life, 20);
                        if state.unit_index(guard).is_some() {
                            assert_eq!(get(&state, guard).sq, 7);
                            assert!(get(&state, guard).tapped);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn a_stealthed_defender_becomes_a_legal_target_and_chooses_whether_the_ally_stays() {
    for player in 0..=1 {
        let other = 1 - player;
        let mut state = realm(player);
        let attacker_id = minion(&mut state, "Bosk Troll", player, 7);
        let target_id = minion(&mut state, "Foot Soldier", other, 7);
        let guard = minion(&mut state, "Amazon Warriors", other, 7);
        get_mut(&mut state, guard).stealth = true;
        let direct = Action::AttackUnit {
            attacker_id,
            target_id: guard,
        };
        assert!(!choices(&state, player).contains(&direct));
        act(
            &mut state,
            player,
            Action::AttackUnit {
                attacker_id,
                target_id,
            },
        );
        let join = defend(&state, guard);
        act(&mut state, other, join);
        for stay in [false, true] {
            let mut branch = state.clone();
            act(&mut branch, other, Action::StayInFight { stay });
            if stay {
                act(
                    &mut branch,
                    player,
                    Action::AllocateDamage {
                        target_id,
                        amount: 1,
                    },
                );
            }
            assert_eq!(branch.unit_index(target_id).is_none(), stay);
            assert_eq!(get(&branch, guard).damage, if stay { 2 } else { 3 });
            assert!(branch.unit_index(attacker_id).is_none());
        }
    }
}

// Intercept. The moving player's decision to decline an attack opens the window.
// A legal interceptor must already be at the final location.
#[test]
fn interception_requires_a_ready_unit_at_the_final_location_that_can_reach_the_mover() {
    for mover_name in ["Bosk Troll", "Cloud Spirit"] {
        for name in ["Bosk Troll", "Grain Sparrow", "Belmotte Longbowmen"] {
            for sq in 0..20 {
                for (tapped, stealth) in [(false, false), (true, false), (false, true)] {
                    let mut state = realm(0);
                    let mover = minion(&mut state, mover_name, 0, 6);
                    let guard = minion(&mut state, name, 1, sq);
                    get_mut(&mut state, guard).tapped = tapped;
                    get_mut(&mut state, mover).stealth = stealth;
                    state.sites[7] = Some(Site::played(card("Valley"), 1, 7));
                    act(&mut state, 0, move_to(mover, 7));
                    assert_eq!(state.pending_intercept(), None);
                    act(&mut state, 0, finish_move(mover, None));
                    let eligible = !tapped
                        && !stealth
                        && sq == 7
                        && (mover_name != "Cloud Spirit" || name != "Bosk Troll");
                    assert_eq!(
                        choices(&state, 1).contains(&intercept(guard)),
                        eligible,
                        "{mover_name}, {name} at {sq}, tapped {tapped}, stealth {stealth}"
                    );
                    assert_eq!(state.pending_intercept(), eligible.then_some(mover));
                }
            }
        }
    }
}

// Codex, Intercept diagrams. D -> C -> A. A and B share a border.
const A: u8 = 12;
const B: u8 = 13;
const C: u8 = 7;
const D: u8 = 2;

#[test]
fn moving_past_or_away_from_a_troll_allows_defense_but_no_intercept() {
    for (name, origin) in [("Rimland Nomads", D), ("Foot Soldier", C)] {
        let mut state = realm(0);
        let mover = minion(&mut state, name, 0, origin);
        let troll = minion(&mut state, "Bosk Troll", 1, C);
        act(&mut state, 0, move_to(mover, A));
        assert_eq!(get(&state, mover).sq, A);
        let mut decline = state.clone();
        act(&mut decline, 0, finish_move(mover, None));
        assert!(!decline.has_pending_response());
        assert!(!get(&decline, troll).tapped);
        let join = defend(&state, troll);
        act(&mut state, 0, finish_move(mover, Some(AttackTarget::Site)));
        act(&mut state, 1, join);
        assert_eq!(get(&state, troll).sq, A);
        assert!(state.unit_index(mover).is_none());
    }
}

#[test]
fn the_troll_can_stop_the_wizard_after_a_move_but_not_a_blink() {
    let mut state = realm(0);
    state.sites[0] = Some(Site::played(card("Spire"), 0, 0));
    state.sites[C as usize] = Some(Site::played(card("Valley"), 1, C));
    let wizard = minion(&mut state, "Apprentice Wizard", 0, D);
    let troll = minion(&mut state, "Bosk Troll", 1, C);
    minion(&mut state, "Queen of Midland", 1, B);
    minion(&mut state, "Queen Guinevere", 1, B);
    let mut step = state.clone();
    act(&mut step, 0, move_to(wizard, C));
    for attack in [None, Some(AttackTarget::Site)] {
        let mut branch = step.clone();
        act(&mut branch, 0, finish_move(wizard, attack));
        let reply = if attack.is_some() {
            defend(&branch, troll)
        } else {
            intercept(troll)
        };
        act(&mut branch, 1, reply);
        assert!(branch.unit_index(wizard).is_none());
        assert!(get(&branch, troll).tapped);
    }
    let caster_id = state.players[0].avatar_unit_id;
    state.players[0].hand.push(card("Blink"));
    act(
        &mut state,
        0,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: None,
            target_unit: None,
        },
    );
    act(
        &mut state,
        0,
        Action::Teleport {
            unit_id: wizard,
            dest: surface(C),
        },
    );
    assert_eq!(get(&state, wizard).sq, C);
    assert!(state.pending_intercept().is_none());
    assert!(!get(&state, troll).tapped);
}

// Codex, Intercept Without Moving. Both parts of Move and Attack are optional.
#[test]
fn no_step_and_no_attack_still_permit_interception() {
    for player in 0..=1 {
        let mut state = realm(player);
        let mover = minion(&mut state, "Autumn Unicorn", player, C);
        let guard = minion(&mut state, "Amazon Warriors", 1 - player, C);
        let stand = choices(&state, player)
            .into_iter()
            .find(|choice| match choice {
                Action::MoveUnit { unit_id, dest } => *unit_id == mover && *dest == surface(C),
                Action::MoveByPath {
                    unit_id,
                    path,
                    attack: None,
                } => *unit_id == mover && path.is_empty(),
                _ => false,
            })
            .expect("offer a zero-step Move and Attack");
        act(&mut state, player, stand);
        if state.pending_intercept().is_none() {
            act(&mut state, player, finish_move(mover, None));
        }
        assert!(get(&state, mover).tapped);
        act(&mut state, 1 - player, intercept(guard));
        assert!(state.unit_index(mover).is_none());
    }
}

// Codex, Intercept and Fight. Multiple interceptors fight as one group. A
// one-power unit gets one strike to divide, even when two units intercept.
#[test]
fn multiple_interceptors_fight_together_before_either_side_takes_damage() {
    for reverse in [false, true] {
        let mut state = realm(0);
        let mover = minion(&mut state, "Foot Soldier", 0, D);
        let mut guards = [0, 1].map(|_| minion(&mut state, "Foot Soldier", 1, C));
        if reverse {
            guards.reverse();
        }
        act(&mut state, 0, move_to(mover, C));
        act(&mut state, 0, finish_move(mover, None));
        act(&mut state, 1, intercept(guards[0]));
        assert!(
            state.unit_index(mover).is_some(),
            "offer all intercepts before the fight"
        );
        assert!(state.unit_index(guards[0]).is_some());
        act(&mut state, 1, intercept(guards[1]));
        let assign = Action::AllocateDamage {
            target_id: guards[0],
            amount: 1,
        };
        act(&mut state, 0, assign);
        assert!(state.unit_index(mover).is_none());
        assert!(state.unit_index(guards[0]).is_none());
        assert!(get(&state, guards[1]).tapped);
    }
}

// Defend / Movement Paths for Defending. A trigger is ignored when deciding
// which paths can be declared. It still resolves on the path actually chosen.
#[test]
fn a_defender_can_declare_either_route_when_only_one_crosses_a_pit() {
    // The Steed has a direct step and an optional three-step detour.
    // The Nomads have two equally short routes, one over the Pit.
    for (name, start, pit, paths) in [
        ("Phantom Steed", 6, 12, [&[11, 12, 7][..], &[7][..]]),
        ("Rimland Nomads", 11, 6, [&[6, 7][..], &[12, 7][..]]),
        ("Rimland Nomads", 11, 12, [&[6, 7][..], &[12, 7][..]]),
    ] {
        let mut state = realm(0);
        state.sites[pit as usize] = Some(Site::played(card("Bottomless Pit"), 0, pit));
        state.sites[7] = Some(Site::played(card("Valley"), 1, 7));
        let attacker_id = minion(&mut state, "Foot Soldier", 0, 7);
        let guard = minion(&mut state, name, 1, start);
        act(&mut state, 0, Action::AttackSite { attacker_id, sq: 7 });
        let join = defend(&state, guard);
        act(&mut state, 1, join);
        for steps in paths {
            let route = choices(&state, 1)
                .into_iter()
                .find(|choice| {
                    matches!(choice, Action::MoveByPath { unit_id, path, attack: None }
                    if *unit_id == guard && path.steps().eq(steps.iter().copied().map(surface)))
                })
                .unwrap_or_else(|| {
                    panic!("{name} defender must be able to choose route {steps:?}")
                });
            let mut branch = state.clone();
            act(&mut branch, 1, route);
            let dies = steps.contains(&pit);
            assert_eq!(branch.unit_index(guard).is_none(), dies);
            assert_eq!(
                branch.avatar_of(1).unwrap().life,
                if dies { 19 } else { 20 }
            );
        }
    }
}

// Codex, Mandatory Actions, War Horse example. Only after its carrier
// completes the move does the Troll have a way to attack the Green Knight.
#[test]
fn entering_attack_range_while_carried_immediately_binds_the_passenger() {
    for player in 0..=1 {
        let mut state = realm(player);
        let origin = if player == 0 { 6 } else { 11 };
        let middle = origin + 1;
        let dest = origin + 2;
        let knight = minion(&mut state, "The Green Knight", 1 - player, dest);
        let troll = minion(&mut state, "Bosk Troll", player, origin);
        assert!(choices(&state, player).contains(&Action::EndTurn));
        state.players[player as usize].hand.push(card("War Horse"));
        state.sites[origin as usize] = Some(Site::played(card("Arid Desert"), player, origin));
        act(
            &mut state,
            player,
            Action::CastMinion {
                hand_idx: 0,
                sq: origin,
                region: Region::Surface,
            },
        );
        let horse = state
            .units
            .iter()
            .find(|u| u.card == card("War Horse"))
            .unwrap()
            .id;
        let pickup = Action::PickUpCargo {
            unit_id: horse,
            units: 1 << state.unit_index(troll).unwrap(),
            artifacts: 0,
        };
        act(&mut state, player, pickup);
        act(&mut state, player, move_to(horse, middle));
        assert_eq!(get(&state, troll).sq, middle);
        assert_eq!(choices(&state, player), [move_to(troll, dest)]);
        act(&mut state, player, move_to(troll, dest));
        let attack = finish_move(troll, Some(AttackTarget::Unit(knight)));
        assert_eq!(choices(&state, player), [attack]);
        act(&mut state, player, attack);
        assert!(state.unit_index(troll).is_none());
        assert_eq!(get(&state, knight).damage, 3);
    }
}

#[test]
fn killing_a_defender_triggers_the_kill_without_a_successful_site_attack() {
    use sorcery_engine::effects::conjure_artifact_for;
    for first_strike in [false, true] {
        let mut s = realm(0);
        let attacker_id = minion(&mut s, "Bosk Troll", 0, 12);
        let guard = minion(&mut s, "Field Laborers", 1, 12);
        conjure_artifact_for(
            &mut s,
            "Screaming Skull",
            0,
            12,
            Region::Surface,
            Some(attacker_id),
        );
        if first_strike {
            conjure_artifact_for(&mut s, "Lance", 0, 12, Region::Surface, Some(attacker_id));
        }
        act(
            &mut s,
            0,
            Action::AttackSite {
                attacker_id,
                sq: 12,
            },
        );
        let join = defend(&s, guard);
        act(&mut s, 1, join);
        assert!(s.players[1].cemetery.contains(&card("Field Laborers")));
        assert!(
            !get(&s, attacker_id).tapped,
            "Screaming Skull rewards the kill"
        );
        assert_eq!(
            get(&s, attacker_id).damage,
            if first_strike { 0 } else { 2 }
        );
        assert!(!s.sites[12].unwrap().successfully_attacked);
        assert_eq!(s.avatar_of(1).unwrap().life, 20);
    }
}
