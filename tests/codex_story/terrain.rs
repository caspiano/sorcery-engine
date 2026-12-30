use sorcery_engine::session::Player;
use super::*;

// Codex, Span of Land and Body of Water. Every possible pattern in an
// isolated row has an independent oracle. An interval counts iff every
// square from the unit to that endpoint has the matching terrain.
#[test]
fn a_unit_counts_only_its_own_contiguous_span_or_body_even_at_depth() {
    for (name, water, depth) in [
        ("Myrmidons", false, Region::Underground),
        ("Anui Undine", true, Region::Underwater),
    ] {
        for mask in 0..32 {
            let mut state = realm();
            for sq in 0..20 {
                let inside = (5..10).contains(&sq) && (mask & (1 << (sq - 5))) != 0;
                let terrain = if inside == water { "Stream" } else { "Valley" };
                site(&mut state, terrain, sq % 2, sq);
            }
            let id = veteran(&mut state, name, 0, 5);
            for start in 0..5u8 {
                let size = (0..5)
                    .filter(|&end| {
                        (start.min(end)..=start.max(end)).all(|at| mask & (1 << at) != 0)
                    })
                    .count() as i16;
                for region in [Region::Surface, depth] {
                    if size == 0 && region == depth {
                        continue;
                    }
                    let occupant = unit_mut(&mut state, id);
                    occupant.sq = start + 5;
                    occupant.region = region;
                    let power = state.unit_power(unit(&state, id));
                    assert_eq!(power, size, "{name} {mask:05b} start {start} {region:?}");
                }
            }
        }
    }
}

// Codex, Span of Land and Body of Water. Choose a site on an unbroken row.
// Opposite terrain below the row makes the row's connected intervals exact.
fn linked_row(water: bool) -> (GameState, u16) {
    let mut state = realm();
    for sq in 0..20 {
        let name = if (sq < 5) == water {
            "Stream"
        } else {
            "Valley"
        };
        site(&mut state, name, sq % 2, sq);
    }
    let mover = veteran(&mut state, "Foot Soldier", 0, 0);
    cast(
        &mut state,
        if water {
            "Marine Voyage"
        } else {
            "Minecart Madness"
        },
        None,
        None,
    );
    play(&mut state, Action::ChooseSquare { sq: Some(2) });
    assert!(state.actions(Player::P0).contains(&step(mover, 4)));
    (state, mover)
}

fn check_links(water: bool) {
    let (state, mover) = linked_row(water);
    for absent in 0..32 {
        let mut branch = state.clone();
        for sq in 0..5 {
            if absent & (1 << sq) != 0 {
                if water {
                    site(&mut branch, "Valley", sq % 2, sq);
                } else {
                    branch.flood_site(sq, 0);
                }
            }
        }
        for start in 0..5u8 {
            unit_mut(&mut branch, mover).sq = start;
            let offers = branch.actions(Player::P0);
            for end in 0..5u8 {
                if start.abs_diff(end) <= 1 {
                    continue;
                } // An ordinary step may be legal.
                let connected = (start.min(end).min(2)..=start.max(end).max(2))
                    .all(|sq| absent & (1 << sq) == 0);
                let action = step(mover, end);
                let case = format!("removed {absent:05b}, {start} to {end}, chosen 2");
                assert_eq!(offers.contains(&action), connected, "offer, {case}");
                assert_eq!(
                    branch.clone().apply(Player::P0, action).is_ok(),
                    connected,
                    "apply, {case}"
                );
            }
        }
    }
}

#[test]
fn minecart_recalculates_the_chosen_span_after_flooding() {
    check_links(false);
}

#[test]
fn marine_voyage_recalculates_the_chosen_body_after_drying() {
    check_links(true);
}

