//! Entry restrictions on summons, teleports and layered movement grants.
use sorcery_engine::session::Player;
use super::passives::bust;
use super::*;
use sorcery_engine::cards::Keywords;
use sorcery_engine::ecs::{geometry::locations, query::BoardEvaluation};
use sorcery_engine::engine::{CemeteryCard, DeckChoice, FootprintRotation};
use sorcery_engine::grid::Region::{Underground, Underwater, Void};

// §§47.2–3 and 173.3. Harbinger can use a marked square in any corner
// of the casting area. No Man's Land still bars entry with or without it.
#[test]
fn harbinger_can_mark_any_portion_of_a_giant_without_ignoring_entry_bans() {
    use sorcery_engine::engine::{CastSource, CastTarget, MinionCost};
    let mut misses = Vec::new();
    for player in [0u8, 1] {
        for owns_part in [false, true] {
            for marked in [6, 7, 11, 12, 13] {
                for blocked in [false, true] {
                    let mut s = realm();
                    s.active_player = player;
                    let caster_id = s.players[usize::from(player)].avatar_unit_id;
                    unit_mut(&mut s, caster_id).card = card("Harbinger");
                    for sq in 0..20 {
                        let foreign = [6, 7, 11, 12].contains(&sq) && !(owns_part && sq == 7);
                        let site_name = if blocked && sq == 11 {
                            "No Man's Land"
                        } else {
                            "Valley"
                        };
                        site(
                            &mut s,
                            sq,
                            if foreign { 1 - player } else { player },
                            site_name,
                        );
                    }
                    s.harbinger_squares[usize::from(player)] = 1 | (1 << marked) | (1 << 19);
                    s.players[usize::from(player)]
                        .hand
                        .push(card("Mountain Giant"));
                    let cast = Action::CastSpell {
                        source: CastSource::Hand(0),
                        caster_id,
                        target: CastTarget::Minion {
                            dest: surface(6),
                            cost: MinionCost::MARKED,
                        },
                    };
                    let allowed = marked != 13 && !blocked;
                    let mana = s.available_mana(player);
                    let offered = s.actions(Player::try_from(player).unwrap()).contains(&cast);
                    let accepted = s.apply(Player::try_from(player).unwrap(), cast).is_ok();
                    if (offered, accepted) != (allowed, allowed) {
                        misses.push((player, owns_part, marked, blocked, offered, accepted));
                    } else {
                        assert_eq!(mana - s.available_mana(player), if allowed { 7 } else { 0 });
                    }
                }
            }
        }
    }
    assert!(misses.is_empty(), "{misses:?}");
}

fn teleport_to(s: &mut GameState, sq: u8) {
    s.players[0].hand.push(card("Teleport"));
    let caster_id = s.players[0].avatar_unit_id;
    act(
        s,
        0,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: Some(sq),
            target_unit: None,
        },
    );
}

// §§156.6 and 173.17. The Giant's portion at 12 is near the Bane at 13.
// A minion below that same site belongs to a different region.
#[test]
fn bane_of_aventis_checks_nearby_warded_minions_at_each_occupied_location() {
    let mut s = realm();
    site(&mut s, 12, 0, "Pond");
    s.sites[8] = None;
    let cases = [
        ("Paladins of Bazia", surface(14), true),
        ("Mountain Giant", surface(6), true),
        ("Bosk Troll", surface(6), false),
        (
            "Cave Trolls",
            Loc {
                sq: 14,
                region: Underground,
            },
            false,
        ),
        (
            "Frog",
            Loc {
                sq: 12,
                region: Underwater,
            },
            false,
        ),
        (
            "Phase Assassin",
            Loc {
                sq: 8,
                region: Void,
            },
            false,
        ),
    ];
    let units = cases.map(|(name, at, _)| {
        let id = put(&mut s, name, 1, at);
        unit_mut(&mut s, id).ward = true;
        id
    });
    settle(&mut s);
    assert!(units.iter().all(|&id| unit(&s, id).ward));
    s.players[0].hand.push(card("Bane of Aventis"));
    act(
        &mut s,
        0,
        Action::CastMinion {
            hand_idx: 0,
            sq: 13,
            region: Surface,
        },
    );
    assert_eq!(
        units.map(|id| unit(&s, id).controller == 0),
        cases.map(|(_, _, expected)| expected),
    );
    assert!(units.iter().all(|&id| unit(&s, id).ward));
}

