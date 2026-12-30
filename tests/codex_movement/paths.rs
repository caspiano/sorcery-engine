use super::*;
use proptest::prelude::*;
use sorcery_engine::engine::DeckChoice;
use sorcery_engine::grid::Region::Underwater;
use sorcery_engine::movement::MovePath;
use std::collections::{HashSet, VecDeque};

fn submerged(sq: u8) -> Loc {
    Loc {
        sq,
        region: Underwater,
    }
}

fn moves(state: &GameState, mover: u16) -> HashSet<Loc> {
    state
        .actions(state.active_player)
        .into_iter()
        .filter_map(|action| match action {
            Action::MoveUnit { unit_id, dest } if unit_id == mover => Some(dest),
            Action::MoveByPath { unit_id, path, .. } if unit_id == mover => path.destination(),
            _ => None,
        })
        .collect()
}

fn can_defend(state: &GameState, defender: u16) -> bool {
    let bit = 1 << state.unit_index(defender).unwrap();
    state.actions(1).contains(&Action::Defend { units: bit })
}

// Codex, Moves Freely. Search pairs of (location, paid steps left) on a
// two-level map. A depth change is an edge, as is sharing a side on one level.
// This uses no movement, distance, region or terrain helper from the engine.
fn pelleas_reach(start: Loc, sites: u32, water: u32) -> HashSet<Loc> {
    let wet = |sq| water & (1u32 << sq) != 0;
    let mut seen = HashSet::from([(start, 1u8)]);
    let mut queue = VecDeque::from([(start, 1u8)]);
    while let Some((from, left)) = queue.pop_front() {
        for sq in 0u8..20 {
            let distance = (sq % 5).abs_diff(from.sq % 5) + (sq / 5).abs_diff(from.sq / 5);
            if distance > 1 || sites & (1 << sq) == 0 {
                continue;
            }
            for to in [surface(sq), submerged(sq)] {
                if to.region == Underwater && !wet(sq) {
                    continue;
                }
                if distance + u8::from(to.region != from.region) != 1 {
                    continue;
                }
                let cost = u8::from(!wet(from.sq) || !wet(sq));
                if let Some(remaining) = left.checked_sub(cost)
                    && seen.insert((to, remaining))
                {
                    queue.push_back((to, remaining));
                }
            }
        }
    }
    seen.into_iter()
        .map(|(loc, _)| loc)
        .filter(|&loc| loc != start)
        .collect()
}

fn pelleas_board(start: Loc, sites: u32, water: u32, player: u8) -> (GameState, u16) {
    let mut state = realm();
    for sq in 0u8..20 {
        if sites & (1 << sq) == 0 {
            state.sites[usize::from(sq)] = None;
        } else {
            site(
                &mut state,
                sq,
                sq % 2,
                if water & (1 << sq) != 0 {
                    "Pond"
                } else {
                    "Valley"
                },
            );
        }
    }
    let id = put(&mut state, "Sir Pelleas", player, start);
    (state, id)
}

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: None,
        rng_seed: proptest::test_runner::RngSeed::Fixed(152),
        ..ProptestConfig::default()
    })]
    #[test]
    fn free_water_steps_match_a_search_by_location_and_remaining_cost(
        origin in 0u8..20, target in 0u8..20, underwater: bool,
        sites in 0u32..(1 << 20), water in 0u32..(1 << 20),
    ) {
        let start = if underwater { submerged(origin) } else { surface(origin) };
        let sites = sites | (1 << origin) | (1 << target) | (1 << 2) | (1 << 17);
        let water = water | (u32::from(underwater) << origin);
        let expected = pelleas_reach(start, sites, water);
        let (state, mover) = pelleas_board(start, sites, water, 0);
        let mut offered = moves(&state, mover);
        offered.remove(&start); // Some offers encode a loop back to the start.
        prop_assert_eq!(offered, expected.clone());

        // The defender uses precisely the same budget, including free steps.
        let (mut defense, defender) = pelleas_board(start, sites, water, 1);
        let attacker = put(&mut defense, "Foot Soldier", 0, surface(target));
        let victim = put(&mut defense, "Foot Soldier", 1, surface(target));
        act(&mut defense, 0, Action::AttackUnit { attacker_id: attacker, target_id: victim });
        prop_assert_eq!(can_defend(&defense, defender), start == surface(target) || expected.contains(&surface(target)));
    }
}