// Codex, Site. Except for cards that prescribe a square, the legal frontier is
// adjacent to a controlled site or nearest the Avatar when no sites are held.
#[test]
fn the_frontier_contains_only_free_edge_neighbors_including_rubble() {
    for player in [0, 1] {
        for origin in 0..20u8 {
            let mut state = realm();
            state.sites.fill(None);
            site(&mut state, "Valley", player, origin);
            for sq in 0..20u8 {
                if sq != origin && sq % 3 == 0 {
                    site(&mut state, "Rubble", 1 - player, sq);
                    state.sites[usize::from(sq)].as_mut().unwrap().is_rubble = true;
                }
            }
            for sq in 0..20u8 {
                let distance = (origin / 5).abs_diff(sq / 5) + (origin % 5).abs_diff(sq % 5);
                assert_eq!(
                    state.legal_site_mask(player) & (1 << sq) != 0,
                    distance == 1
                );
            }
        }
    }
}

#[test]
fn without_sites_an_avatar_on_an_enemy_site_can_play_to_any_closest_square() {
    for player in [0, 1] {
        for source in 0..20u8 {
            let mut state = realm();
            state.active_player = player;
            let avatar = state.players[usize::from(player)].avatar_unit_id;
            unit_mut(&mut state, avatar).sq = source;
            state.players[usize::from(player)].hand.push(card("Valley"));
            state.sites.fill(None);
            site(&mut state, "Spire", 1 - player, source);
            let offers = state.actions(Player::try_from(player).unwrap());
            for sq in 0..20u8 {
                let distance = (source / 5).abs_diff(sq / 5) + (source % 5).abs_diff(sq % 5);
                let play = Action::AvatarPlaySite { hand_idx: 0, sq };
                assert_eq!(
                    offers.contains(&play),
                    distance == 1,
                    "seat {player}, {source} to {sq}"
                );
                assert_eq!(state.clone().apply(Player::try_from(player).unwrap(), play).is_ok(), distance == 1);
            }
        }
    }
}

// Codex, Water Site and Silenced. The printed frame and an externally
// supplied flood survive silence. A printed Flooded ability does not.
#[test]
fn land_water_and_void_partition_the_board_through_silence_and_flooding() {
    for (name, printed_water, ability) in [
        ("Valley", false, false),
        ("Stream", true, false),
        ("Aqueduct", true, false),
        ("Mismanaged Mortuary", false, true),
    ] {
        for silence in [false, true] {
            for flood in [false, true] {
                let mut state = realm();
                state.sites.fill(None);
                site(&mut state, name, 1, 7);
                if flood {
                    state.flood_site(7, 0);
                }
                state.sites[7].as_mut().unwrap().silenced = silence;
                let masks = state.terrain_masks();
                let water = printed_water || flood || (ability && !silence);
                assert_eq!(
                    masks.water,
                    if water { 1 << 7 } else { 0 },
                    "{name}, silence {silence}, flood {flood}"
                );
                assert_eq!(masks.land, if water { 0 } else { 1 << 7 });
                assert_eq!(masks.void, ((1 << 20) - 1) ^ (1 << 7));
                assert_eq!(state.thresholds_of(1).water, u8::from(water));
                if name == "Aqueduct" {
                    assert_eq!(state.thresholds_of(1).earth, 1);
                }
            }
        }
    }
}

// Codex, Silenced. Floodplain applies an external flood. Silencing the
// recipient suppresses its printed abilities while the grant lasts.
#[test]
fn a_silenced_recipient_keeps_floodplains_grant_until_end_of_turn() {
    use sorcery_engine::engine::SiteTarget;
    let mut state = realm();
    site(&mut state, "Floodplain", 0, 6);
    site(&mut state, "Valley", 1, 7);
    play(
        &mut state,
        Action::ActivateSite {
            sq: 6,
            target: SiteTarget::Site(7),
        },
    );
    state.sites[7].as_mut().unwrap().silenced = true;
    assert_eq!(state.thresholds_of(1).water, 1);
    assert_ne!(state.terrain_masks().water & (1 << 7), 0);
    play(&mut state, Action::EndTurn);
    assert_eq!(state.thresholds_of(1).water, 0);
    assert_eq!(state.terrain_masks().water & (1 << 7), 0);
}

#[test]
fn gaining_or_losing_water_affinity_from_a_minion_also_changes_terrain() {
    for (name, base, active) in [
        ("Tide Naiads", "Valley", true),
        ("Granary Rats", "Stream", false),
    ] {
        let mut state = realm();
        site(&mut state, base, 1, 7);
        let id = veteran(&mut state, name, 0, 7);
        for (sq, water) in [(7, active), (8, !active)] {
            unit_mut(&mut state, id).sq = sq;
            assert_eq!(state.thresholds_of(1).water, u8::from(water), "{name}");
            assert_eq!(state.terrain_masks().water & (1 << 7) != 0, water, "{name}");
        }
    }
}

