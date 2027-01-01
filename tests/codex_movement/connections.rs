//! Movement privileges granted by sites and temporary adjacency.
use sorcery_engine::session::Player;
use super::passives::{bust, reaches};
use super::*;
use sorcery_engine::engine::{CardinalDirection, SiteTarget};
use sorcery_engine::grid::Region::{Underground, Underwater, Void};
use sorcery_engine::movement::MovePath;

// §§173.9, 173.17 and 185.8. Rotate the entire situation, including
// the part of the Giant adjacent to the Dock. The Giant takes one step.
#[test]
fn innsmouth_dock_lures_the_adjacent_portion_of_a_giant_from_either_side() {
    for (player, dock, start, end) in [(1, 8, 13, 8), (0, 11, 0, 5), (1, 9, 13, 8), (0, 10, 0, 5)] {
        let mut s = realm();
        s.active_player = player;
        site(&mut s, dock, player, "Innsmouth Dock");
        let id = put(&mut s, "Mountain Giant", 1 - player, surface(start));
        let lure = Action::ActivateSite {
            sq: dock,
            target: SiteTarget::Unit(id),
        };
        act(&mut s, player, lure);
        assert_eq!(unit(&s, id).sq, end, "Dock at {dock}");
        assert!(!unit(&s, id).tapped);
        assert!(!s.actions(Player::try_from(player).unwrap()).contains(&lure));
    }
}

// §§81.1, 115.1, 185.8 and 228.6. A lure needs an available step of
// the minion's own. Protection against being moved by force is irrelevant.
#[test]
fn innsmouth_dock_needs_a_legal_step_and_can_lure_talamh_dreig() {
    let mut misses = Vec::new();
    for (name, disabled, allowed) in [
        ("Bosk Troll", false, true),
        ("Bosk Troll", true, false),
        ("Pudge Butcher", false, false),
        ("Talamh Dreig", false, true),
    ] {
        let mut s = realm();
        site(&mut s, 7, 0, "Innsmouth Dock");
        let id = put(&mut s, name, 1, surface(6));
        unit_mut(&mut s, id).disabled = disabled;
        let lure = Action::ActivateSite {
            sq: 7,
            target: SiteTarget::Unit(id),
        };
        let offered = s.actions(Player::P0).contains(&lure);
        let accepted = s.apply(Player::P0, lure).is_ok();
        let arrived = unit(&s, id).sq == 7;
        if [offered, accepted, arrived] != [allowed; 3] {
            misses.push((name, disabled, offered, accepted, arrived));
        }
    }
    assert!(misses.is_empty(), "{misses:?}");
}

fn below(sq: u8) -> Loc {
    Loc {
        sq,
        region: Underground,
    }
}