// A 10-step, U-shaped channel. All ten edges are free. No path through the
// void between the two arms can serve as a shortcut.
#[test]
fn a_long_body_of_water_has_no_paid_step_limit() {
    let water = [0, 1, 2, 3, 4, 9, 14, 13, 12, 11, 10]
        .into_iter()
        .fold(0, |mask, sq| mask | (1u32 << sq));
    let sites = water | (1 << 17);
    let (state, id) = pelleas_board(surface(0), sites, water, 0);
    let expected = pelleas_reach(surface(0), sites, water);
    assert!(expected.contains(&submerged(10)));
    let offered = moves(&state, id);
    let missing: Vec<_> = expected.difference(&offered).collect();
    assert!(
        missing.is_empty(),
        "missing connected locations {missing:?}"
    );
}

// A minimized generated map. The only surface route to square 2 runs
// through nine water edges. Changing depth on arrival is also free.
#[test]
fn a_depth_change_is_still_free_after_nine_water_steps() {
    let channel = [5, 10, 15, 16, 17, 12, 13, 8, 3, 2];
    let water = channel.into_iter().fold(0, |bits, sq| bits | (1u32 << sq));
    let sites = water | (1 << 14) | (1 << 18);
    let (s, id) = pelleas_board(surface(5), sites, water, 0);
    let offered = moves(&s, id);
    assert!(offered.contains(&surface(2)));
    assert!(offered.contains(&submerged(2)));
}

fn walk(state: &mut GameState, id: u16, steps: &[Loc]) {
    let path = MovePath::from_steps(steps).unwrap();
    state
        .apply(
            0,
            Action::MoveByPath {
                unit_id: id,
                path,
                attack: None,
            },
        )
        .unwrap();
}

// Codex, Moves Freely, both examples. The order of free and paid edges varies.
#[test]
fn pelleas_takes_the_exact_paths_in_both_examples() {
    let sites = 0b1010_0111 | (1 << 17);
    let water = 0b1000_0011;
    for (start, steps) in [
        (submerged(0), vec![surface(0), surface(1), surface(2)]),
        (
            surface(5),
            vec![surface(0), submerged(0), submerged(1), surface(1)],
        ),
    ] {
        let (mut state, id) = pelleas_board(start, sites, water, 0);
        if start == surface(5) {
            let prefix = MovePath::from_steps(&steps).unwrap();
            assert!(
                state
                    .route_extensions(id, prefix)
                    .iter()
                    .all(|p| p.destination() != Some(surface(2)))
            );
        }
        walk(&mut state, id, &steps);
        let mover = unit(&state, id);
        assert_eq!(
            Loc {
                sq: mover.sq,
                region: mover.region
            },
            *steps.last().unwrap()
        );
        assert!(mover.tapped);
    }
}

#[test]
fn a_printed_step_and_mad_dash_stack_on_rimland_nomads() {
    let mut state = realm();
    let id = put(&mut state, "Rimland Nomads", 0, surface(5));
    assert_eq!(state.movement_range(unit(&state, id)), 2);
    assert!(!moves(&state, id).contains(&surface(8)));
    cast_on(&mut state, "Mad Dash", id);
    act(&mut state, 0, Action::DeclareDrawSplit { sites: 0 });
    act(
        &mut state,
        0,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
    );
    assert_eq!(state.movement_range(unit(&state, id)), 3);
    assert!(moves(&state, id).contains(&surface(8)));
    assert!(!moves(&state, id).contains(&surface(9)));
    walk(&mut state, id, &[surface(6), surface(7), surface(8)]);
    assert_eq!(unit(&state, id).sq, 8);
}

// Codex, Path. Whether a unit has enough movement for the next step can
// change while resolving the path. The affected squares are 5, 6, 10 and 11.
#[test]
fn nomads_may_declare_a_second_step_before_leaving_silence() {
    let mut state = realm();
    let id = put(&mut state, "Rimland Nomads", 0, surface(6));
    cast_aura(&mut state, "Silence", 5);
    assert!(unit(&state, id).silenced);
    walk(&mut state, id, &[surface(7), surface(8)]);
    assert_eq!(unit(&state, id).sq, 8);
    assert!(!unit(&state, id).silenced);
}

#[test]
fn nomads_stop_on_entering_silence_after_spending_their_only_step() {
    let mut state = realm();
    let id = put(&mut state, "Rimland Nomads", 0, surface(7));
    cast_aura(&mut state, "Silence", 5);
    assert!(!unit(&state, id).silenced);
    walk(&mut state, id, &[surface(6), surface(5)]);
    assert_eq!(unit(&state, id).sq, 6);
    assert!(unit(&state, id).silenced);
}