#[test]
fn water_site_status_follows_conditional_affinity_when_conditions_change() {
    for (name, sq) in [
        ("Tintagel", 6),
        ("Caerleon-Upon-Usk", 7),
        ("Joyous Garde", 8),
    ] {
        let mut state = realm();
        state.sites.fill(None);
        for place in [sq + 10, sq] {
            state.sites.fill(None);
            site(&mut state, name, 1, place);
            let provides_water = place >= 15;
            assert_eq!(state.thresholds_of(1).water, u8::from(provides_water));
            let masks = state.terrain_masks();
            assert_eq!(
                masks.water & (1 << place) != 0,
                provides_water,
                "{name} on {place}"
            );
            assert_eq!(masks.land & (1 << place) != 0, !provides_water);
        }
    }
}

// Codex, Site. Ordinary site placement beneath existing occupants is not
// another entry. A Dark Alley under them must still have its first trigger.
#[test]
fn filling_a_void_or_replacing_rubble_retains_occupants_without_entry() {
    use sorcery_engine::effects::conjure_artifact_for;
    for old in [Region::Void, Region::Surface, Region::Underground] {
        let mut state = realm();
        state.sites[7] = None;
        let name = if old == Region::Void {
            "Hounds of Ondaros"
        } else {
            site(&mut state, "Rubble", 1, 7);
            state.sites[7].as_mut().unwrap().is_rubble = true;
            "Cave Trolls"
        };
        let id = summon_token_at(&mut state, name, 0, 7, old).unwrap();
        conjure_artifact_for(&mut state, "Bull Whip", 0, 7, old, Some(id));
        state.players[0].hand.push(card("Dark Alley"));
        play(&mut state, Action::AvatarPlaySite { hand_idx: 0, sq: 7 });
        let expected = if old == Region::Void {
            Region::Surface
        } else {
            old
        };
        let occupant = unit(&state, id);
        assert_eq!((occupant.sq, occupant.region), (7, expected));
        assert!(!occupant.stealth);
        assert!(!state.sites[7].unwrap().first_entry_spent);
        let gear = state.artifacts[0];
        assert_eq!(
            (gear.sq, gear.region, gear.carried_by),
            (7, expected, Some(id))
        );
    }
}

// Codex, Site. There is no separate per-site cap below the realm capacity.
#[test]
fn a_single_site_can_hold_the_same_crowd_as_the_entire_realm() {
    let mut crowded = realm();
    let mut spread = crowded.clone();
    for i in 0u8..64 {
        let put = |board: &mut GameState, square| {
            summon_token_at(board, "Foot Soldier", i % 2, square, Region::Surface)
        };
        if put(&mut spread, i % 20).is_none() {
            assert!(i > 20);
            break;
        }
        assert!(put(&mut crowded, 7).is_some(), "lost occupant {i}");
    }
    assert_eq!(crowded.units.len(), spread.units.len());
    assert!(
        crowded
            .units
            .iter()
            .filter(|u| !u.is_avatar)
            .all(|u| u.sq == 7)
    );
}

// Codex, Step. Moves Freely reduces the basic movement cost but cannot
// extend a spell's single step. Airborne still permits a diagonal step.
#[test]
fn leap_attack_offers_only_one_step_even_to_a_free_mover() {
    for origin in 0..20u8 {
        let mut state = realm();
        let dragon = veteran(&mut state, "East-West Dragon", 0, origin);
        cast(&mut state, "Leap Attack", None, None);
        play(&mut state, Action::ChooseUnit { unit_id: dragon });
        let offered = state.actions(Player::P0);
        for sq in 0..20u8 {
            let offset = (sq % 5)
                .abs_diff(origin % 5)
                .max((sq / 5).abs_diff(origin / 5));
            let action = Action::ChooseDestination { dest: surface(sq) };
            assert_eq!(offered.contains(&action), offset == 1, "{origin} to {sq}");
            assert_eq!(state.clone().apply(Player::P0, action).is_ok(), offset == 1);
        }
    }
}

