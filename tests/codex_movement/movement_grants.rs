//! §§0, 1.3, 163.12 and 191. Equipping The Pallid Bust grants the dead
//! minion's printed abilities. The named subject of each is now its bearer.
use sorcery_engine::session::Player;
use super::passives::{bust, reaches};
use super::*;
use sorcery_engine::engine::{CardinalDirection, DamageOrigin, SiteTarget};
use sorcery_engine::grid::Region::{Underground, Underwater};

fn bearer(s: &mut GameState, name: &str, sq: u8, granted: bool) -> u16 {
    let id = put(s, if granted { "Bosk Troll" } else { name }, 0, surface(sq));
    if granted {
        bust(s, id, name);
    }
    id
}

// §§163.12, 173.6, 173.17, 181.1. A passive can cover any of its
// bearer's sites, or the area around each portion of an oversized bearer.
#[test]
fn a_giants_bust_protects_each_occupied_or_nearby_site_from_destruction() {
    let mut failures = vec![];
    for (name, caster, protected) in [
        ("Bluecap Knockers", 0, &[6u8, 7, 11, 12][..]),
        ("Order of the Sacred Oak", 1, &[6, 7, 11, 12, 13][..]),
        ("Order of the Sacred Oak", 0, &[][..]),
    ] {
        let mut equipped = realm();
        let giant = put(&mut equipped, "Mountain Giant", 0, surface(6));
        unit_mut(&mut equipped, giant).power_mod = 50;
        bust(&mut equipped, giant, name);
        equipped.active_player = caster;
        equipped.gain_mana(caster, 8);
        for sq in [0, 1] {
            site(&mut equipped, sq, caster, "Valley");
        }
        let player = &mut equipped.players[usize::from(caster)];
        player.hand = vec![card("Craterize"), card("Pond")];
        let caster_id = player.avatar_unit_id;
        for sq in [6, 7, 11, 12, 13, 14] {
            let mut s = equipped.clone();
            let cast = Action::CastMagic {
                hand_idx: 0,
                caster_id,
                target_sq: Some(sq),
                target_unit: None,
            };
            act(&mut s, caster, cast);
            assert!(s.players[usize::from(caster)].cemetery.contains(&card("Pond")));
            if s.sites[usize::from(sq)].unwrap().is_rubble == protected.contains(&sq) {
                failures.push((name, caster, sq));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

// §151.2. Distinct sources can supply identical copies of Movement +1.
#[test]
fn two_copies_of_rimland_nomads_movement_stack_until_the_bust_is_dropped() {
    let mut s = realm();
    let id = put(&mut s, "Rimland Nomads", 0, surface(5));
    assert_eq!(s.movement_range(unit(&s, id)), 2);
    bust(&mut s, id, "Rimland Nomads");
    let mut dropped = s.clone();
    act(
        &mut dropped,
        0,
        Action::Drop {
            unit_id: id,
            artifact_id: s.artifacts[0].id,
        },
    );
    assert_eq!(dropped.movement_range(unit(&dropped, id)), 2);
    assert!(!reaches(&dropped, id, 8));
    assert_eq!(s.movement_range(unit(&s, id)), 3);
    act(
        &mut s,
        0,
        Action::MoveUnit {
            unit_id: id,
            dest: surface(8),
        },
    );
    assert_eq!(unit(&s, id).sq, 8);
}

// §§0.2, 198.4 and 265.1. A second copy of Ranged does not reach
// farther, but each Kite Archer ability triggers when the shot hits.
#[test]
fn each_kite_archer_ability_allows_a_step_after_a_ranged_strike_only() {
    for (printed, granted) in [(true, false), (false, true), (true, true)] {
        for hit in [false, true] {
            let mut s = realm();
            let host = if printed { "Kite Archer" } else { "Bosk Troll" };
            let id = put(&mut s, host, 0, surface(6));
            if granted {
                bust(&mut s, id, "Kite Archer");
            }
            let target = put(&mut s, "Cave Trolls", 1, surface(if hit { 7 } else { 8 }));
            unit_mut(&mut s, target).power_mod = 10;
            act(&mut s, 0, Action::ShootRanged {
                unit_id: id, direction: CardinalDirection::East,
            });
            assert_eq!(unit(&s, target).damage > 0, hit);
            let steps = if hit { usize::from(printed) + usize::from(granted) } else { 0 };
            for sq in [11, 16].into_iter().take(steps) {
                assert!(s.actions(Player::P0).contains(&Action::ChooseStep { dest: None }),
                    "printed {printed}, granted {granted}, step to {sq}");
                act(&mut s, 0, Action::ChooseStep { dest: Some(surface(sq)) });
                assert_eq!(unit(&s, id).sq, sq);
            }
            assert!(!s.has_pending_response());
        }
    }
}

// §182.1 and the Skirmishers of Mu FAQ. The origin and the destination
// are both in the movement path, but the whole path allows only one shot.
#[test]
fn a_granted_ranged_strike_can_fire_before_or_after_the_step() {
    for granted in [false, true] {
        for before in [true, false] {
            let mut s = realm();
            let id = bearer(&mut s, "Skirmishers of Mu", 6, granted);
            let target = put(
                &mut s,
                "Foot Soldier",
                1,
                surface(if before { 11 } else { 12 }),
            );
            let direction = CardinalDirection::North;
            assert!(s.actions(Player::P0).contains(&Action::ShootRanged {
                unit_id: id,
                direction
            }));
            act(
                &mut s,
                0,
                Action::MoveUnit {
                    unit_id: id,
                    dest: surface(7),
                },
            );
            let shoot = Action::PathShot {
                direction: Some(direction),
            };
            assert!(s.actions(Player::P0).contains(&shoot), "granted {granted}");
            if !before {
                act(&mut s, 0, Action::PathShot { direction: None });
            }
            act(&mut s, 0, shoot);
            assert_eq!(unit(&s, id).sq, 7);
            assert!(s.unit_index(target).is_none());
            assert!(!s.actions(Player::P0).contains(&shoot));
        }
    }
}

// Unland Eel refers to the bearer and triggers however the unit submerges.
fn drag(granted: bool, spell: bool) {
    let mut s = realm();
    site(&mut s, 6, 0, "Pond");
    let id = bearer(&mut s, "Unland Eel", 6, granted);
    let victim = put(&mut s, "Frog", 1, surface(6));
    if spell {
        cast_on(&mut s, "Drown", id);
    } else {
        act(
            &mut s,
            0,
            Action::MoveUnit {
                unit_id: id,
                dest: paths::submerged(6),
            },
        );
    }
    assert_eq!(unit(&s, id).region, Underwater);
    act(
        &mut s,
        0,
        Action::ChooseDrag {
            source_id: id,
            unit_id: Some(victim),
        },
    );
    assert_eq!(unit(&s, victim).region, Underwater);
}

#[test]
fn an_eel_bust_grants_drag_on_a_submerging_step() {
    for granted in [false, true] {
        drag(granted, false);
    }
}

#[test]
fn an_eel_bust_grants_drag_when_submerged_by_a_spell() {
    for granted in [false, true] {
        drag(granted, true);
    }
}

#[test]
fn an_unburrowing_bearer_can_repeat_a_nearby_deserts_genesis() {
    for granted in [false, true] {
        let mut s = realm();
        site(&mut s, 6, 0, "Valley");
        site(&mut s, 7, 1, "Red Desert");
        let id = bearer(&mut s, "Khamaseen Mummy", 6, granted);
        cast_on(&mut s, "Bury", id);
        assert_eq!(unit(&s, id).region, Underground);
        act(
            &mut s,
            0,
            Action::MoveUnit {
                unit_id: id,
                dest: surface(6),
            },
        );
        assert!(
            s.actions(Player::P0).contains(&Action::ChooseGenesisTarget {
                id: None,
                at: Some(surface(7))
            }),
            "granted {granted}"
        );
        act(
            &mut s,
            0,
            Action::ChooseGenesisTarget { id: None, at: None },
        );
    }
}

#[test]
fn adtonitums_bearer_can_deal_damage_on_stopping_before_an_attack() {
    for granted in [false, true] {
        let mut s = realm();
        let id = bearer(&mut s, "Adtonitum", 6, granted);
        let victim = put(&mut s, "Foot Soldier", 1, surface(8));
        assert!(reaches(&s, id, 8));
        act(
            &mut s,
            0,
            Action::MoveUnit {
                unit_id: id,
                dest: surface(8),
            },
        );
        act(
            &mut s,
            0,
            Action::ChooseDamage {
                origin: DamageOrigin::Unit(id),
                deal: true,
            },
        );
        assert!(s.unit_index(victim).is_none());
    }
}

// §181.1. These passives apply to an ally on another nearby square.
// Old Salt Anchorman excludes enemy spells, Driftwood Marrows excludes
// submerging even for the owner of the protected ally.
#[test]
fn a_nearby_ally_uses_the_bearers_active_protection_against_drown() {
    for (name, caster) in [("Driftwood Marrows", 0), ("Old Salt Anchorman", 1)] {
        for granted in [false, true] {
            let mut s = realm();
            site(&mut s, 6, 0, "Pond");
            bearer(&mut s, name, 5, granted);
            let ally = put(&mut s, "Bosk Troll", 0, surface(6));
            s.active_player = caster;
            for sq in [10, 11, 12, 13] {
                site(&mut s, sq, caster, "Pond");
            }
            let player = &mut s.players[usize::from(caster)];
            let caster_id = player.avatar_unit_id;
            player.hand.push(card("Drown"));
            act(
                &mut s,
                caster,
                Action::CastMagic {
                    hand_idx: 0,
                    caster_id,
                    target_sq: None,
                    target_unit: Some(ally),
                },
            );
            assert!(s.unit_index(ally).is_some(), "{name}, granted {granted}");
            assert_eq!(unit(&s, ally).region, Surface);
        }
    }
}

#[test]
fn a_bluecap_bust_keeps_its_bearers_cloud_city_from_flying() {
    for granted in [false, true] {
        let mut s = realm();
        s.sites[1] = None;
        site(&mut s, 6, 0, "Cloud City");
        let id = bearer(&mut s, "Bluecap Knockers", 6, granted);
        let action = Action::ActivateSite {
            sq: 6,
            target: SiteTarget::Destination(1),
        };
        let mut no_guard = s.clone();
        sorcery_engine::effects::move_unit_to(&mut no_guard, id, 7, Surface);
        assert!(no_guard.actions(Player::P0).contains(&action));
        assert!(!s.actions(Player::P0).contains(&action), "granted {granted}");
        assert!(s.apply(Player::P0, action).is_err());
    }
}

#[test]
fn the_bust_can_forbid_defending_or_only_moving_to_defend() {
    for (name, from, legal) in [
        ("Lumbering Giant", 7, false),
        ("Recurring Specter", 7, false),
        ("Tawny", 7, false),
        ("Zombie Horde", 7, true),
        ("Zombie Horde", 6, false),
    ] {
        for granted in [false, true] {
            let mut s = realm();
            let id = bearer(&mut s, name, from, granted);
            let attacker_id = put(&mut s, "Foot Soldier", 1, surface(7));
            let target_id = put(&mut s, "Foot Soldier", 0, surface(7));
            s.active_player = 1;
            settle(&mut s);
            let units = 1 << s.unit_index(id).unwrap();
            act(
                &mut s,
                1,
                Action::AttackUnit {
                    attacker_id,
                    target_id,
                },
            );
            assert_eq!(
                s.actions(Player::P0).contains(&Action::Defend { units }),
                legal,
                "{name}, from {from}, granted {granted}"
            );
        }
    }
}

#[test]
fn a_unit_attacked_by_a_ruffians_bearer_cannot_be_defended() {
    for granted in [false, true] {
        let mut s = realm();
        let attacker_id = bearer(&mut s, "Harassing Ruffians", 7, granted);
        let target_id = put(&mut s, "Foot Soldier", 1, surface(7));
        put(&mut s, "Foot Soldier", 1, surface(7));
        act(
            &mut s,
            0,
            Action::AttackUnit {
                attacker_id,
                target_id,
            },
        );
        assert!(s.unit_index(target_id).is_none(), "granted {granted}");
        assert!(!s.has_pending_response());
    }
}

#[test]
fn a_monstrous_lion_bust_forbids_a_site_attack() {
    for granted in [false, true] {
        let mut s = realm();
        let attacker_id = bearer(&mut s, "Monstrous Lion", 7, granted);
        site(&mut s, 7, 1, "Valley");
        let attack = Action::AttackSite { attacker_id, sq: 7 };
        assert!(!s.actions(Player::P0).contains(&attack), "granted {granted}");
        assert!(s.apply(Player::P0, attack).is_err());
    }
}

#[test]
fn a_lumbering_giant_bust_forbids_interception() {
    for granted in [false, true] {
        let mut s = realm();
        let id = bearer(&mut s, "Lumbering Giant", 7, granted);
        let attacker_id = put(&mut s, "Foot Soldier", 1, surface(6));
        s.active_player = 1;
        act(
            &mut s,
            1,
            Action::MoveUnit {
                unit_id: attacker_id,
                dest: surface(7),
            },
        );
        act(
            &mut s,
            1,
            Action::ChooseMoveAttack {
                attacker_id,
                target: None,
            },
        );
        assert!(
            !s.actions(Player::P0)
                .contains(&Action::Intercept { unit_id: Some(id) }),
            "granted {granted}"
        );
    }
}