#[test]
fn mariners_curse_can_supply_the_missing_depth_change_in_a_declared_path() {
    let mut state = realm();
    for sq in [7, 8] {
        site(&mut state, sq, 0, "Pond");
    }
    let id = put(&mut state, "Sir Pelleas", 0, surface(6));
    cast_aura(&mut state, "Mariner's Curse", 7);
    walk(&mut state, id, &[surface(7), submerged(8)]);
    let mover = unit(&state, id);
    assert_eq!((mover.sq, mover.region), (8, Underwater));
    assert!(state.players[0].hand.contains(&card("Mariner's Curse")));
}

// Codex, Range of Motion. Move and Attack and Defend both consider all
// ongoing effects. Neither may assume that a triggered effect will fire.
#[test]
fn a_shortcut_between_opposite_edges_extends_defense() {
    for connected in [false, true] {
        let mut state = realm();
        if connected {
            artifact(&mut state, "Magellan Globe", 1, surface(12), None);
        }
        let attacker = put(&mut state, "Foot Soldier", 0, surface(4));
        let victim = put(&mut state, "Foot Soldier", 1, surface(4));
        let wizard = put(&mut state, "Apprentice Wizard", 1, surface(0));
        act(
            &mut state,
            0,
            Action::AttackUnit {
                attacker_id: attacker,
                target_id: victim,
            },
        );
        assert_eq!(can_defend(&state, wizard), connected);
    }
}

#[test]
fn defenders_see_an_entry_ban_but_ignore_an_arrival_trigger() {
    for (name, allowed) in [("Gnome Hollows", false), ("Bottomless Pit", true)] {
        let mut state = realm();
        site(&mut state, 6, 1, name);
        let attacker = put(&mut state, "Foot Soldier", 0, surface(6));
        let troll = put(&mut state, "Bosk Troll", 1, surface(7));
        act(
            &mut state,
            0,
            Action::AttackSite {
                attacker_id: attacker,
                sq: 6,
            },
        );
        assert_eq!(can_defend(&state, troll), allowed, "{name}");
        if allowed {
            let units = 1 << state.unit_index(troll).unwrap();
            act(&mut state, 1, Action::Defend { units });
            assert!(state.unit_index(troll).is_none());
        }
    }
}

#[test]
fn a_bog_on_the_only_route_blocks_defense_but_a_giant_shark_does_not() {
    for bog in [true, false] {
        let mut state = realm();
        site(&mut state, 5, 1, "Valley");
        if bog {
            state.sites[6] = None;
            state.players[0].hand.push(card("Bog"));
            act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 6 });
            act(
                &mut state,
                0,
                Action::ChooseSiteGenesisTarget {
                    source_sq: 6,
                    target_sq: 6,
                },
            );
        } else {
            site(&mut state, 6, 0, "Pond");
            put(&mut state, "Giant Shark", 0, surface(6));
        }
        let attacker = put(&mut state, "Foot Soldier", 0, surface(5));
        let defender = put(&mut state, "Rimland Nomads", 1, surface(7));
        act(
            &mut state,
            0,
            Action::AttackSite {
                attacker_id: attacker,
                sq: 5,
            },
        );
        assert_eq!(can_defend(&state, defender), !bog, "Bog active = {bog}");
        if !bog {
            let units = 1 << state.unit_index(defender).unwrap();
            act(&mut state, 1, Action::Defend { units });
            assert!(state.unit_index(defender).is_none());
        }
    }
}

// Codex, Path. Reversing a directed edge is allowed, repeating it is not.
#[test]
fn reversals_are_legal_but_repeated_directed_steps_are_not() {
    for a in 0u8..20 {
        for b in 0u8..20 {
            if (a % 5).abs_diff(b % 5) + (a / 5).abs_diff(b / 5) != 1 {
                continue;
            }
            let mut state = realm();
            let id = put(&mut state, "Namira Cheetah", 0, surface(a));
            let there_and_back = [surface(b), surface(a)];
            let reverse = MovePath::from_steps(&there_and_back).unwrap();
            let repeat = MovePath::from_steps(&[surface(b), surface(a), surface(b)]).unwrap();
            assert!(!state.route_extensions(id, reverse).contains(&repeat));
            assert!(
                state
                    .clone()
                    .apply(
                        0,
                        Action::MoveByPath {
                            unit_id: id,
                            path: repeat,
                            attack: None,
                        }
                    )
                    .is_err()
            );
            walk(&mut state, id, &there_and_back);
            assert_eq!(unit(&state, id).sq, a);
            assert!(unit(&state, id).tapped);
        }
    }
}

