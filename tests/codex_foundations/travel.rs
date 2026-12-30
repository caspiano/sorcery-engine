use sorcery_engine::session::Player;
use super::*;
use sorcery_engine::effects::{burrow_minion, conjure_artifact_for};
use sorcery_engine::engine::check_state_based;
use sorcery_engine::grid::{Border, CardinalDirection};
use sorcery_engine::movement::MovePath;

fn cast(state: &mut GameState, name: &str) {
    let caster_id = state.players[0].avatar_unit_id;
    state.players[0].hand = vec![card(name)];
    play(
        state,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_unit: None,
            target_sq: None,
        },
    );
}

fn portal(state: &mut GameState, from: u8, to: u8) {
    cast(state, "Waypoint Portal");
    for sq in [from, to] {
        play(state, Action::ChooseSquare { sq: Some(sq) });
    }
}

fn walk(id: u16, sq: u8) -> Action {
    Action::MoveUnit {
        unit_id: id,
        dest: surface(sq),
    }
}

fn route(id: u16, steps: &[u8]) -> Action {
    let steps: Vec<_> = steps.iter().map(|&sq| surface(sq)).collect();
    Action::MoveByPath {
        unit_id: id,
        path: MovePath::from_steps(&steps).unwrap(),
        attack: None,
    }
}

// Airborne does not change the distance used for a spell's range.
#[test]
fn disenchant_never_counts_a_diagonal_as_one_step() {
    for origin in 0u8..20 {
        for airborne in [false, true] {
            let mut state = realm(0);
            let id = put(&mut state, "Adept Illusionist", 0, origin);
            if airborne {
                unit_mut(&mut state, id).extra_keywords = Keywords(Keywords::AIRBORNE);
            }
            state.players[0].hand = vec![card("Disenchant")];
            let spells = offers(&state, 0);
            for sq in 0u8..20 {
                let dx = (origin % 5).abs_diff(sq % 5);
                let dy = (origin / 5).abs_diff(sq / 5);
                let cast = Action::CastMagic {
                    hand_idx: 0,
                    caster_id: id,
                    target_unit: None,
                    target_sq: Some(sq),
                };
                assert_eq!(
                    spells.contains(&cast),
                    dx + dy <= 2,
                    "{origin} to {sq}, airborne {airborne}"
                );
            }
        }
    }
}

// A movement-only connection grants movement across the two players' home
// rows. It grants neither a targeting connection nor a horizontal edge.
#[test]
fn polar_explorers_link_only_the_top_and_bottom_for_movement() {
    for col in 0..5 {
        for (from, to) in [(col, col + 15), (col + 15, col)] {
            let mut state = realm(0);
            put(&mut state, "Polar Explorers", 0, from);
            let mover = put(&mut state, "Adept Illusionist", 0, from);
            let enemy = put(&mut state, "Foot Soldier", 1, to);
            state.players[0].hand = vec![card("Arc Lightning")];
            refused(
                &state,
                0,
                Action::CastMagic {
                    hand_idx: 0,
                    caster_id: mover,
                    target_unit: Some(enemy),
                    target_sq: Some(to),
                },
            );
            if col == 0 {
                refused(&state, 0, walk(mover, from + 4));
            }
            if col == 4 {
                refused(&state, 0, walk(mover, from - 4));
            }
            play(&mut state, walk(mover, to));
            assert_eq!(unit(&state, mover).sq, to);
        }
    }
}

#[test]
fn an_as_if_adjacent_step_can_be_declared_forward_or_sideways() {
    let mut state = realm(0);
    let phalanx = put(&mut state, "Dalcean Phalanx", 0, 6);
    let dragon = put(&mut state, "East-West Dragon", 0, 6);
    portal(&mut state, 6, 18);
    let mut forward = state.clone();
    play(&mut forward, walk(phalanx, 18));
    assert_eq!(unit(&forward, phalanx).sq, 18);
    // Declare the portal step as sideways. There is still one paid step south.
    // Use explicit steps since a shorter route to the same square is offered.
    let start = MovePath::from_steps(&[surface(18)]).unwrap();
    assert!(
        state
            .route_extensions(dragon, start)
            .iter()
            .any(|p| p.destination() == Some(surface(13)))
    );
    state.apply(Player::P0, route(dragon, &[18, 13])).unwrap();
    assert_eq!(unit(&state, dragon).sq, 13);
}