#[test]
fn leap_attack_allows_an_underground_ally_to_surface_then_strike() {
    let mut state = realm();
    let id = summon_token_at(&mut state, "Cave Trolls", 0, 6, Region::Underground).unwrap();
    let enemy = veteran(&mut state, "Foot Soldier", 1, 6);
    cast(&mut state, "Leap Attack", None, None);
    play(&mut state, Action::ChooseUnit { unit_id: id });
    play(&mut state, Action::ChooseDestination { dest: surface(6) });
    assert_eq!(unit(&state, id).region, Region::Surface);
    assert!(state.unit_index(enemy).is_none());
}

// Codex, Stops. Cast onto an isolated site. The projectile enters its
// origin but cannot move or stop. Units sharing the origin take no damage.
#[test]
fn a_snowball_must_enter_another_square_to_deal_damage() {
    for origin in [0, 2, 4, 6, 8] {
        let mut state = realm();
        avatar_mut(&mut state, 0).sq = origin;
        for sq in 0..20u8 {
            if (sq % 5).abs_diff(origin % 5) + (sq / 5).abs_diff(origin / 5) == 1 {
                state.sites[usize::from(sq)] = None;
            }
        }
        let id = veteran(&mut state, "Bosk Troll", 1, origin);
        cast(&mut state, "Snowball", None, None);
        assert!(state.players[0].cemetery.contains(&card("Snowball")));
        assert_eq!((unit(&state, id).sq, unit(&state, id).damage), (origin, 0));
        assert_eq!(state.avatar_of(0).unwrap().life, 20);
    }
}

// The Flame stops with its bearer. A carried bearer does not stop at a
// waypoint while the horse still has another step on the storyline.
#[test]
fn a_passengers_flame_stops_once_at_the_end_of_the_carriers_route() {
    use sorcery_engine::effects::conjure_artifact_for;
    for on_passenger in [false, true] {
        let mut state = realm();
        avatar_mut(&mut state, 0).life = 10;
        let horse = veteran(&mut state, "War Horse", 0, 5);
        let passenger = veteran(&mut state, "Foot Soldier", 0, 5);
        let bearer = if on_passenger { passenger } else { horse };
        conjure_artifact_for(
            &mut state,
            "Flame of the First Ones",
            0,
            5,
            Region::Surface,
            Some(bearer),
        );
        conjure_artifact_for(
            &mut state,
            "Wings of Invention",
            0,
            5,
            Region::Surface,
            Some(horse),
        );
        let units = 1 << state.unit_index(passenger).unwrap();
        play(
            &mut state,
            Action::PickUpCargo {
                unit_id: horse,
                units,
                artifacts: 0,
            },
        );
        play(&mut state, step(horse, 7));
        assert_eq!(unit(&state, passenger).sq, 7);
        assert_eq!(state.artifacts[0].sq, 7);
        assert_eq!(
            state.avatar_of(0).unwrap().life,
            11,
            "passenger {on_passenger}"
        );
        assert_eq!(state.avatar_of(1).unwrap().life, 19);
    }
}

// Codex, Movement on the Storyline. To catch a surface entrant a
// submerged Shark can surface first or arrive underwater first. If
// Iceberg forbids both routes, it must remain at its starting location.
#[test]
fn the_shark_chooses_either_shortest_route_or_stays_put_if_iceberg_blocks_both() {
    use sorcery_engine::movement::MovePath;
    for blocked in [false, true] {
        let mut state = realm();
        for sq in 0..20 {
            site(
                &mut state,
                if [6, 7].contains(&sq) {
                    "Stream"
                } else {
                    "Valley"
                },
                0,
                sq,
            );
        }
        if blocked {
            site(&mut state, "Iceberg", 0, 11);
        }
        let source_id =
            summon_token_at(&mut state, "Giant Shark", 1, 6, Region::Underwater).unwrap();
        state.players[0].hand.push(card("Bosk Troll"));
        play(
            &mut state,
            Action::CastMinion {
                hand_idx: 0,
                sq: 7,
                region: Region::Surface,
            },
        );
        let prey = state
            .units
            .iter()
            .find(|u| u.card == card("Bosk Troll"))
            .unwrap()
            .id;
        if blocked {
            assert!(!state.has_pending_response());
            let shark = unit(&state, source_id);
            assert_eq!((shark.sq, shark.region), (6, Region::Underwater));
            assert_eq!(unit(&state, prey).damage, 0);
        } else {
            assert_eq!(state.action_player(), 1);
            assert_eq!(state.actions(Player::P1).len(), 2);
            for via in [
                surface(6),
                Loc {
                    sq: 7,
                    region: Region::Underwater,
                },
            ] {
                let path = MovePath::from_steps(&[via, surface(7)]).unwrap();
                let mut branch = state.clone();
                play(&mut branch, Action::Pursue { source_id, path });
                let shark = unit(&branch, source_id);
                assert_eq!((shark.sq, shark.region), (7, Region::Surface));
                assert!(branch.unit_index(prey).is_none());
            }
        }
    }
}