#[test]
fn a_lure_allows_one_step_even_when_all_the_water_edges_are_free() {
    let mut state = realm();
    for sq in [7, 8, 12, 13] {
        site(&mut state, sq, 0, "Pond");
    }
    put(&mut state, "Foot Soldier", 0, surface(7));
    let id = put(&mut state, "Sir Pelleas", 1, surface(13));
    let caster_id = state.players[0].avatar_unit_id;
    state.players[0].hand = vec![card("Lure")];
    act(
        &mut state,
        0,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_unit: None,
            target_sq: None,
        },
    );
    let choose = |sq| Action::ChooseDestination { dest: surface(sq) };
    let choices = state.actions(0);
    assert!(choices.contains(&choose(8)) && choices.contains(&choose(12)));
    assert!(!choices.contains(&choose(7)));
    act(&mut state, 0, choose(12));
    assert_eq!(unit(&state, id).sq, 12);
    assert!(!state.has_pending_response());
}

#[test]
fn on_the_ground_depends_on_both_surface_locations_and_flight_not_the_site_type() {
    for from in ["Pond", "Valley"] {
        for to in ["Pond", "Valley"] {
            let mut state = realm();
            site(&mut state, 6, 0, from);
            site(&mut state, 7, 1, to);
            artifact(&mut state, "Bailey", 1, surface(7), None);
            let ground = put(&mut state, "Foot Soldier", 0, surface(6));
            let flyer = put(&mut state, "Cloud Spirit", 0, surface(6));
            assert!(!moves(&state, ground).contains(&surface(7)));
            assert!(moves(&state, flyer).contains(&surface(7)));
        }
    }
}

// Codex, Must Be Cast. A casting restriction is additional to normal site
// control and does not apply to a direct summon of the same card.
#[test]
fn drowned_needs_control_and_depth_only_when_cast() {
    for terrain in ["Valley", "Pond"] {
        for controller in [0, 1] {
            let mut state = realm();
            site(&mut state, 6, controller, terrain);
            state.players[0].hand = vec![card("Drowned")];
            for region in [Surface, Underwater] {
                let cast = Action::CastMinion {
                    hand_idx: 0,
                    sq: 6,
                    region,
                };
                let legal = terrain == "Pond" && controller == 0 && region == Underwater;
                assert_eq!(state.actions(0).contains(&cast), legal);
                assert_eq!(state.clone().apply(0, cast).is_ok(), legal);
            }
            let id = put(&mut state, "Drowned", 0, surface(6));
            assert_eq!(unit(&state, id).region, Surface);
        }
    }
}

#[test]
fn a_nearby_ally_on_a_diagonal_site_untaps_but_an_ally_in_a_nearby_void_does_not() {
    use sorcery_engine::grid::Region::Void;
    let mut state = realm();
    state.sites[11] = None;
    artifact(&mut state, "Belfry", 0, surface(7), None);
    let here = put(&mut state, "Foot Soldier", 0, surface(7));
    let diagonal = put(&mut state, "Foot Soldier", 0, surface(13));
    let across = put(
        &mut state,
        "Phantom Steed",
        0,
        Loc {
            sq: 11,
            region: Void,
        },
    );
    for id in [here, diagonal, across] {
        unit_mut(&mut state, id).tapped = true;
    }
    act(&mut state, 0, Action::EndTurn);
    assert!(!unit(&state, here).tapped);
    assert!(!unit(&state, diagonal).tapped);
    assert!(unit(&state, across).tapped);
}

#[test]
fn a_disabled_or_tapped_unit_has_no_range_of_motion_for_defending() {
    for sq in [6, 7] {
        for (disabled, tapped) in [(false, true), (true, false), (false, false)] {
            let mut state = realm();
            let attacker = put(&mut state, "Foot Soldier", 0, surface(6));
            let victim = put(&mut state, "Foot Soldier", 1, surface(6));
            let defender = put(&mut state, "Bosk Troll", 1, surface(sq));
            unit_mut(&mut state, defender).disabled = disabled;
            unit_mut(&mut state, defender).tapped = tapped;
            act(
                &mut state,
                0,
                Action::AttackUnit {
                    attacker_id: attacker,
                    target_id: victim,
                },
            );
            assert_eq!(can_defend(&state, defender), !disabled && !tapped);
        }
    }
}