#[test]
fn a_waypoint_edge_can_bypass_a_wall_even_between_adjoining_sites() {
    let mut state = realm(0);
    let mover = put(&mut state, "Foot Soldier", 0, 6);
    state.players[0].hand = vec![card("Wall of Ice")];
    play(
        &mut state,
        Action::CastBorderAura {
            hand_idx: 0,
            border: Border {
                square: 6,
                direction: CardinalDirection::East,
            },
        },
    );
    refused(&state, 0, walk(mover, 7));
    portal(&mut state, 6, 7);
    play(&mut state, walk(mover, 7));
    assert_eq!(unit(&state, mover).sq, 7);
}

// Burrowing uses a full step to surface. Airborne is inactive below ground.
#[test]
fn a_burrower_must_spend_its_step_to_surface_and_cannot_fly_below() {
    for seat in [0, 1] {
        let mut state = realm(seat);
        for site in &mut state.sites {
            *site = Some(Site::played(card("Valley"), seat, site.unwrap().sq));
        }
        state.players[usize::from(seat)].hand = vec![card("Cave Trolls")];
        play(
            &mut state,
            Action::CastMinion {
                hand_idx: 0,
                sq: 6,
                region: Region::Underground,
            },
        );
        let mover = state
            .units
            .iter()
            .find(|u| u.card == card("Cave Trolls"))
            .unwrap()
            .id;
        refused(&state, seat, walk(mover, 6));
        state.turn += 2;
        unit_mut(&mut state, mover).extra_keywords = Keywords(Keywords::AIRBORNE);
        let actions = offers(&state, seat);
        for sq in 0..20 {
            let below = Action::MoveUnit {
                unit_id: mover,
                dest: Loc {
                    sq,
                    region: Region::Underground,
                },
            };
            assert_eq!(actions.contains(&below), [1, 5, 7, 11].contains(&sq));
            assert_eq!(actions.contains(&walk(mover, sq)), sq == 6);
        }
        play(&mut state, walk(mover, 6));
        assert_eq!(unit(&state, mover).region, Region::Surface);
        assert!(unit(&state, mover).tapped);
        assert!(!offers(&state, seat).contains(&walk(mover, 7)));
    }
}

#[test]
fn forced_burrowing_fails_if_even_one_part_of_the_minion_is_on_water() {
    for mask in 0u8..16 {
        let mut state = realm(0);
        for (i, sq) in [6, 7, 11, 12].into_iter().enumerate() {
            let name = if mask & (1 << i) != 0 {
                "Stream"
            } else {
                "Valley"
            };
            state.sites[sq] = Some(Site::played(card(name), 0, sq as u8));
        }
        let id = put(&mut state, "Mountain Giant", 1, 6);
        burrow_minion(&mut state, 0, id);
        assert_eq!(
            unit(&state, id).region == Region::Underground,
            mask == 0,
            "wet parts {mask:04b}"
        );
    }
}

// Seven-League Boots and Arcade of Bones should not require enumerating every
// route. The client can extend one chosen route and still reach every site.
#[test]
fn an_airborne_undead_can_mix_free_row_steps_with_all_eight_paid_steps() {
    let mut state = realm(0);
    let id = put(&mut state, "Daperyll Vampire", 0, 5);
    conjure_artifact_for(&mut state, "Arcade of Bones", 0, 7, Region::Surface, None);
    conjure_artifact_for(
        &mut state,
        "Seven-League Boots",
        0,
        5,
        Region::Surface,
        Some(id),
    );
    check_state_based(&mut state);
    let destinations: Vec<_> = offers(&state, 0)
        .into_iter()
        .filter_map(|a| match a {
            Action::MoveByPath { unit_id, path, .. } if unit_id == id => path.destination(),
            _ => None,
        })
        .collect();
    assert!(destinations.len() < 300);
    for sq in 0..20 {
        assert!(destinations.contains(&surface(sq)), "missing {sq}");
    }
    let mut path = MovePath::default();
    for sq in [6, 7, 8, 9, 14, 19, 18, 17, 16, 15, 10, 5] {
        path = state
            .route_extensions(id, path)
            .into_iter()
            .find(|p| p.destination() == Some(surface(sq)))
            .unwrap_or_else(|| panic!("missing step to {sq} after {} steps", path.len()));
    }
    state
        .apply(
            Player::P0,
            Action::MoveByPath {
                unit_id: id,
                path,
                attack: None,
            },
        )
        .unwrap();
    assert_eq!(unit(&state, id).sq, 5);
    assert!(unit(&state, id).tapped);
}