// Codex, Submerge and Subsurface. Check voluntary region changes in
// both directions and reject empty layers instead of inventing sites.
#[test]
fn the_kelpie_can_be_summoned_onto_or_under_water_and_spends_one_step_changing_depth() {
    for sq in [0, 6, 19] {
        for region in [Region::Underwater, Region::Surface] {
            let mut state = realm();
            site(&mut state, "Stream", 0, sq);
            state.players[0].hand.push(card("Coral-Reef Kelpie"));
            let action = Action::CastMinion {
                hand_idx: 0,
                sq,
                region,
            };
            play(&mut state, action);
            let id = state
                .units
                .iter()
                .find(|u| u.card == card("Coral-Reef Kelpie"))
                .unwrap()
                .id;
            assert_eq!(unit(&state, id).region, region);
            let dest = Loc {
                sq,
                region: if region == Region::Surface {
                    Region::Underwater
                } else {
                    Region::Surface
                },
            };
            let change = Action::MoveUnit { unit_id: id, dest };
            assert!(!state.actions(Player::P0).contains(&change), "summoning sickness");
            unit_mut(&mut state, id).entered_turn = 1;
            play(&mut state, change);
            assert_eq!(unit(&state, id).region, dest.region);
            assert!(unit(&state, id).tapped);
        }
    }
}

#[test]
fn sewer_rats_can_cross_a_subsurface_boundary_but_never_enter_a_missing_layer() {
    for (from, origin) in [
        ("Stream", Region::Underwater),
        ("Valley", Region::Underground),
    ] {
        for (to, layer) in [
            ("Stream", Some(Region::Underwater)),
            ("Valley", Some(Region::Underground)),
            ("", None),
        ] {
            let mut state = realm();
            site(&mut state, from, 0, 6);
            if layer.is_some() {
                site(&mut state, to, 0, 7);
            } else {
                state.sites[7] = None;
            }
            let id = summon_token_at(&mut state, "Sewer Rats", 0, 6, origin).unwrap();
            unit_mut(&mut state, id).entered_turn = 1;
            for region in [
                Region::Surface,
                Region::Underwater,
                Region::Underground,
                Region::Void,
            ] {
                let action = Action::MoveUnit {
                    unit_id: id,
                    dest: Loc { sq: 7, region },
                };
                assert_eq!(
                    state.actions(Player::P0).contains(&action),
                    Some(region) == layer,
                    "{from} to {to} {region:?}"
                );
                assert_eq!(
                    state.clone().apply(Player::P0, action).is_ok(),
                    Some(region) == layer
                );
            }
        }
    }
}

#[test]
fn an_oversized_minion_can_only_be_drowned_if_every_square_is_water() {
    for mask in 0..16u8 {
        let mut state = realm();
        for (n, sq) in [6, 7, 11, 12].into_iter().enumerate() {
            let name = if mask & (1 << n) == 0 {
                "Valley"
            } else {
                "Stream"
            };
            site(&mut state, name, 0, sq);
        }
        let giant = veteran(&mut state, "Mountain Giant", 1, 6);
        cast(&mut state, "Drown", None, Some(giant));
        assert_eq!(
            state.unit_index(giant).is_none(),
            mask == 15,
            "water mask {mask:04b}"
        );
        if mask != 15 {
            assert_eq!(unit(&state, giant).region, Region::Surface);
        }
    }
}