// §§46.6 and 156.1,6. Carrionette summons to a nearby location, so the
// chosen casting portion supplies both the area and the region.
#[test]
fn carrionette_uses_the_neighborhood_and_region_of_the_chosen_casting_location() {
    use sorcery_engine::engine::{CastSource, CastTarget};
    let mut misses = Vec::new();
    for origin in [
        surface(6),
        surface(7),
        surface(11),
        surface(12),
        Loc {
            sq: 6,
            region: Underwater,
        },
    ] {
        let mut s = realm();
        s.sites[1] = None;
        for sq in [5, 6, 7, 9, 12, 13, 17] {
            site(
                &mut s,
                sq,
                0,
                if [6, 7, 12].contains(&sq) {
                    "Pond"
                } else {
                    "Valley"
                },
            );
        }
        let cast = if origin.region == Surface {
            let id = put(&mut s, "Mountain Giant", 0, surface(6));
            bust(&mut s, id, "Apprentice Wizard");
            Action::CastSpellFrom {
                source: CastSource::Hand(0),
                caster_id: id,
                origin,
                target: CastTarget::Magic {
                    target_sq: None,
                    target_unit: None,
                },
            }
        } else {
            Action::CastMagic {
                hand_idx: 0,
                caster_id: put(&mut s, "Sea Witch", 0, origin),
                target_sq: None,
                target_unit: None,
            }
        };
        s.players[1].cemetery.push(card("Drowned"));
        s.players[0].hand.push(card("Carrionette"));
        act(&mut s, 0, cast);
        act(
            &mut s,
            0,
            Action::ChooseCemeteryCard {
                card: Some(CemeteryCard { owner: 1, index: 0 }),
            },
        );
        let offers = s.actions(Player::P0);
        for sq in 0u8..20 {
            for region in [Surface, Underground, Underwater, Void] {
                let allowed = region == origin.region
                    && sq != 1
                    && (region == Surface || [6, 7, 12].contains(&sq))
                    && (sq % 5).abs_diff(origin.sq % 5) <= 1
                    && (sq / 5).abs_diff(origin.sq / 5) <= 1;
                let action = Action::ChooseStep {
                    dest: Some(Loc { sq, region }),
                };
                let offered = offers.contains(&action);
                let mut state = s.clone();
                let accepted = state.apply(Player::P0, action).is_ok();
                if (offered, accepted) != (allowed, allowed) {
                    misses.push((origin, sq, region, offered, accepted));
                } else if allowed {
                    let raised = state
                        .units
                        .iter()
                        .find(|u| u.card == card("Drowned"))
                        .unwrap();
                    assert_eq!(
                        (raised.controller, raised.owner, raised.sq, raised.region),
                        (0, 1, sq, region)
                    );
                }
            }
        }
    }
    assert!(misses.is_empty(), "{misses:?}");
}