#[test]
fn polar_movement_uses_ordinary_borders_when_an_actual_edge_is_connected() {
    for (from, to, edge) in [
        (16, 1, CardinalDirection::North),
        (1, 16, CardinalDirection::South),
    ] {
        let mut state = realm(0);
        let id = put(&mut state, "Polar Bears", 0, from);
        conjure_artifact_for(&mut state, "Magellan Globe", 0, 9, Region::Surface, None);
        assert!(offers(&state, 0).contains(&walk(id, to)));
        state.players[0].hand.push(card("Wall of Ice"));
        play(
            &mut state,
            Action::CastBorderAura {
                hand_idx: 0,
                border: Border {
                    square: from,
                    direction: edge,
                },
            },
        );
        refused(&state, 0, walk(id, to));
    }
}

#[test]
fn forced_movement_needs_an_actual_connection_across_the_edge() {
    use sorcery_engine::engine::{CastSource, CastTarget, MovementTarget};
    for connected in [false, true] {
        for (from, to, dir) in [
            (16, 1, CardinalDirection::North),
            (1, 16, CardinalDirection::South),
        ] {
            let mut state = realm(0);
            let id = put(&mut state, "Polar Bears", 0, from);
            if connected {
                conjure_artifact_for(&mut state, "Magellan Globe", 0, 9, Region::Surface, None);
            }
            assert!(offers(&state, 0).contains(&walk(id, to)));
            state.players[0].hand.push(card("Windblast"));
            let caster_id = state.players[0].avatar_unit_id;
            play(
                &mut state,
                Action::CastSpell {
                    source: CastSource::Hand(0),
                    caster_id,
                    target: CastTarget::Movement(MovementTarget::Direction(dir)),
                },
            );
            assert_eq!(unit(&state, id).sq, if connected { to } else { from });
        }
    }
}

fn pursue(state: &GameState) -> Vec<u8> {
    let caster = state.players[0].avatar_unit_id;
    let mut steps: Vec<u8> = offers(state, 0)
        .into_iter()
        .filter_map(|a| match a {
            Action::ActivateAbility {
                source_id,
                ability: Activation::Printed { target_sq, .. },
            } if source_id == caster => target_sq,
            _ => None,
        })
        .collect();
    steps.sort();
    steps
}

#[test]
fn the_closest_evil_is_measured_in_legal_steps_around_a_wall() {
    let mut state = realm(0);
    let id = state.players[0].avatar_unit_id;
    unit_mut(&mut state, id).card = card("Persecutor");
    unit_mut(&mut state, id).sq = 6;
    put(&mut state, "Lesser Blood Demon", 1, 8);
    assert_eq!(pursue(&state), [7]);
    state.players[0].hand.push(card("Wall of Ice"));
    play(
        &mut state,
        Action::CastBorderAura {
            hand_idx: 0,
            border: Border {
                square: 6,
                direction: CardinalDirection::East,
            },
        },
    );
    refused(&state, 0, walk(id, 7));
    // Each of the two shortest paths now needs four legal steps.
    assert_eq!(pursue(&state), [1, 11]);
    put(&mut state, "Lesser Blood Demon", 1, 15);
    // Three steps to the second enemy beat four steps to the first.
    assert_eq!(pursue(&state), [5, 11]);
}

#[test]
fn the_closest_evil_can_change_when_a_portal_opens() {
    let mut state = realm(0);
    let id = state.players[0].avatar_unit_id;
    unit_mut(&mut state, id).card = card("Persecutor");
    unit_mut(&mut state, id).sq = 6;
    put(&mut state, "Lesser Blood Demon", 1, 9);
    put(&mut state, "Lesser Blood Demon", 1, 19);
    assert_eq!(pursue(&state), [7]);
    portal(&mut state, 6, 18);
    assert_eq!(pursue(&state), [18]);
    play(
        &mut state,
        Action::activate(
            id,
            Activation::Printed {
                slot: 0,
                target_sq: Some(18),
                target_unit: None,
            },
        ),
    );
    assert_eq!(unit(&state, id).sq, 18);
}