// Codex, Teleport. An unrestricted instruction can change regions.
// Blink and Displace keep within their specified distance and region.
#[test]
fn flanking_maneuver_can_teleport_between_regions() {
    for (name, site_name, region) in [
        ("Sewer Rats", "Valley", Region::Underground),
        ("Coral-Reef Kelpie", "Stream", Region::Underwater),
        ("Hounds of Ondaros", "", Region::Void),
    ] {
        let mut state = realm();
        if site_name.is_empty() {
            state.sites[18] = None;
        } else {
            site(&mut state, site_name, 0, 18);
        }
        let unit_id = veteran(&mut state, name, 0, 7);
        cast(&mut state, "Flanking Maneuver", None, None);
        play(&mut state, Action::ChooseDestination { dest: surface(7) });
        play(
            &mut state,
            Action::ChooseDestination {
                dest: Loc { sq: 18, region },
            },
        );
        play(&mut state, Action::ChooseUnit { unit_id });
        let moved = unit(&state, unit_id);
        assert_eq!((moved.sq, moved.region), (18, region));
    }
}

#[test]
fn blinking_to_the_same_location_does_not_trigger_entry() {
    for destination in [6, 7] {
        let mut state = realm();
        let unit_id = veteran(&mut state, "Bosk Troll", 0, 6);
        site(&mut state, "Bottomless Pit", 0, 6);
        site(&mut state, "Bottomless Pit", 0, 7);
        cast(&mut state, "Blink", None, None);
        play(
            &mut state,
            Action::Teleport {
                unit_id,
                dest: surface(destination),
            },
        );
        assert_eq!(state.unit_index(unit_id).is_some(), destination == 6);
    }
}

// Codex, There. Upwelling refers to the entire site on both levels.
#[test]
fn upwelling_returns_minions_and_artifacts_from_both_levels_of_the_site() {
    use sorcery_engine::effects::conjure_artifact_for;
    for (terrain, below, creature) in [
        ("Stream", Region::Underwater, "Coral-Reef Kelpie"),
        ("Valley", Region::Underground, "Cave Trolls"),
    ] {
        let mut state = realm();
        site(&mut state, terrain, 0, 7);
        let outside = veteran(&mut state, "Brown Bears", 0, 8);
        for (seat, region, name) in [(0, Region::Surface, "Bosk Troll"), (1, below, creature)] {
            summon_token_at(&mut state, name, seat, 7, region).unwrap();
            conjure_artifact_for(&mut state, "Bull Whip", seat, 7, region, None);
        }
        cast(&mut state, "Upwelling", Some(7), None);
        for (seat, name) in [(0, "Bosk Troll"), (1, creature)] {
            let hand = &state.players[seat].hand;
            assert!(hand.contains(&card(name)));
            assert!(hand.contains(&card("Bull Whip")));
        }
        assert!(state.artifacts.is_empty());
        assert!(state.unit_index(outside).is_some());
    }
}

// Codex, Underground, Underwater and Void. A legal destination for an
// ally does not grant the Avatar permission to join that teleport.
#[test]
fn the_avatar_cannot_follow_an_ally_into_the_void_or_subsurface() {
    let mut violations = vec![];
    for (name, ally, region) in [
        ("Valley", "Sewer Rats", Region::Underground),
        ("Stream", "Coral-Reef Kelpie", Region::Underwater),
        ("", "Hounds of Ondaros", Region::Void),
    ] {
        let mut state = realm();
        if name.is_empty() {
            state.sites[13] = None;
        } else {
            site(&mut state, name, 0, 13);
        }
        let id = veteran(&mut state, ally, 0, 2);
        veteran(&mut state, "Bosk Troll", 0, 6);
        cast(&mut state, "Flanking Maneuver", None, None);
        play(&mut state, Action::ChooseDestination { dest: surface(2) });
        play(
            &mut state,
            Action::ChooseDestination {
                dest: Loc { sq: 13, region },
            },
        );
        assert!(
            state
                .actions(Player::P0)
                .contains(&Action::ChooseUnit { unit_id: id })
        );
        let avatar = Action::ChooseUnit {
            unit_id: state.players[0].avatar_unit_id,
        };
        let offered = state.actions(Player::P0).contains(&avatar);
        let accepted = state.apply(Player::P0, avatar).is_ok();
        if offered || accepted {
            if accepted {
                play(&mut state, Action::ChooseUnit { unit_id: id });
            }
            violations.push((
                region,
                offered,
                accepted,
                state.avatar_of(0).unwrap().region,
            ));
        }
    }
    assert!(
        violations.is_empty(),
        "destination, offered, accepted, final Avatar region {violations:?}"
    );
}

