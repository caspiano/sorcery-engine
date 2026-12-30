//! Movement privileges granted by sites and temporary adjacency.
use super::passives::{bust, reaches};
use super::*;
use sorcery_engine::engine::CardinalDirection;
use sorcery_engine::grid::Region::{Underground, Underwater, Void};
use sorcery_engine::movement::MovePath;

fn below(sq: u8) -> Loc {
    Loc {
        sq,
        region: Underground,
    }
}

fn step(s: &GameState, unit_id: u16, dest: Loc) -> [bool; 3] {
    let action = Action::MoveUnit { unit_id, dest };
    let mut after = s.clone();
    let offered = s.actions(0).contains(&action);
    let accepted = after.apply(0, action).is_ok();
    let arrived = after.unit_index(unit_id).is_some_and(|i| {
        let mover = &after.units[i];
        (mover.sq, mover.region) == (dest.sq, dest.region)
    });
    [offered, accepted, arrived]
}

// §§197.4–6. Waypoint Portal connects the Apprentice Wizard's end of
// the row to the attack. Either endpoint may be declared first.
#[test]
fn the_apprentice_wizard_can_defend_across_a_waypoint_portal() {
    for (start, end) in [(0, 4), (4, 0)] {
        for portal in [false, true] {
            let mut s = realm();
            let attacker_id = put(&mut s, "Foot Soldier", 0, surface(end));
            let target_id = put(&mut s, "Foot Soldier", 1, surface(end));
            let wizard = put(&mut s, "Apprentice Wizard", 1, surface(start));
            if portal {
                cast_spell(&mut s, "Waypoint Portal");
                for sq in [0, 4] {
                    act(&mut s, 0, Action::ChooseSquare { sq: Some(sq) });
                }
            }
            act(
                &mut s,
                0,
                Action::AttackUnit {
                    attacker_id,
                    target_id,
                },
            );
            let units = 1 << s.unit_index(wizard).unwrap();
            let defend = Action::Defend { units };
            assert_eq!(s.actions(1).contains(&defend), portal);
            assert_eq!(s.apply(1, defend).is_ok(), portal);
            assert_eq!(unit(&s, wizard).sq, if portal { end } else { start });
            assert_eq!(unit(&s, wizard).tapped, portal);
        }
    }
}

// §§181.1, 195.2 and the Key to the City FAQ. Each site grants movement
// to units in either direction. A protected bearer retains ordinary steps.
#[test]
fn site_protection_excludes_the_extra_steps_granted_by_movement_links() {
    let mut misses = Vec::new();
    for (link, mover, here, there) in [
        (
            "Astral Alcazar",
            "Vril Revenant",
            surface(6),
            Loc {
                sq: 14,
                region: Void,
            },
        ),
        ("Secret Tunnel", "Cave Trolls", below(6), below(14)),
    ] {
        for (start, dest) in [(here, there), (there, here)] {
            let mut s = realm();
            site(&mut s, 6, 0, link);
            if link == "Astral Alcazar" {
                s.sites[14] = None;
            }
            let id = put(&mut s, mover, 0, start);
            assert_eq!(step(&s, id, dest), [true; 3], "{link} at {start:?}");
            artifact(&mut s, "Key to the City", 0, start, Some(id));
            settle(&mut s);
            let local = if start.sq == 6 { 7 } else { 19 };
            let adjacent = if link == "Secret Tunnel" {
                below(local)
            } else {
                surface(local)
            };
            assert_eq!(step(&s, id, adjacent), [true; 3]);
            let result = step(&s, id, dest);
            if result != [false; 3] {
                misses.push((link, start, result));
            }
        }
    }
    assert!(misses.is_empty(), "{misses:?}");
}