// Only a non-minion aura ignores the surface / void boundary. Use the same
// cast and switch just the decision in Enchantress's reaction.
#[test]
fn animating_an_aura_removes_its_free_pass_across_the_void_boundary() {
    for animate in [false, true] {
        let mut state = realm(0);
        state.sites[8] = None;
        state.players[0].hand.push(card("Flood"));
        play(
            &mut state,
            Action::CastAura {
                hand_idx: 0,
                anchor_sq: 6,
            },
        );
        let id = state.auras[0].id;
        let caster_id = state.players[0].avatar_unit_id;
        unit_mut(&mut state, caster_id).card = card("Enchantress");
        state.players[0].hand.push(card("Windblast"));
        play(
            &mut state,
            Action::CastMagic {
                hand_idx: 0,
                caster_id,
                target_sq: None,
                target_unit: None,
            },
        );
        play(
            &mut state,
            Action::AnimateAura {
                aura_id: animate.then_some(id),
            },
        );
        play(
            &mut state,
            Action::ChooseDirection {
                direction: CardinalDirection::East,
            },
        );
        let expected = if animate {
            [6, 7, 11, 12]
        } else {
            [7, 8, 12, 13]
        };
        assert_eq!(
            state.auras[0].sq_mask,
            expected.into_iter().fold(0, |m, i| m | (1 << i))
        );
        assert_eq!(state.unit_index(id).is_some(), animate);
    }
}

// Codex, Burrowing. The reverse of surfacing also uses the whole step.
#[test]
fn cave_trolls_spend_their_step_to_burrow_directly_below() {
    for seat in [0, 1] {
        let mut state = realm(seat);
        let unit_id = put(&mut state, "Cave Trolls", seat, 6);
        let below = |sq| Action::MoveUnit {
            unit_id,
            dest: Loc {
                sq,
                region: Region::Underground,
            },
        };
        refused(&state, seat, below(5));
        play(&mut state, below(6));
        let troll = unit(&state, unit_id);
        assert_eq!((troll.sq, troll.region), (6, Region::Underground));
        assert!(troll.tapped);
        refused(&state, seat, below(5));
    }
}

fn mirrored_realm(seat: u8) -> GameState {
    let mut state = realm(seat);
    for sq in 0..20u8 {
        let name = ["Spire", "Valley", "Stream", "Wasteland"][usize::from(sq.min(19 - sq) % 4)];
        state.sites[usize::from(sq)] = Some(Site::played(card(name), u8::from(sq >= 10), sq));
    }
    state
}

// Codex, Oversized Units. Each occupied portion takes the same step. A
// portion cannot cross the maze's edge just because another remains inside.
#[test]
fn the_maze_confines_each_moving_portion_of_a_giant() {
    for (seat, anchor) in [(0, 6u8), (1, 7u8)] {
        for maze in 0..20u8 {
            let mut state = mirrored_realm(seat);
            put(&mut state, "Maze Minotaur", 1 - seat, maze);
            let giant = put(&mut state, "Mountain Giant", seat, anchor);
            let inside =
                |sq: u8| (sq / 5).abs_diff(maze / 5) <= 1 && (sq % 5).abs_diff(maze % 5) <= 1;
            let actions = offers(&state, seat);
            for dest in [anchor - 5, anchor - 1, anchor + 1, anchor + 5] {
                let valid = [0, 1, 5, 6]
                    .into_iter()
                    .all(|part| !inside(anchor + part) || inside(dest + part));
                let step = walk(giant, dest);
                assert_eq!(
                    actions.contains(&step),
                    valid,
                    "{anchor} to {dest}, maze {maze}"
                );
                let mut branch = state.clone();
                assert_eq!(
                    branch.apply(Player::try_from(seat).unwrap(), step).is_ok(),
                    valid,
                    "{anchor} to {dest}, maze {maze}"
                );
            }
        }
    }
}

#[test]
fn a_giant_cannot_leave_the_maze_by_declaring_an_attack_with_the_step() {
    use sorcery_engine::engine::AttackTarget;
    for (maze, dest, allowed) in [(13, 7, true), (13, 1, false), (1, 7, false), (1, 1, true)] {
        let mut state = mirrored_realm(0);
        put(&mut state, "Maze Minotaur", 1, maze);
        let giant = put(&mut state, "Mountain Giant", 0, 6);
        state.sites[dest] = Some(Site::played(card("Valley"), 1, dest as u8));
        let action = Action::MoveByPath {
            unit_id: giant,
            path: MovePath::from_steps(&[surface(dest as u8)]).unwrap(),
            attack: Some(AttackTarget::Site),
        };
        assert_eq!(
            state.apply(Player::P0, action).is_ok(),
            allowed,
            "step to {dest}, maze {maze}"
        );
    }
}