// Codex, Voidwalk. From every eligible void, a Hound can take one step
// to the next void or to either level of an adjacent site, and back.
#[test]
fn voidwalk_connects_the_void_with_each_adjacent_region_in_one_step() {
    for (name, region) in [
        ("Valley", Region::Surface),
        ("Valley", Region::Underground),
        ("Stream", Region::Underwater),
        ("", Region::Void),
    ] {
        let mut state = realm();
        state.sites[6] = None;
        if name.is_empty() {
            state.sites[7] = None;
        } else {
            site(&mut state, name, 0, 7);
        }
        state.players[0].hand.push(card("Hounds of Ondaros"));
        play(
            &mut state,
            Action::CastMinion {
                hand_idx: 0,
                sq: 6,
                region: Region::Void,
            },
        );
        let unit_id = state
            .units
            .iter()
            .find(|u| u.card == card("Hounds of Ondaros"))
            .unwrap()
            .id;
        unit_mut(&mut state, unit_id).entered_turn = 1;
        for dest in [
            Loc { sq: 7, region },
            Loc {
                sq: 6,
                region: Region::Void,
            },
        ] {
            play(&mut state, Action::MoveUnit { unit_id, dest });
            let hound = unit(&state, unit_id);
            assert_eq!(
                (hound.sq, hound.region, hound.tapped),
                (dest.sq, dest.region, true)
            );
            unit_mut(&mut state, unit_id).tapped = false;
        }
    }
}

#[test]
fn moves_freely_lets_the_dragon_defend_across_its_row() {
    for silenced in [false, true] {
        let mut state = realm();
        let attacker_id = veteran(&mut state, "Bosk Troll", 0, 9);
        let target_id = veteran(&mut state, "Bosk Troll", 1, 9);
        let unit_id = veteran(&mut state, "East-West Dragon", 1, 5);
        unit_mut(&mut state, unit_id).silenced = silenced;
        play(
            &mut state,
            Action::AttackUnit {
                attacker_id,
                target_id,
            },
        );
        let defend = Action::ChooseDefender { unit_id };
        let join = Action::Defend {
            units: 1 << state.unit_index(unit_id).unwrap(),
        };
        let offers = state.actions(Player::P1);
        assert_eq!(
            offers.contains(&defend) || offers.contains(&join),
            !silenced,
            "{offers:?}"
        );
    }
}

// Codex, There. On the same site, Spike Trap's “here” and Upwelling's
// “there” must identify the same set of minions across both levels.
#[test]
fn here_on_a_trap_and_there_on_a_site_spell_reach_the_same_minions() {
    let mut state = realm();
    state.sites[6] = None;
    state.players[0].hand.push(card("Spike Trap"));
    play(&mut state, Action::AvatarPlaySite { hand_idx: 0, sq: 6 });
    site(&mut state, "Valley", 0, 7);
    let mut candidates = Vec::new();
    for sq in [6, 7] {
        for region in [Region::Surface, Region::Underground] {
            let id = summon_token_at(&mut state, "Cave Trolls", 1, sq, region).unwrap();
            candidates.push((id, sq == 6));
        }
    }
    let offers = state.actions(Player::P0);
    cast(&mut state, "Upwelling", Some(6), None);
    for (unit_id, inside) in candidates {
        let here = offers.contains(&Action::SpringTrap {
            sq: 6,
            target_sq: None,
            target_unit: Some(unit_id),
        });
        let there = state.unit_index(unit_id).is_none();
        assert_eq!((here, there), (inside, inside));
    }
}