// §§35.2, 149.1 and 270.1. The tunnel makes two allied sites adjacent.
// The location below a Pond is underwater, even at the end of a tunnel.
#[test]
fn a_secret_tunnel_step_still_needs_the_right_terrain_and_abilities() {
    let mut misses = Vec::new();
    for site_name in ["Valley", "Pond"] {
        for both in [false, true] {
            let mut s = realm();
            site(&mut s, 6, 0, "Secret Tunnel");
            site(&mut s, 14, 0, site_name);
            let id = put(&mut s, "Cave Trolls", 0, below(6));
            if both {
                artifact(&mut s, "All-terrain Vestments", 0, below(6), Some(id));
            }
            settle(&mut s);
            for region in [Underground, Underwater] {
                let allowed = if site_name == "Pond" {
                    both && region == Underwater
                } else {
                    region == Underground
                };
                let result = step(&s, id, Loc { sq: 14, region });
                if result != [allowed; 3] {
                    misses.push((site_name, both, region, result));
                }
            }
        }
    }
    assert!(misses.is_empty(), "{misses:?}");
}

// §§149.1, 173.9 and 197.2. At an ordinary link exit a passive power
// restriction still applies, and a 2x2 minion must fit inside the realm.
#[test]
fn secret_tunnel_cannot_bypass_power_or_size_restrictions() {
    let mut misses = Vec::new();
    for name in ["Bosk Troll", "Mountain Giant"] {
        let mut s = realm();
        for sq in [6, 7, 8, 11, 12, 13, 14] {
            site(&mut s, sq, 0, "Valley");
        }
        site(&mut s, 6, 0, "Secret Tunnel");
        if name == "Bosk Troll" {
            site(&mut s, 14, 0, "Gnome Hollows");
        }
        let id = put(&mut s, name, 0, surface(6));
        artifact(&mut s, "All-terrain Vestments", 0, surface(6), Some(id));
        act(
            &mut s,
            0,
            Action::MoveUnit {
                unit_id: id,
                dest: below(6),
            },
        );
        pass_turn(&mut s);
        pass_turn(&mut s);
        assert_eq!(step(&s, id, below(7)), [true; 3]);
        let result = step(&s, id, below(14));
        if result != [false; 3] {
            misses.push((name, result));
        }
    }
    assert!(misses.is_empty(), "{misses:?}");
}

// §§152.1–3, 173.6 and 173.11. Moving east from 5,6,10,11 to
// 6,7,11,12 leaves exactly 5 and 10. Either can pay for the departure.
#[test]
fn a_flying_giant_gets_a_free_step_off_either_departing_updraft_ridge() {
    let mut misses = Vec::new();
    for sq in [5, 10, 19] {
        let mut s = realm();
        site(&mut s, sq, 0, "Updraft Ridge");
        let unit_id = put(&mut s, "Mountain Giant", 0, surface(5));
        bust(&mut s, unit_id, "Grain Sparrow");
        assert_eq!(s.movement_range(unit(&s, unit_id)), 1);
        assert!(reaches(&s, unit_id, 6));
        let offered = reaches(&s, unit_id, 7);
        let path = MovePath::from_steps(&[surface(6), surface(7)]).unwrap();
        let movement = Action::MoveByPath {
            unit_id,
            path,
            attack: None,
        };
        let allowed = sq != 19;
        // A declared second step only spends movement if the unit still
        // has enough when it gets there (§182.2).
        s.apply(0, movement).unwrap();
        assert!(unit(&s, unit_id).tapped);
        assert!([6, 7].contains(&unit(&s, unit_id).sq));
        let arrived = unit(&s, unit_id).sq == 7;
        if (offered, arrived) != (allowed, allowed) {
            misses.push((sq, offered, arrived));
        }
    }
    assert!(misses.is_empty(), "{misses:?}");
}

// §§173.6, 179.1 and 198.4. Range belongs to the Ranged unit. Any
// occupied Vantage Hills extends a shot from its easternmost portion.
#[test]
fn vantage_hills_can_extend_a_shot_from_a_different_portion() {
    for sq in [6, 7, 11, 12, 13] {
        let mut s = realm();
        site(&mut s, sq, 0, "Vantage Hills");
        let unit_id = put(&mut s, "Mountain Giant", 0, surface(6));
        bust(&mut s, unit_id, "Skirmishers of Mu");
        let target = put(&mut s, "Foot Soldier", 1, surface(9));
        act(
            &mut s,
            0,
            Action::ShootRanged {
                unit_id,
                direction: CardinalDirection::East,
            },
        );
        act(&mut s, 0, Action::ChooseProjectileOrigin { sq: 7 });
        assert_eq!(s.unit_index(target).is_some(), sq == 13, "Hills at {sq}");
    }
}