// §§15.3, 166.2 and 253.3. The younger Gorgon wins by moving. A step
// by an unrelated minion or a teleport in place leaves priority intact.
// Blink can move a disabled minion, ending its time at rest.
#[test]
fn the_moving_gorgon_keeps_priority_until_the_other_gorgon_moves() {
    let mut s = realm();
    let older = put(&mut s, "Stone-gaze Gorgons", 0, surface(7));
    let younger = put(&mut s, "Stone-gaze Gorgons", 0, surface(5));
    let other = put(&mut s, "Foot Soldier", 0, surface(10));
    pass_turn(&mut s);
    pass_turn(&mut s);
    let disabled = |s: &GameState| [older, younger].map(|id| unit(s, id).is_disabled());
    assert_eq!(disabled(&s), [false, false]);
    act(
        &mut s,
        0,
        Action::MoveUnit {
            unit_id: younger,
            dest: surface(6),
        },
    );
    assert_eq!(disabled(&s), [true, false]);
    act(
        &mut s,
        0,
        Action::MoveUnit {
            unit_id: other,
            dest: surface(15),
        },
    );
    assert_eq!(disabled(&s), [true, false]);
    cast_spell(&mut s, "Blink");
    for (sq, expected) in [(7, [true, false]), (6, [false, true])] {
        let mut state = s.clone();
        act(
            &mut state,
            0,
            Action::Teleport {
                unit_id: older,
                dest: surface(sq),
            },
        );
        assert_eq!(unit(&state, older).sq, sq);
        assert_eq!(disabled(&state), expected, "pending, {sq}");
        act(
            &mut state,
            0,
            Action::DrawChoice {
                deck: DeckChoice::Spellbook,
            },
        );
        assert_eq!(disabled(&state), expected, "at rest, {sq}");
    }
}

// §§47.3, 97.1 and 173.3. A new Giant enters all four sites, including
// those outside its controller's territory. The blocker cares about allies.
#[test]
fn a_giant_cast_checks_all_four_sites_for_allied_entry_bans() {
    let mut misses = vec![];
    for owner in [0, 1] {
        for sq in [6, 7, 11, 12, 13] {
            let mut s = realm();
            site(&mut s, sq, 1, "Valley");
            put(&mut s, "Undesirables", owner, surface(sq));
            s.players[0].hand.push(card("Mountain Giant"));
            let cast = Action::CastMinion {
                hand_idx: 0,
                sq: 6,
                region: Surface,
            };
            let allowed = owner == 1 || sq == 13;
            let offered = s.actions(Player::P0).contains(&cast);
            let accepted = s.apply(Player::P0, cast).is_ok();
            if (offered, accepted) != (allowed, allowed) {
                misses.push((owner, sq, offered, accepted));
            } else if allowed {
                let giant = s
                    .units
                    .iter()
                    .find(|u| u.card == card("Mountain Giant"))
                    .unwrap();
                assert!(locations(&s, giant).eq([6, 7, 11, 12].map(surface)));
            } else {
                assert_eq!(s.players[0].hand, [card("Mountain Giant")]);
            }
        }
    }
    assert!(misses.is_empty(), "{misses:?}");
}

// §§97.1, 146.4 and 154.3. Raise Dead bypasses casting restrictions.
// Entry still uses the summoning player's allies, even for an enemy card.
#[test]
fn raise_dead_checks_entry_for_the_new_controller_at_every_portion() {
    let mut misses = vec![];
    for name in ["Foot Soldier", "Mountain Giant"] {
        for owner in [0, 1] {
            for sq in [6, 7, 11, 12, 13] {
                let mut s = realm();
                put(&mut s, "Undesirables", owner, surface(sq));
                s.players[1].cemetery.push(card(name));
                cast_spell(&mut s, "Raise Dead");
                let raise = Action::RaiseMinion { dest: surface(6) };
                let enters = sq == 6 || (name == "Mountain Giant" && [7, 11, 12].contains(&sq));
                let allowed = owner == 1 || !enters;
                let offered = s.actions(Player::P0).contains(&raise);
                let accepted = s.apply(Player::P0, raise).is_ok();
                if (offered, accepted) != (allowed, allowed) {
                    misses.push((name, owner, sq, offered, accepted));
                } else if allowed {
                    let raised = s.units.iter().find(|u| u.card == card(name)).unwrap();
                    assert_eq!((raised.owner, raised.controller, raised.sq), (1, 0, 6));
                } else {
                    act(&mut s, 0, Action::RaiseMinion { dest: surface(3) });
                }
            }
        }
    }
    assert!(misses.is_empty(), "{misses:?}");
}