fn step(s: &GameState, unit_id: u16, dest: Loc) -> [bool; 3] {
    let action = Action::MoveUnit { unit_id, dest };
    let mut after = s.clone();
    let offered = s.actions(Player::P0).contains(&action);
    let accepted = after.apply(Player::P0, action).is_ok();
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
            assert_eq!(s.actions(Player::P1).contains(&defend), portal);
            assert_eq!(s.apply(Player::P1, defend).is_ok(), portal);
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

// §§13.2, 35.2 and 276.3–4. A link supplies adjacency. A unit needs
// its own movement keywords for each region it enters.
#[test]
fn astral_alcazar_requires_voidwalk_and_allows_an_equipped_burrower_to_return_below() {
    let void = Loc {
        sq: 14,
        region: Void,
    };
    for (name, allowed) in [("Bosk Troll", false), ("Vril Revenant", true)] {
        let mut s = realm();
        site(&mut s, 6, 0, "Astral Alcazar");
        s.sites[14] = None;
        let id = put(&mut s, name, 0, surface(6));
        assert_eq!(step(&s, id, void), [allowed; 3], "{name}");
    }
    let mut s = realm();
    site(&mut s, 6, 0, "Astral Alcazar");
    s.sites[14] = None;
    let id = put(&mut s, "Vril Revenant", 0, void);
    assert_eq!(step(&s, id, below(6)), [false; 3]);
    artifact(&mut s, "All-terrain Vestments", 0, void, Some(id));
    assert_eq!(step(&s, id, below(6)), [true; 3]);
}

#[test]
fn sewer_rats_can_change_subsurface_regions_through_a_waypoint_portal() {
    let pond = Loc {
        sq: 14,
        region: Underwater,
    };
    for (origin, dest) in [(below(6), pond), (pond, below(6))] {
        let mut s = realm();
        site(&mut s, 6, 0, "Valley");
        site(&mut s, 14, 0, "Pond");
        let id = put(&mut s, "Sewer Rats", 0, origin);
        assert_eq!(step(&s, id, dest), [false; 3]);
        cast_spell(&mut s, "Waypoint Portal");
        for sq in [6, 14] {
            act(&mut s, 0, Action::ChooseSquare { sq: Some(sq) });
        }
        assert_eq!(step(&s, id, dest), [true; 3], "{origin:?}");
    }
}

// §§13.1 and 173.9. All four Giant portions can move two squares east
// using links across a single span. A pond at one exit breaks that link.
#[test]
fn a_giant_can_take_a_minecart_step_when_every_portion_has_a_link() {
    for pond in [None, Some(8), Some(9), Some(13), Some(14)] {
        let mut s = realm();
        for sq in 0..20 {
            site(
                &mut s,
                sq,
                0,
                if pond == Some(sq) { "Pond" } else { "Valley" },
            );
        }
        let id = put(&mut s, "Mountain Giant", 0, surface(6));
        assert_eq!(step(&s, id, surface(8)), [false; 3]);
        cast_spell(&mut s, "Minecart Madness");
        act(&mut s, 0, Action::ChooseSquare { sq: Some(6) });
        assert_eq!(step(&s, id, surface(8)), [pond.is_none(); 3], "{pond:?}");
    }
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
        s.apply(Player::P0, movement).unwrap();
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

// §§173.9, 173.17. Wuthering Heights flies the portion atop it.
// Represent the displacement by the Giant's destination anchor, just
// like other one-step site movements, no matter which corner is here.
#[test]
fn wuthering_heights_flies_a_giant_from_every_portion_in_the_same_directions() {
    let mut misses = Vec::new();
    for (player, start, heights, ends) in [
        (0, 6, vec![6, 7, 11, 12], vec![0, 1, 2, 5, 7, 10, 11, 12]),
        (1, 8, vec![8, 9, 13, 14], vec![2, 3, 7, 12, 13]),
        (0, 5, vec![5, 6, 10, 11], vec![0, 1, 6, 10, 11]),
    ] {
        for sq in heights {
            let mut s = realm();
            s.active_player = player;
            site(&mut s, sq, player, "Wuthering Heights");
            let unit_id = put(&mut s, "Mountain Giant", 1 - player, surface(start));
            let actions = s.actions(Player::try_from(player).unwrap());
            for dest in 0..20 {
                let flight = Action::ActivateSite {
                    sq,
                    target: SiteTarget::Move { unit_id, dest },
                };
                let mut state = s.clone();
                let legal = ends.contains(&dest);
                let offered = actions.contains(&flight);
                let accepted = state.apply(Player::try_from(player).unwrap(), flight).is_ok();
                if (offered, accepted) != (legal, legal) {
                    misses.push((start, sq, dest, offered, accepted));
                } else {
                    assert_eq!(unit(&state, unit_id).sq, if legal { dest } else { start });
                    assert_eq!(
                        state.sites[usize::from(sq)].unwrap().activated_this_turn,
                        legal
                    );
                }
            }
        }
    }
    assert!(misses.is_empty(), "{misses:?}");
}

// §§114.3, 173.9, 173.17, 185.8. The Guile Sirens FAQ lets a
// different portion be lured even when a Giant already overlaps the site.
// The Dock also covers the subsurface, so a square alone may not identify
// which way a Megamoeba extends.
#[test]
fn dock_choices_keep_the_selected_anchor_and_depth_in_play_and_replay() {
    use sorcery_engine::session::{Choice, Session};
    let underwater = |sq| Loc {
        sq,
        region: Underwater,
    };
    for (name, dock, ends) in [
        ("Mountain Giant", 12, [surface(7), surface(11)]),
        ("Megamoeba", 7, [surface(7), underwater(7)]),
    ] {
        let mut s = realm();
        site(&mut s, dock, 0, "Innsmouth Dock");
        site(&mut s, 6, 0, "Pond");
        let unit_id = put(&mut s, name, 0, surface(6));
        if name == "Megamoeba" {
            artifact(
                &mut s,
                "All-terrain Vestments",
                0,
                surface(6),
                Some(unit_id),
            );
            act(
                &mut s,
                0,
                Action::MoveUnit {
                    unit_id,
                    dest: underwater(6),
                },
            );
        }
        let lure = |target| Action::ActivateSite { sq: dock, target };
        let step = |dest| lure(SiteTarget::Step { unit_id, dest });
        let actions = s.actions(Player::P0);
        for invalid in [
            lure(SiteTarget::Unit(unit_id)),
            lure(SiteTarget::Move { unit_id, dest: 7 }),
            step(surface(8)),
        ] {
            assert!(!actions.contains(&invalid));
            assert!(s.apply(Player::P0, invalid).is_err());
            assert_eq!(s.actions(Player::P0), actions);
        }
        for dest in ends {
            let mut host = Session::from_study_state(s.clone());
            let player = 0.try_into().unwrap();
            let request = host.decision(player).unwrap();
            assert_eq!(host.check_projection(&request), Ok(()));
            let action = step(dest);
            assert!(actions.contains(&action), "{name} -> {dest:?}, {actions:?}");
            #[cfg(feature = "serde")]
            {
                let json = serde_json::to_value(action).unwrap();
                assert_eq!(serde_json::from_value::<Action>(json).unwrap(), action);
            }
            let index = request
                .observation()
                .visible_choices
                .iter()
                .position(|&offered| offered == action)
                .unwrap();
            host.submit(player, &request, Choice::Visible(index))
                .unwrap();
            let moved = unit(host.state(), unit_id);
            assert_eq!((moved.sq, moved.region), (dest.sq, dest.region));
            assert!(
                host.state().sites[usize::from(dock)]
                    .unwrap()
                    .activated_this_turn
            );
        }
    }
}

// §§173.9, 173.17 and 228.6. Call of the Sea asks each minion to step
// toward the water, then submerges the minions there. A co-located unit
// whose only square is the Giant's anchor may not be adjacent at all.
#[test]
fn call_of_the_sea_moves_each_giant_by_its_adjacent_portion_before_submerging() {
    let mut misses = Vec::new();
    for (target, anchor) in [
        (1, 1),
        (2, 1),
        (5, 5),
        (10, 5),
        (8, 7),
        (13, 7),
        (16, 11),
        (17, 11),
    ] {
        for all_water in [false, true] {
            let mut s = realm();
            for sq in 0..20 {
                site(
                    &mut s,
                    sq,
                    0,
                    if all_water || sq == target || [0, 4, 19].contains(&sq) {
                        "Pond"
                    } else {
                        "Valley"
                    },
                );
            }
            let giant = put(&mut s, "Mountain Giant", 1, surface(6));
            artifact(&mut s, "All-terrain Vestments", 1, surface(6), Some(giant));
            let kelpie = put(&mut s, "Coral-Reef Kelpie", 1, surface(6));
            let caster_id = s.players[0].avatar_unit_id;
            s.players[0].hand.push(card("Call of the Sea"));
            act(
                &mut s,
                0,
                Action::CastMagic {
                    hand_idx: 0,
                    caster_id,
                    target_unit: None,
                    target_sq: Some(target),
                },
            );
            let giant = unit(&s, giant);
            let kelpie = unit(&s, kelpie);
            let expected_depth = if all_water { Underwater } else { Surface };
            let expected_kelpie = if [1, 5].contains(&target) {
                (target, Underwater)
            } else {
                (6, Surface)
            };
            if (giant.sq, giant.region) != (anchor, expected_depth)
                || (kelpie.sq, kelpie.region) != expected_kelpie
            {
                misses.push((
                    target,
                    all_water,
                    giant.sq,
                    giant.region,
                    kelpie.sq,
                    kelpie.region,
                ));
            }
            assert!(!giant.tapped && !kelpie.tapped);
            assert!(s.players[0].hand.is_empty());
            assert_eq!(s.players[0].cemetery.as_slice(), &[card("Call of the Sea")]);
        }
    }
    assert!(misses.is_empty(), "{misses:?}");
}

// §§57.1, 147.2 and the Megamoeba FAQ. Under Silence, a body at 6,7,12 has
// two shortest paths to 11. The spell's controller chooses the portion
// before any minion moves, including another minion with just one path.
#[test]
fn the_caster_selects_the_portion_before_call_of_the_sea_moves_the_group() {
    use sorcery_engine::ecs::geometry::occupied_squares;
    use sorcery_engine::session::{Choice, Session};
    let mut s = realm();
    let id = put(&mut s, "Megamoeba", 0, surface(6));
    act(
        &mut s,
        0,
        Action::MoveUnit {
            unit_id: id,
            dest: surface(7),
        },
    );
    pass_turn(&mut s);
    pass_turn(&mut s);
    act(
        &mut s,
        0,
        Action::MoveUnit {
            unit_id: id,
            dest: surface(12),
        },
    );
    // Silence covers 6 and 7 while leaving the Kelpie's destination clear.
    cast_aura(&mut s, "Silence", 1);
    assert!(unit(&s, id).silenced);
    for sq in [0, 4, 11] {
        site(&mut s, sq, 1, "Pond");
    }
    let kelpie = put(&mut s, "Coral-Reef Kelpie", 0, surface(10));
    s.active_player = 1;
    s.gain_mana(1, 10);
    let caster_id = s.players[1].avatar_unit_id;
    let spell = card("Call of the Sea");
    s.players[1].hand = vec![spell];
    act(
        &mut s,
        1,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: Some(11),
            target_unit: None,
        },
    );
    let choose = |from| Action::ChooseStepOrigin {
        unit_id: id,
        from: surface(from),
        dest: surface(11),
    };
    let choices = s.actions(Player::P1);
    assert_eq!(choices.len(), 2, "{choices:?}");
    assert!(s.actions(Player::P0).is_empty());
    assert!(s.players[1].hand.is_empty());
    assert!(!s.players[1].cemetery.contains(&spell));
    #[cfg(feature = "serde")]
    let pending = sorcery_engine::ecs::snapshot::capture(&s);
    assert!(s.apply(Player::P1, choose(7)).is_err());
    assert!(s.apply(Player::P0, choose(6)).is_err());
    assert_eq!(s.actions(Player::P1), choices);
    assert!(!s.players[1].cemetery.contains(&spell));
    #[cfg(feature = "serde")]
    assert_eq!(sorcery_engine::ecs::snapshot::capture(&s), pending);
    let mask = |squares: [u8; 3]| squares.into_iter().fold(0u32, |mask, sq| mask | (1 << sq));
    assert_eq!(occupied_squares(unit(&s, id)), mask([6, 7, 12]));
    assert_eq!(unit(&s, kelpie).sq, 10);
    for (from, expected) in [(6, [11, 12, 17]), (12, [5, 6, 11])] {
        let choice = choose(from);
        assert!(choices.contains(&choice));
        assert_eq!(s.pending_choice_source(Player::P1, choice), Some(spell));
        let mut host = Session::from_study_state(s.clone());
        let player = 1.try_into().unwrap();
        let request = host.decision(player).unwrap();
        assert_eq!(host.check_projection(&request), Ok(()));
        let index = request
            .observation()
            .visible_choices
            .iter()
            .position(|&a| a == choice)
            .unwrap();
        host.submit(player, &request, Choice::Visible(index))
            .unwrap();
        let mut replay = s.clone();
        #[cfg(feature = "serde")]
        let choice =
            serde_json::from_value::<Action>(serde_json::to_value(choice).unwrap()).unwrap();
        act(&mut replay, 1, choice);
        #[cfg(feature = "serde")]
        assert_eq!(
            sorcery_engine::ecs::snapshot::capture(host.state()),
            sorcery_engine::ecs::snapshot::capture(&replay),
        );
        for state in [host.state(), &replay] {
            assert_eq!(occupied_squares(unit(state, id)), mask(expected));
            assert_eq!(unit(state, id).region, Surface);
            let kelpie = unit(state, kelpie);
            assert_eq!((kelpie.sq, kelpie.region), (11, Underwater));
            assert_eq!(
                state.players[1]
                    .cemetery
                    .iter()
                    .filter(|&&card| card == spell)
                    .count(),
                1
            );
            assert!(!state.has_pending_response());
        }
    }
}

/// Square 17 is on the north row and square 2 on the south row. Codex, As If Connected: such a move "does cross borders
/// normally".
#[test]
fn a_perilous_bridge_at_the_realms_edge_stops_steps_between_the_top_and_bottom_rows() {
    // The top border is the north one for player 0, and the south one for player 1.
    for (bridge, owner) in [(None, 0), (Some(17), 0), (Some(2), 1), (Some(17), 1), (Some(2), 0)] {
        let outer = matches!((bridge, owner), (Some(17), 0) | (Some(2), 1));
        for (name, flies) in [("Bosk Troll", false), ("Cloud Spirit", true)] {
            for (from, to) in [(17, 2), (2, 17)] {
                let mut s = realm();
                put(&mut s, "Ruler of Thul", 0, surface(8));
                if let Some(sq) = bridge { site(&mut s, sq, owner, "Perilous Bridge"); }
                let mover = put(&mut s, name, 0, surface(from));
                let across = Action::MoveUnit { unit_id: mover, dest: surface(to) };
                assert_eq!(
                    s.actions(Player::P0).contains(&across), flies || !outer,
                    "{name} from {from} to {to}, player {owner}'s Bridge on {bridge:?}"
                );
            }
        }
    }
}

/// With Magellan Globe the edges are connected, so the Great Wall's top border has enemy squares behind it there too.
#[test]
fn a_great_wall_at_the_realms_edge_stops_enemy_steps_and_pushes() {
    for (wall, owner) in [(17, 0), (2, 1)] {
        for player in [0, 1] {
            for (from, to) in [(17, 2), (2, 17)] {
                let label = format!("player {player} from {from} to {to}, player {owner}'s Wall on {wall}");
                let mut s = realm();
                s.active_player = player;
                for site in s.sites.iter_mut().flatten() { site.controller = player; }
                artifact(&mut s, "Magellan Globe", 0, surface(8), None);
                site(&mut s, wall, owner, "Great Wall");
                for (seat, sq) in [(0, 9), (1, 14)] {
                    let avatar = s.players[seat].avatar_unit_id;
                    unit_mut(&mut s, avatar).sq = sq;
                }
                let mover = put(&mut s, "Bosk Troll", player, surface(from));
                let seat = Player::try_from(player).unwrap();
                let across = Action::MoveUnit { unit_id: mover, dest: surface(to) };
                assert_eq!(s.actions(seat).contains(&across), player == owner, "{label}");

                s.players[usize::from(player)].hand = vec![card("Scatter")];
                let caster_id = s.players[usize::from(player)].avatar_unit_id;
                unit_mut(&mut s, caster_id).sq = from;
                // Only the Troll is there to be pushed.
                let cast = Action::CastMagic { hand_idx: 0, caster_id, target_sq: Some(from), target_unit: None };
                act(&mut s, player, cast);
                let pushed = s.actions(seat).into_iter().any(|action| matches!(
                    action, Action::ChooseGenesisTarget { id: Some(id), at: Some(at) } if id == mover && at == surface(to)
                ));
                assert_eq!(pushed, player == owner, "{label}");
            }
        }
    }
}