// Codex, Forced Movement. The opponent can make a minion take a step,
// but it remains the minion's own step. Pushes and teleports are forced.
#[test]
fn the_maze_restricts_led_astray_but_allows_a_push_and_a_teleport() {
    use sorcery_engine::engine::{CastSource, CastTarget, MovementTarget};
    let mut state = realm(0);
    put(&mut state, "Maze Minotaur", 0, 6);
    let trapped = put(&mut state, "Foot Soldier", 1, 7);
    put(&mut state, "Bosk Troll", 1, 7);
    let mut push = state.clone();
    let caster_id = state.players[0].avatar_unit_id;
    state.players[0].hand.push(card("Led Astray"));
    play(
        &mut state,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: Some(7),
            target_unit: None,
        },
    );
    play(&mut state, Action::ChooseUnit { unit_id: trapped });
    play(&mut state, Action::ChooseEntity { entity_id: None });
    refused(&state, 0, Action::ChooseDestination { dest: surface(8) });
    play(&mut state, Action::ChooseDestination { dest: surface(2) });
    assert_eq!(unit(&state, trapped).sq, 2);

    push.players[0].hand.push(card("Whirlwind"));
    play(
        &mut push,
        Action::CastSpell {
            source: CastSource::Hand(0),
            caster_id,
            target: CastTarget::Movement(MovementTarget::Rotation {
                anchor: 7,
                clockwise: false,
            }),
        },
    );
    assert_eq!(unit(&push, trapped).sq, 8);

    let mut blink = realm(0);
    put(&mut blink, "Maze Minotaur", 1, 6);
    let ally = put(&mut blink, "Foot Soldier", 0, 7);
    cast(&mut blink, "Blink");
    play(
        &mut blink,
        Action::Teleport {
            unit_id: ally,
            dest: surface(8),
        },
    );
    assert_eq!(unit(&blink, ally).sq, 8);
}

// Codex, Burrowing or Submerging Oversized Units. Trial by Water targets
// a nearby minion. The attempt to submerge it needs water under every part.
#[test]
fn trial_by_water_checks_the_whole_footprint_at_resolution_after_ward() {
    for (seat, anchor, ally) in [(0, 13u8, 13), (1, 0, 6)] {
        for wet in 0..16 {
            for (owner, ward) in [
                (seat, false),
                (seat, true),
                (1 - seat, false),
                (1 - seat, true),
            ] {
                let mut state = mirrored_realm(seat);
                for (i, delta) in [0, 1, 5, 6].into_iter().enumerate() {
                    let sq = anchor + delta;
                    let water = wet & (1 << i) != 0;
                    if (state.terrain_masks().water & (1 << sq) != 0) != water {
                        let name = if water { "Stream" } else { "Valley" };
                        state.sites[usize::from(sq)] = Some(Site::played(card(name), 1 - seat, sq));
                    }
                }
                let giant = put(&mut state, "Mountain Giant", owner, anchor);
                unit_mut(&mut state, giant).extra_keywords.0 |= Keywords::SUBMERGE;
                unit_mut(&mut state, giant).ward = ward;
                put(&mut state, "Sir Tristan", seat, ally);
                let player = &mut state.players[usize::from(seat)];
                player.hand.push(card("Trial by Water"));
                let caster_id = player.avatar_unit_id;
                play(
                    &mut state,
                    Action::CastMagic {
                        hand_idx: 0,
                        caster_id,
                        target_sq: None,
                        target_unit: Some(giant),
                    },
                );
                let giant = unit(&state, giant);
                let blocked = ward && owner != seat;
                assert_eq!(giant.ward, ward && !blocked);
                assert_eq!(
                    giant.region,
                    if wet == 15 && !blocked {
                        Region::Underwater
                    } else {
                        Region::Surface
                    },
                    "seat {seat}, water {wet:04b}, Ward {ward}"
                );
            }
        }
    }
}