// §§97.2, 146.3, 159.1 and 253.1. Both spells enter the destination.
// Neither traverses the ground between the two sites.
#[test]
fn teleportation_respects_entry_bans_but_bypasses_ground_restrictions() {
    let mut misses = Vec::new();
    for (mover, obstacle, ground_only) in [
        ("Cloud Spirit", "Scarecrow", false),
        ("Vile Imp", "Crucifix", false),
        ("Bosk Troll", "Undesirables", false),
        ("Bosk Troll", "Bailey", true),
        ("Bosk Troll", "Mountain Pass", true),
    ] {
        let mut s = realm();
        let id = put(&mut s, mover, 0, surface(6));
        match obstacle {
            "Undesirables" => {
                put(&mut s, obstacle, 0, surface(7));
            }
            "Mountain Pass" => {
                site(&mut s, 7, 1, obstacle);
                put(&mut s, "Foot Soldier", 1, surface(7));
            }
            _ => {
                artifact(&mut s, obstacle, 1, surface(7), None);
            }
        }
        let walk = Action::MoveUnit {
            unit_id: id,
            dest: surface(7),
        };
        assert!(!s.actions(Player::P0).contains(&walk), "{obstacle}");
        assert!(s.clone().apply(Player::P0, walk).is_err());
        for spell in ["Blink", "Teleport"] {
            let mut state = s.clone();
            if spell == "Blink" {
                cast_spell(&mut state, spell);
            } else {
                teleport_to(&mut state, 7);
            }
            let landing = Action::Teleport {
                unit_id: id,
                dest: surface(7),
            };
            let offered = state.actions(Player::P0).contains(&landing);
            let accepted = state.apply(Player::P0, landing).is_ok();
            if (offered, accepted) != (ground_only, ground_only) {
                misses.push((spell, obstacle, offered, accepted));
            } else {
                assert_eq!(unit(&state, id).sq, if ground_only { 7 } else { 6 });
            }
        }
    }
    assert!(misses.is_empty(), "{misses:?}");
}

// §§97.11–13, 173.11 and 177.1. The same final shape can be reached by
// translation or a half turn. Only 8 and 13 are new in either orientation.
#[test]
fn a_blinking_giant_enters_only_new_sites_even_when_rotating() {
    let mut misses = Vec::new();
    for sq in [7, 8, 12, 13] {
        let mut s = realm();
        let unit_id = put(&mut s, "Mountain Giant", 0, surface(6));
        put(&mut s, "Undesirables", 0, surface(sq));
        cast_spell(&mut s, "Blink");
        for action in [
            Action::Teleport {
                unit_id,
                dest: surface(7),
            },
            Action::TeleportFootprint {
                unit_id,
                from: surface(12),
                dest: surface(7),
                rotation: FootprintRotation::HalfTurn,
            },
        ] {
            let mut state = s.clone();
            let allowed = [7, 12].contains(&sq);
            let offered = state.actions(Player::P0).contains(&action);
            let accepted = state.apply(Player::P0, action).is_ok();
            if (offered, accepted) != (allowed, allowed) {
                misses.push((sq, action, offered, accepted));
            } else {
                let expected = if allowed {
                    [7, 8, 12, 13]
                } else {
                    [6, 7, 11, 12]
                };
                assert!(locations(&state, unit(&state, unit_id)).eq(expected.map(surface)));
            }
        }
    }
    assert!(misses.is_empty(), "{misses:?}");
}

// §§173.7, 177.1–3 and 253.2. A teleport to an entirely surface area
// can take a Giant partly in the void only by choosing its void portion.
#[test]
fn a_mixed_giant_can_change_region_only_with_the_teleported_portion() {
    let mut s = realm();
    let unit_id = put(&mut s, "Mountain Giant", 0, surface(6));
    artifact(
        &mut s,
        "All-terrain Vestments",
        0,
        surface(6),
        Some(unit_id),
    );
    s.sites[11] = None;
    settle(&mut s);
    let void = Loc {
        sq: 11,
        region: Void,
    };
    assert!(locations(&s, unit(&s, unit_id)).eq([surface(6), surface(7), void, surface(12)]));
    teleport_to(&mut s, 8);
    for from in [surface(6), surface(7), void, surface(12)] {
        for rotation in FootprintRotation::ALL {
            let action = Action::TeleportFootprint {
                unit_id,
                from,
                dest: surface(8),
                rotation,
            };
            let mut state = s.clone();
            let offered = state.actions(Player::P0).contains(&action);
            let accepted = state.apply(Player::P0, action).is_ok();
            let allowed = from == void;
            assert_eq!((offered, accepted), (allowed, allowed), "{action:?}");
            if allowed {
                let parts = locations(&state, unit(&state, unit_id)).collect::<Vec<_>>();
                assert_eq!(parts.len(), 4);
                assert!(parts.contains(&surface(8)));
                assert!(parts.iter().all(|part| part.region == Surface));
            }
        }
    }
}

