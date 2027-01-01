use sorcery_engine::session::Player;
use super::*;
use proptest::prelude::*;
use sorcery_engine::cards::Keywords;
use sorcery_engine::engine::DeckChoice;
use sorcery_engine::grid::Region::Underwater;
use sorcery_engine::movement::MovePath;
use std::collections::{HashSet, VecDeque};

pub(super) fn submerged(sq: u8) -> Loc {
    Loc {
        sq,
        region: Underwater,
    }
}

fn moves(state: &GameState, mover: u16) -> HashSet<Loc> {
    state
        .actions(Player::try_from(state.active_player).unwrap())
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
    state.actions(Player::P1).contains(&Action::Defend { units: bit })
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

pub(super) fn pelleas_board(start: Loc, sites: u32, water: u32, player: u8) -> (GameState, u16) {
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
            Player::P0,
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
    cast_spell(&mut state, "Mad Dash");
    act(&mut state, 0, Action::DeclareDrawSplit { sites: 0 });
    act(
        &mut state,
        0,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
    );
    assert_eq!(state.movement_range(unit(&state, id)), 2);
    act(&mut state, 0, Action::ChooseUnit { unit_id: id });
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

fn gate_crossing() -> (GameState, Loc, Loc) {
    let mut state = realm();
    site(&mut state, 6, 0, "Planar Gate");
    let [near, far] = [7, 8].map(|sq| {
        state.sites[usize::from(sq)] = None;
        Loc {
            sq,
            region: sorcery_engine::grid::Region::Void,
        }
    });
    (state, near, far)
}

// §§182.2, 234.1 and 276.3. The opponent declares the whole walk before
// the Goblin departs. A temporary grant must survive both void squares.
#[test]
fn the_goblin_declares_its_entire_gate_crossing_before_leaving_treasure() {
    let (mut state, near, far) = gate_crossing();
    let id = sorcery_engine::effects::summon_token(&mut state, card("Loot Goblin"), 0, 6, Surface)
        .unwrap();
    settle(&mut state);
    for action in [
        Action::ChooseStep { dest: Some(near) },
        Action::ChooseStep { dest: Some(far) },
        Action::ChooseSquare { sq: Some(9) },
        Action::ChooseSquare { sq: Some(14) },
        Action::ChooseSquare { sq: Some(19) },
    ] {
        assert_eq!(state.action_player(), 1);
        assert_eq!(unit(&state, id).sq, 6);
        assert!(state.artifacts.is_empty());
        act(&mut state, 1, action);
    }
    let goblin = unit(&state, id);
    assert_eq!((goblin.sq, goblin.region), (19, Surface));
    assert!(!state.unit_keywords(goblin).has(Keywords::VOIDWALK));
    for sq in [6, 9, 14] {
        assert!(
            state
                .artifacts
                .iter()
                .any(|a| a.sq == sq && a.card == card("Treasure"))
        );
    }
    assert!(!state.has_pending_response());
}

// §§149.1, 197.1–2 and 276.3. Reaching 9 in four steps from 5 requires
// crossing the Gate at 6. Either surface detour takes six steps.
#[test]
fn a_gate_reached_mid_walk_extends_both_the_move_menu_and_defense() {
    for active_gate in [false, true] {
        let (mut state, near, far) = gate_crossing();
        if !active_gate {
            site(&mut state, 6, 0, "Valley");
        }
        let mut defense = state.clone();
        let id = put(&mut state, "Namira Cheetah", 0, surface(5));
        assert_eq!(moves(&state, id).contains(&surface(9)), active_gate);
        if active_gate {
            walk(&mut state, id, &[surface(6), near, far, surface(9)]);
            let cat = unit(&state, id);
            assert_eq!((cat.sq, cat.region, cat.tapped), (9, Surface, true));
        }
        let defender = put(&mut defense, "Namira Cheetah", 1, surface(5));
        let attacker_id = put(&mut defense, "Foot Soldier", 0, surface(9));
        let target_id = put(&mut defense, "Foot Soldier", 1, surface(9));
        act(
            &mut defense,
            0,
            Action::AttackUnit {
                attacker_id,
                target_id,
            },
        );
        assert_eq!(can_defend(&defense, defender), active_gate);
    }
}

// §§182.2–3 and 276.3. Reversing an edge is normally legal. The extra
// paid step here can go to 14, but the Gate grant has ended on 9.
#[test]
fn gate_route_extensions_keep_voidwalk_only_until_the_first_exit() {
    let (mut state, near, far) = gate_crossing();
    let id = put(&mut state, "Namira Cheetah", 0, surface(6));
    let extensions = |prefix: &[Loc]| {
        state
            .route_extensions(id, MovePath::from_steps(prefix).unwrap())
            .into_iter()
            .filter_map(MovePath::destination)
            .collect::<HashSet<_>>()
    };
    assert!(extensions(&[near]).contains(&far));
    let while_in_void = extensions(&[near, far]);
    assert!(while_in_void.contains(&near));
    assert!(while_in_void.contains(&surface(9)));
    assert_eq!(
        extensions(&[near, far, surface(9)]),
        HashSet::from([surface(4), surface(14)])
    );
    walk(&mut state, id, &[near, far, surface(9), far]);
    let cat = unit(&state, id);
    assert_eq!((cat.sq, cat.region), (9, Surface));
    assert!(!state.unit_keywords(cat).has(Keywords::VOIDWALK));
}

// Losing the Gate's grant must leave independent sources of Voidwalk intact.
#[test]
fn a_gate_exit_keeps_an_independent_voidwalk_grant() {
    let (mut state, near, far) = gate_crossing();
    let id = put(&mut state, "Namira Cheetah", 0, surface(6));
    unit_mut(&mut state, id).temp_keywords.0 |= Keywords::VOIDWALK;
    let prefix = MovePath::from_steps(&[near, far, surface(9)]).unwrap();
    let steps = [near, far, surface(9), far];
    assert!(
        state
            .route_extensions(id, prefix)
            .contains(&MovePath::from_steps(&steps).unwrap())
    );
    walk(&mut state, id, &steps);
    let cat = unit(&state, id);
    assert_eq!((cat.sq, cat.region), (far.sq, far.region));
    assert!(state.unit_keywords(cat).has(Keywords::VOIDWALK));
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
                        Player::P0,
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
    let choices = state.actions(Player::P0);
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
                assert_eq!(state.actions(Player::P0).contains(&cast), legal);
                assert_eq!(state.clone().apply(Player::P0, cast).is_ok(), legal);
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

// Carry a route through two packed-word boundaries. The return leg is
// submerged, so no directed edge is repeated, and the complete detour
// costs no movement even though a direct route is much shorter.
#[test]
fn a_long_surface_and_submerged_detour_preserves_every_step() {
    assert!(std::mem::size_of::<Action>() <= 40);
    let all = (1u32 << 20) - 1;
    let (mut s, id) = pelleas_board(surface(0), all, all, 0);
    let surface_path = [1, 2, 3, 4, 9, 8, 7, 6, 5, 10, 11, 12, 13];
    let steps: Vec<_> = surface_path
        .into_iter()
        .map(surface)
        .chain(surface_path.into_iter().rev().map(submerged))
        .chain([submerged(0)])
        .collect();
    let route = MovePath::from_steps(&steps).unwrap();
    assert_eq!(route.len(), steps.len());
    assert_eq!(route.steps().collect::<Vec<_>>(), steps);
    assert_eq!(route.destination(), Some(submerged(0)));
    let mut prefix = MovePath::default();
    for expected in &steps {
        prefix = s
            .route_extensions(id, prefix)
            .into_iter()
            .find(|option| option.destination() == Some(*expected))
            .unwrap_or_else(|| panic!("missing {expected:?} after {prefix:?}"));
    }
    assert_eq!(prefix, route);
    walk(&mut s, id, &steps);
    assert!(!unit(&s, id).tapped);
    act(&mut s, 0, Action::FinishSelection);
    let mover = unit(&s, id);
    assert_eq!((mover.sq, mover.region), (0, Underwater));
    assert!(mover.tapped);
}

// Visit every pond on each level and then take unused directed edges.
// The mover catches up to its original position at step 40, with both
// the first surface edge and the first packed word already behind it.
pub(super) fn pond_detour() -> Vec<Loc> {
    let snake = [
        1, 2, 3, 4, 9, 8, 7, 6, 5, 10, 11, 12, 13, 14, 19, 18, 17, 16, 15,
    ];
    snake
        .into_iter()
        .map(surface)
        .chain(snake.into_iter().rev().map(submerged))
        .chain([submerged(0), surface(0)])
        .chain([5, 6, 11, 16, 17, 12, 7, 2, 1, 0].map(surface))
        .chain([0, 5, 10, 15, 10, 11, 6].map(submerged))
        .collect()
}

fn extend(to: Loc) -> Action {
    Action::ChooseStep { dest: Some(to) }
}

#[test]
fn free_movement_can_stop_or_continue_across_multiple_declared_chunks() {
    use sorcery_engine::effects::HookKind;
    use sorcery_engine::engine::apply_action_with;
    let all = (1u32 << 20) - 1;
    let (mut s, id) = pelleas_board(surface(0), all, all, 0);
    let steps = pond_detour();
    assert_eq!(steps.len(), 57);
    walk(&mut s, id, &steps[..MovePath::CAPACITY]);
    let choices = s.actions(Player::P0);
    assert!(s.apply(Player::P1, extend(steps[MovePath::CAPACITY])).is_err());
    assert!(s.apply(Player::P0, Action::EndTurn).is_err());
    assert!(s.apply(Player::P0, extend(surface(19))).is_err());
    assert_eq!(s.actions(Player::P0), choices);
    for (i, &step) in steps.iter().enumerate().skip(MovePath::CAPACITY) {
        let mover = unit(&s, id);
        assert_eq!((mover.sq, mover.region, mover.tapped), (0, Surface, false));
        if i == 31 {
            let mut early = s.clone();
            act(&mut early, 0, Action::FinishSelection);
            let mover = unit(&early, id);
            let dest = steps[i - 1];
            assert_eq!(
                (mover.sq, mover.region, mover.tapped),
                (dest.sq, dest.region, true)
            );
        }
        if i == 40 {
            let choices = s.actions(Player::P0);
            assert!(!choices.contains(&extend(surface(1))));
            assert!(s.apply(Player::P0, extend(surface(1))).is_err());
            assert_eq!(s.actions(Player::P0), choices);
        }
        act(&mut s, 0, extend(step));
    }
    let mut trace = vec![];
    apply_action_with::<true, _>(
        &mut s,
        0,
        Action::FinishSelection,
        &sorcery_engine::StaticScriptRegistry::build(),
        &mut trace,
    )
    .unwrap();
    let visited: Vec<_> = trace
        .iter()
        .filter_map(|hit| match hit.hook_kind {
            HookKind::MovementStep { mover, to } if mover == id => Some(to),
            _ => None,
        })
        .collect();
    assert_eq!(visited, steps);
    let mover = unit(&s, id);
    assert_eq!(
        (mover.sq, mover.region, mover.tapped),
        (6, Underwater, true)
    );
}

#[test]
fn a_hosted_mover_can_extend_a_plain_destination_and_commit_on_step_twenty_eight() {
    use sorcery_engine::session::{Choice, Session, SubmitError};
    let all = (1u32 << 20) - 1;
    let (s, id) = pelleas_board(surface(0), all, all, 0);
    let mut host = Session::from_study_state(s);
    let player = 0.try_into().unwrap();
    let request = host.decision(player).unwrap();
    assert!(
        request
            .observation()
            .visible_choices
            .iter()
            .any(|a| matches!(*a, Action::MoveUnit { unit_id, .. } if unit_id == id))
    );
    let steps = pond_detour();
    let mut path = MovePath::default();
    for expected in &steps[..MovePath::CAPACITY] {
        path = host
            .route_extensions(player, &request, id, path)
            .unwrap()
            .into_iter()
            .find(|option| option.destination() == Some(*expected))
            .unwrap();
    }
    let prefix = request.route_choice(id, path).unwrap();
    host.submit(player, &request, prefix).unwrap();
    assert_eq!(
        host.submit(player, &request, prefix),
        Err(SubmitError::Stale)
    );
    let to = steps[MovePath::CAPACITY];
    for action in [extend(to), Action::FinishSelection] {
        let request = host.decision(player).unwrap();
        assert_eq!(
            host.route_extensions(player, &request, id, path),
            Err(SubmitError::InvalidChoice)
        );
        let i = request
            .observation()
            .visible_choices
            .iter()
            .position(|&candidate| candidate == action)
            .unwrap();
        host.submit(player, &request, Choice::Visible(i)).unwrap();
    }
    let mover = unit(host.state(), id);
    assert_eq!(
        (mover.sq, mover.region, mover.tapped),
        (to.sq, to.region, true)
    );
}

#[test]
fn a_route_prefix_cannot_bypass_a_required_attack() {
    use sorcery_engine::session::Session;
    let all = (1u32 << 20) - 1;
    let (mut s, id) = pelleas_board(surface(0), all, all, 0);
    put(&mut s, "The Green Knight", 1, surface(5));
    assert_eq!(moves(&s, id), HashSet::from([surface(5)]));
    let steps = pond_detour();
    let prefix = MovePath::from_steps(&steps[..MovePath::CAPACITY]).unwrap();
    let mut host = Session::from_study_state(s.clone());
    let player = 0.try_into().unwrap();
    let request = host.decision(player).unwrap();
    let mut broken = steps[..MovePath::CAPACITY].to_vec();
    broken[2] = submerged(19);
    let forged = request
        .route_choice(id, MovePath::from_steps(&broken).unwrap())
        .unwrap();
    assert!(host.submit(player, &request, forged).is_err());
    assert!(!unit(host.state(), id).tapped);
    let route = request.route_choice(id, prefix).unwrap();
    host.submit(player, &request, route).unwrap();
    assert!(
        !host
            .decision(player)
            .unwrap()
            .observation()
            .visible_choices
            .contains(&Action::FinishSelection)
    );
    walk(&mut s, id, &steps[..MovePath::CAPACITY]);
    for &next in &steps[MovePath::CAPACITY..41] {
        assert!(s.apply(Player::P0, Action::FinishSelection).is_err());
        act(&mut s, 0, extend(next));
    }
    act(&mut s, 0, Action::FinishSelection);
    assert_eq!(unit(&s, id).sq, 5);
    assert!(unit(&s, id).tapped);
    assert!(s.actions(Player::P0).iter().any(|a| matches!(a, Action::ChooseMoveAttack { attacker_id, target: Some(_) } if *attacker_id == id)));
    assert!(
        !s.actions(Player::P0)
            .iter()
            .any(|a| matches!(a, Action::ChooseMoveAttack { target: None, .. }))
    );
}

#[test]
fn a_hosted_defender_must_extend_a_long_prefix_to_the_actual_attack() {
    use sorcery_engine::session::{Choice, Session};
    let all = (1u32 << 20) - 1;
    let (mut s, id) = pelleas_board(surface(0), all, all, 1);
    let attacker_id = put(&mut s, "Foot Soldier", 0, surface(5));
    let target_id = put(&mut s, "Foot Soldier", 1, surface(5));
    act(
        &mut s,
        0,
        Action::AttackUnit {
            attacker_id,
            target_id,
        },
    );
    let units = 1 << s.unit_index(id).unwrap();
    act(&mut s, 1, Action::Defend { units });
    let steps = pond_detour();
    let path = MovePath::from_steps(&steps[..MovePath::CAPACITY]).unwrap();
    let mut restart = s.clone();
    restart
        .apply(
            Player::P1,
            Action::MoveByPath {
                unit_id: id,
                path,
                attack: None,
            },
        )
        .unwrap();
    assert!(restart.apply(Player::P1, Action::FinishSelection).is_err());
    act(&mut restart, 1, Action::ChooseStep { dest: None });
    assert_eq!(restart.actions(Player::P1), s.actions(Player::P1));
    assert!(!unit(&restart, id).tapped);
    let mut host = Session::from_study_state(s);
    let player = 1.try_into().unwrap();
    let decision = host.decision(player).unwrap();
    let choice = decision.route_choice(id, path).unwrap();
    host.submit(player, &decision, choice).unwrap();
    for action in steps[MovePath::CAPACITY..41]
        .iter()
        .copied()
        .map(extend)
        .chain([Action::FinishSelection])
    {
        let request = host.decision(player).unwrap();
        let visible = &request.observation().visible_choices;
        assert_eq!(
            visible.contains(&Action::FinishSelection),
            action == Action::FinishSelection
        );
        let pick = visible
            .iter()
            .position(|&candidate| candidate == action)
            .unwrap();
        host.submit(player, &request, Choice::Visible(pick))
            .unwrap();
    }
    let defender = unit(host.state(), id);
    assert_eq!(
        (defender.sq, defender.region, defender.tapped),
        (5, Surface, true)
    );
    let request = host.decision(player).unwrap();
    let leave = request
        .observation()
        .visible_choices
        .iter()
        .position(|&a| a == Action::StayInFight { stay: false })
        .unwrap();
    host.submit(player, &request, Choice::Visible(leave))
        .unwrap();
    assert!(host.state().unit_index(attacker_id).is_none());
    assert!(host.state().unit_index(target_id).is_some());
}

// Codex, Teleport. Reuse each pair of endpoints for a real step so
// the wall and the directional step trace are both positive controls.
#[test]
fn aligned_teleports_emit_no_directional_step_and_cross_no_border() {
    use sorcery_engine::effects::HookKind;
    use sorcery_engine::engine::apply_action_with;
    use sorcery_engine::grid::{
        Border,
        CardinalDirection::{East, North},
    };
    let registry = sorcery_engine::StaticScriptRegistry::build();
    for (from, to, direction) in [(6, 7, East), (7, 6, East), (6, 11, North), (11, 6, North)] {
        let mut s = realm();
        let id = put(&mut s, "Foot Soldier", 0, surface(from));
        let dest = surface(to);
        s.players[0].hand.push(card("Wall of Fire"));
        act(
            &mut s,
            0,
            Action::CastBorderAura {
                hand_idx: 0,
                border: Border {
                    square: 6,
                    direction,
                },
            },
        );
        let mut walking = s.clone();
        let mut trace = vec![];
        apply_action_with::<true, _>(
            &mut walking,
            0,
            Action::MoveUnit { unit_id: id, dest },
            &registry,
            &mut trace,
        )
        .unwrap();
        assert!(trace.iter().any(
            |hit| matches!(hit.hook_kind, HookKind::MovementStep { mover, to }
            if mover == id && to == dest)
        ));
        assert!(
            trace
                .iter()
                .any(|hit| matches!(hit.hook_kind, HookKind::WallOfFire { .. }))
        );
        assert!(walking.unit_index(id).is_none());

        cast_spell(&mut s, "Blink");
        trace.clear();
        apply_action_with::<true, _>(
            &mut s,
            0,
            Action::Teleport { unit_id: id, dest },
            &registry,
            &mut trace,
        )
        .unwrap();
        let mover = unit(&s, id);
        assert_eq!((mover.sq, mover.region, mover.damage), (to, Surface, 0));
        assert_eq!(
            trace
                .iter()
                .filter(
                    |hit| matches!(hit.hook_kind, HookKind::Teleport { mover, to }
            if mover == id && to == dest)
                )
                .count(),
            1
        );
        assert!(!trace.iter().any(|hit| matches!(
            hit.hook_kind,
            HookKind::MovementStep { .. }
                | HookKind::ForcedStep { .. }
                | HookKind::ForcedMove { .. }
                | HookKind::WallOfFire { .. }
        )));
    }
}

// Codex Range of Motion,
// explanation after Example 6. Mandatory attacks use the same lookahead
// as defenders even when a trigger will kill the moving unit.
#[test]
fn mandatory_attacks_ignore_a_shark_or_curse_on_the_only_route_but_respect_bog() {
    for mask in [false, true] {
        for hazard in ["Giant Shark", "Mariner's Curse", "Bog"] {
            let mut s = realm();
            for sq in [5, 7] {
                site(&mut s, sq, 0, "Valley");
            }
            site(&mut s, 6, 0, "Pond");
            let other = s.players[1].avatar_unit_id;
            unit_mut(&mut s, other).sq = 19;
            match hazard {
                "Giant Shark" => {
                    let shark = put(&mut s, hazard, 0, surface(6));
                    unit_mut(&mut s, shark).tapped = true;
                }
                "Mariner's Curse" => cast_aura(&mut s, hazard, 6),
                _ => {
                    s.sites[6] = None;
                    s.players[0].hand.push(card(hazard));
                    act(&mut s, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 6 });
                    act(
                        &mut s,
                        0,
                        Action::ChooseSiteGenesisTarget {
                            source_sq: 6,
                            target_sq: 6,
                        },
                    );
                }
            }
            let id = put(&mut s, "Rimland Nomads", 0, surface(7));
            let victim = put(
                &mut s,
                if mask {
                    "Bosk Troll"
                } else {
                    "The Green Knight"
                },
                1,
                surface(5),
            );
            if mask {
                artifact(&mut s, "Mask of Mayhem", 1, surface(6), None);
            }
            settle(&mut s);
            let forced = hazard != "Bog";
            assert_eq!(moves(&s, id).contains(&surface(5)), forced);
            assert_eq!(s.actions(Player::P0).contains(&Action::EndTurn), !forced);
            assert_eq!(s.clone().apply(Player::P0, Action::EndTurn).is_err(), forced);
            if forced {
                // The only route passes the hazard, so the move may name it.
                let offered = s.actions(Player::P0).into_iter().find(|action| match *action {
                    Action::MoveUnit { unit_id, dest } => (unit_id, dest) == (id, surface(5)),
                    Action::MoveByPath { unit_id, path, .. } => unit_id == id && path.steps().last() == Some(surface(5)),
                    _ => false,
                });
                act(&mut s, 0, offered.expect("a way to 5"));
                assert!(s.unit_index(id).is_none(), "{hazard}, mask {mask}");
                assert_eq!(unit(&s, victim).damage, 0);
                assert!(s.actions(Player::P0).contains(&Action::EndTurn));
            }
        }
    }
}

// Codex Range of Motion, lookahead explanation.
// A possible choice of fight order must not stop the Steed from defending.
#[test]
fn a_shark_can_fight_the_steed_or_its_passenger_first_after_defense_is_declared() {
    let mut s = realm();
    site(&mut s, 5, 1, "Valley");
    site(&mut s, 6, 0, "Pond");
    site(&mut s, 7, 1, "Valley");
    let shark = put(&mut s, "Giant Shark", 0, surface(6));
    let attacker_id = put(&mut s, "Foot Soldier", 0, surface(5));
    let steed = put(&mut s, "Phantom Steed", 1, surface(7));
    let warriors = put(&mut s, "Amazon Warriors", 1, surface(7));
    artifact(&mut s, "Poisonous Dagger", 1, surface(7), None);
    s.active_player = 1;
    let units = 1 << s.unit_index(warriors).unwrap();
    act(
        &mut s,
        1,
        Action::PickUpCargo {
            unit_id: steed,
            units,
            artifacts: 1,
        },
    );
    s.active_player = 0;
    act(&mut s, 0, Action::AttackSite { attacker_id, sq: 5 });
    assert!(can_defend(&s, steed));
    let units = 1 << s.unit_index(steed).unwrap();

    let mut declined = s.clone();
    act(&mut declined, 1, Action::Defend { units: 0 });
    assert_eq!(unit(&declined, steed).sq, 7);
    assert_eq!(unit(&declined, shark).damage, 0);
    let mut disabled = s.clone();
    unit_mut(&mut disabled, shark).disabled = true;
    settle(&mut disabled);
    act(&mut disabled, 1, Action::Defend { units });
    assert!(
        disabled.unit_index(shark).is_some(),
        "a disabled Shark cannot trigger"
    );
    assert_eq!(unit(&disabled, steed).sq, 5);
    assert_eq!(unit(&disabled, warriors).carried_by, Some(steed));
    assert_eq!(unit(&disabled, shark).damage, 0);
    act(&mut s, 1, Action::Defend { units });
    let choose = |unit_id| Action::ChooseUnit { unit_id };
    let choices = s.actions(Player::P0);
    assert_eq!(choices.len(), 2);
    assert!(choices.contains(&choose(steed)));
    assert!(choices.contains(&choose(warriors)));
    assert_eq!(unit(&s, steed).sq, 6);
    assert_eq!(unit(&s, warriors).sq, 6);
    assert!(s.apply(Player::P0, choose(attacker_id)).is_err());
    assert!(s.apply(Player::P1, choose(steed)).is_err());
    assert_eq!(s.actions(Player::P0), choices);
    use sorcery_engine::engine::ChoicePurpose;
    use sorcery_engine::session::{Choice, Session};
    for first in [steed, warriors] {
        let mut host = Session::from_study_state(s.clone());
        let player = 0.try_into().unwrap();
        let request = host.decision(player).unwrap();
        assert_eq!(host.check_projection(&request), Ok(()));
        let view = request.observation();
        assert_eq!(
            view.choice_purpose,
            Some(ChoicePurpose::OrderPursuit { source_id: shark })
        );
        let index = view
            .visible_choices
            .iter()
            .position(|&action| action == choose(first))
            .unwrap();
        host.submit(player, &request, Choice::Visible(index))
            .unwrap();
        let branch = host.state();
        assert!(branch.unit_index(shark).is_none());
        assert!(branch.unit_index(first).is_none());
        if first == warriors {
            assert_eq!(unit(branch, steed).sq, 5);
            assert_eq!(unit(branch, steed).damage, 1);
            assert!(branch.unit_index(attacker_id).is_none());
        } else {
            assert_eq!(unit(branch, warriors).sq, 6);
            assert_eq!(unit(branch, warriors).carried_by, None);
            assert_eq!(branch.avatar_of(1).unwrap().life, 19);
        }
    }
}

#[test]
fn a_shark_orders_all_simultaneous_riders_before_the_first_fight() {
    let mut s = realm();
    site(&mut s, 6, 1, "Pond");
    site(&mut s, 7, 0, "Valley");
    let shark = put(&mut s, "Giant Shark", 1, surface(6));
    let mount = put(&mut s, "Beast of Burden", 0, surface(7));
    let weak = put(&mut s, "Foot Soldier", 0, surface(7));
    let strong = put(&mut s, "Amazon Warriors", 0, surface(7));
    let units = (1 << s.unit_index(weak).unwrap()) | (1 << s.unit_index(strong).unwrap());
    act(
        &mut s,
        0,
        Action::PickUpCargo {
            unit_id: mount,
            units,
            artifacts: 0,
        },
    );
    act(
        &mut s,
        0,
        Action::MoveUnit {
            unit_id: mount,
            dest: surface(6),
        },
    );
    let choose = |unit_id| Action::ChooseUnit { unit_id };
    let choices = s.actions(Player::P1);
    assert_eq!(choices.len(), 3);
    for id in [strong, weak, mount] {
        assert!(choices.contains(&choose(id)));
    }
    act(&mut s, 1, choose(weak));
    assert_eq!(unit(&s, shark).damage, 0);
    assert_eq!(unit(&s, weak).carried_by, Some(mount));
    assert_eq!(s.actions(Player::P1).len(), 2);
    assert!(s.apply(Player::P1, choose(weak)).is_err());
    act(&mut s, 1, choose(strong));
    assert!(s.unit_index(shark).is_none());
    assert!(s.unit_index(weak).is_none());
    assert!(s.unit_index(strong).is_none());
    assert_eq!(unit(&s, mount).damage, 0);
}