// §§1.3, 163.12, 173.17 and 181.1. Both halves of the nearby test use
// the whole unit. The Pallid Bust supplies the printed passive in play.
#[test]
fn the_digging_team_grants_burrowing_from_and_to_any_nearby_portion() {
    let mut misses = Vec::new();
    for (source, target, start, end) in [
        ("Dwarven Digging Team", "Bosk Troll", 6, 7),
        ("Bosk Troll", "Bosk Troll", 6, 7),
        ("Mountain Giant", "Bosk Troll", 6, 13),
        ("Mountain Giant", "Bosk Troll", 6, 14),
        ("Dwarven Digging Team", "Mountain Giant", 13, 6),
        ("Dwarven Digging Team", "Mountain Giant", 14, 6),
    ] {
        let mut s = realm();
        for sq in [6, 7, 11, 12, 13, 14] {
            site(&mut s, sq, 0, "Valley");
        }
        let team = put(&mut s, source, 0, surface(start));
        let id = put(&mut s, target, 0, surface(end));
        if source != "Dwarven Digging Team" {
            bust(&mut s, team, "Dwarven Digging Team");
        }
        settle(&mut s);
        let expected = start != 14 && end != 14;
        let direct = s.unit_keywords(unit(&s, id)).has(Keywords::BURROWING);
        let cached = BoardEvaluation::new(&s)
            .unit_keywords(unit(&s, id))
            .has(Keywords::BURROWING);
        let burrow = Action::MoveUnit {
            unit_id: id,
            dest: Loc {
                sq: end,
                region: Underground,
            },
        };
        let offered = s.actions(Player::P0).contains(&burrow);
        let accepted = s.apply(Player::P0, burrow).is_ok();
        let result = [direct, cached, offered, accepted];
        if result != [expected; 4] {
            misses.push((source, target, start, end, result));
        } else {
            let region = if expected { Underground } else { Surface };
            assert!(locations(&s, unit(&s, id)).all(|at| at.region == region));
        }
    }
    assert!(misses.is_empty(), "{misses:?}");
}

// §§97, 253. A teleport avoids the border, but it still counts as
// entering the protected span of land. A water site is outside it.
#[test]
fn endless_fence_blocks_teleporting_a_minion_from_void_onto_the_land_span() {
    for from_void in [false, true] {
        for water in [false, true] {
            let mut s = realm();
            site(&mut s, 8, 1, "Endless Fence");
            site(&mut s, 7, 0, if water { "Pond" } else { "Valley" });
            if from_void {
                s.sites[6] = None;
            }
            let origin = Loc {
                sq: 6,
                region: if from_void { Void } else { Surface },
            };
            let unit_id = put(&mut s, "Phase Assassin", 0, origin);
            teleport_to(&mut s, 7);
            let teleport = Action::Teleport {
                unit_id,
                dest: surface(7),
            };
            let eligible = !from_void || water;
            assert_eq!(
                s.actions(Player::P0).contains(&teleport),
                eligible,
                "from {origin:?} water {water}"
            );
            assert_eq!(s.apply(Player::P0, teleport).is_ok(), eligible);
            assert_eq!(unit(&s, unit_id).sq, if eligible { 7 } else { 6 });
        }
    }
}

// §§97.1, 97.3, 154.3. A choice of summons constrained by Mock Court
// includes only sites where the token could enter for the summoner.
#[test]
fn border_militia_pays_for_a_legal_site_when_the_mock_court_limits_summons() {
    use sorcery_engine::engine::SiteSelection;
    for owner in [0, 1] {
        let mut s = realm();
        site(&mut s, 7, 1, "Valley");
        put(&mut s, "Undesirables", owner, surface(6));
        site(&mut s, 4, 0, "Mock Court");
        assert!(s.pay_mana(0, (s.available_mana(0) - 4) as u8));
        cast_spell(&mut s, "Border Militia");
        let choices = s.actions(Player::P0);
        for sq in [2, 6, 8, 12] {
            let mut branch = s.clone();
            let choice = Action::ChooseSites {
                sites: SiteSelection::Subset(1 << sq),
            };
            let legal = owner == 1 || sq != 6;
            assert_eq!(choices.contains(&choice), legal, "owner {owner}, site {sq}");
            assert_eq!(branch.apply(Player::P0, choice).is_ok(), legal);
            assert_eq!(branch.available_mana(0), if legal { 0 } else { 1 });
            assert_eq!(
                branch
                    .units
                    .iter()
                    .any(|u| u.card == card("Foot Soldier") && u.sq == sq),
                legal
            );
        }
    }
}

// §§45.3–4, 97.2. A horse may enter an unoccupied Scarecrow or Crucifix
// location. A barred rider must be left behind, even on a teleport.
#[test]
fn each_passenger_checks_its_own_entry_bans_on_a_step_or_teleport() {
    for (name, obstacle, allowed) in [
        ("Bosk Troll", "Scarecrow", true),
        ("Cloud Spirit", "Scarecrow", false),
        ("Bosk Troll", "Crucifix", true),
        ("Vile Imp", "Crucifix", false),
    ] {
        for teleport in [false, true] {
            let mut s = realm();
            let unit_id = put(&mut s, "War Horse", 0, surface(6));
            let rider = put(&mut s, name, 0, surface(6));
            let units = 1 << s.unit_index(rider).unwrap();
            act(
                &mut s,
                0,
                Action::PickUpCargo {
                    unit_id,
                    units,
                    artifacts: 0,
                },
            );
            artifact(&mut s, obstacle, 1, surface(7), None);
            let dest = surface(7);
            if teleport {
                teleport_to(&mut s, 7);
                act(&mut s, 0, Action::Teleport { unit_id, dest });
            } else {
                act(&mut s, 0, Action::MoveUnit { unit_id, dest });
            }
            assert_eq!(unit(&s, unit_id).sq, 7);
            let passenger = unit(&s, rider);
            assert_eq!(
                (passenger.sq, passenger.carried_by),
                if allowed {
                    (7, Some(unit_id))
                } else {
                    (6, None)
                },
                "{name}, {obstacle}, teleport={teleport}"
            );
        }
    }
}

// §§97.2, 146.3 and 253.1. An attack-triggered teleport has the same
// entry restrictions as a teleport initiated by a spell.
#[test]
fn the_wisp_cannot_evade_into_its_own_undesirables() {
    for owner in [0, 1] {
        let mut s = realm();
        let target_id = put(&mut s, "Wills-o'-the-Wisp", 0, surface(6));
        let attacker_id = put(&mut s, "Bosk Troll", 1, surface(6));
        put(&mut s, "Undesirables", owner, surface(7));
        s.active_player = 1;
        act(
            &mut s,
            1,
            Action::AttackUnit {
                attacker_id,
                target_id,
            },
        );
        let evade = Action::Evade {
            dest: Some(surface(7)),
        };
        assert!(s.actions(Player::P0).contains(&Action::Evade {
            dest: Some(surface(11))
        }));
        assert_eq!(s.actions(Player::P0).contains(&evade), owner == 1);
        assert_eq!(s.apply(Player::P0, evade).is_ok(), owner == 1);
        assert_eq!(unit(&s, target_id).sq, if owner == 1 { 7 } else { 6 });
    }
}
