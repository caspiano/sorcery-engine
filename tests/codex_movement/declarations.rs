//! Codex, Path. A player can declare later steps which require an arrival
//! trigger. A range-of-motion menu cannot assume that trigger will resolve.
use sorcery_engine::session::Player;
use super::paths::{pelleas_board, pond_detour, submerged};
use super::*;
use proptest::prelude::*;
use sorcery_engine::engine::ChoicePurpose;
use sorcery_engine::session::{Choice, MovePath, Session};

const ALL: u32 = (1 << 20) - 1;

fn declared(id: u16, steps: &[Loc]) -> Action {
    Action::MoveByPath {
        unit_id: id,
        path: MovePath::from_steps(steps).unwrap(),
        attack: None,
    }
}

// The first paid step visits water. If the Curse is present it submerges
// Pelleas there. The next declared step therefore starts underwater at 1.
fn early_curse() -> Vec<Loc> {
    let snake = [
        2, 3, 4, 9, 8, 7, 6, 5, 10, 11, 12, 13, 14, 19, 18, 17, 16, 15,
    ];
    std::iter::once(surface(1))
        .chain(snake.into_iter().map(submerged))
        .chain(snake.into_iter().rev().map(surface))
        .chain([surface(7)])
        .collect()
}

fn playable(state: &GameState, player: u8) {
    let offers = state.actions(Player::try_from(player).unwrap());
    assert!(!offers.is_empty());
    for action in offers {
        let mut branch = state.clone();
        branch
            .apply(Player::try_from(player).unwrap(), action)
            .unwrap_or_else(|err| panic!("{action:?} failed: {err:?}"));
    }
}

#[test]
fn an_explicit_curse_route_is_declared_in_full_before_any_arrival() {
    let steps = early_curse();
    assert_eq!(steps.len(), 38);
    for curse in [false, true] {
        let (mut s, id) = pelleas_board(surface(0), ALL, ALL & !1, 0);
        if curse {
            cast_aura(&mut s, "Mariner's Curse", 1);
        }
        let first = MovePath::from_steps(&steps[..1]).unwrap();
        assert!(
            !s.route_extensions(id, first)
                .iter()
                .any(|p| p.destination() == Some(steps[1]))
        );
        let head = declared(id, &steps[..MovePath::CAPACITY]);
        s.apply(Player::P0, head).unwrap();
        assert!(!unit(&s, id).tapped);
        assert_eq!(unit(&s, id).sq, 0);
        assert!(s.players[0].hand.is_empty());
        playable(&s, 0);

        let mut host = Session::from_study_state(s.clone());
        let player = 0.try_into().unwrap();
        let request = host.decision(player).unwrap();
        assert_eq!(host.check_projection(&request), Ok(()));
        assert_eq!(
            request.observation().choice_purpose,
            Some(ChoicePurpose::ContinueRoute { unit_id: id })
        );
        let tail = &steps[MovePath::CAPACITY..];
        let route = request
            .route_choice(id, MovePath::from_steps(tail).unwrap())
            .unwrap();
        host.submit(player, &request, route).unwrap();
        assert_eq!(unit(host.state(), id).sq, 0);
        assert!(!unit(host.state(), id).tapped);
        let next = host.decision(player).unwrap();
        assert_eq!(host.check_projection(&next), Ok(()));
        let finish = next
            .observation()
            .visible_choices
            .iter()
            .position(|a| *a == Action::FinishSelection)
            .unwrap();
        host.submit(player, &next, Choice::Visible(finish)).unwrap();
        let mover = unit(host.state(), id);
        assert_eq!(
            (mover.sq, mover.region, mover.tapped),
            (if curse { 7 } else { 1 }, Surface, true)
        );
        assert_eq!(
            host.state().players[0]
                .hand
                .contains(&card("Mariner's Curse")),
            curse
        );
    }
}

#[test]
fn an_explicit_later_chunk_checks_its_owner_and_edges_before_appending() {
    let (mut s, id) = pelleas_board(surface(0), ALL, ALL, 0);
    cast_aura(&mut s, "Mariner's Curse", 13);
    let outward = [1, 2, 3, 4, 9, 8, 7, 6, 5, 10, 11, 12];
    let steps: Vec<_> = outward
        .into_iter()
        .map(surface)
        .chain(outward.into_iter().rev().map(submerged))
        .chain([submerged(0), surface(0), surface(5)])
        .chain([6, 11, 16, 17, 12, 13].map(surface))
        .chain([14, 19, 18].map(submerged))
        .collect();
    s.apply(Player::P0, declared(id, &steps[..MovePath::CAPACITY]))
        .unwrap();
    let offered = s.actions(Player::P0);
    assert!(offered.contains(&Action::FinishSelection));
    playable(&s, 0);
    let tail = declared(id, &steps[MovePath::CAPACITY..]);
    let wrong = declared(s.players[0].avatar_unit_id, &steps[MovePath::CAPACITY..]);
    for (player, action) in [
        (1, tail),
        (0, wrong),
        (
            0,
            Action::ChooseStep {
                dest: Some(surface(20)),
            },
        ),
        (
            0,
            Action::MoveByPath {
                unit_id: id,
                path: MovePath::default(),
                attack: None,
            },
        ),
        (
            0,
            declared(id, &[surface(6), surface(7), surface(6), surface(7)]),
        ),
        (0, declared(id, &[surface(10), surface(11)])),
    ] {
        assert!(s.apply(Player::try_from(player).unwrap(), action).is_err());
        assert_eq!(s.actions(Player::P0), offered);
        assert!(!unit(&s, id).tapped);
    }
    s.apply(Player::P0, tail).unwrap();
    assert_eq!(unit(&s, id).sq, 0);
    assert!(s.players[0].hand.is_empty());
    playable(&s, 0);
    act(&mut s, 0, Action::FinishSelection);
    let mover = unit(&s, id);
    assert_eq!(
        (mover.sq, mover.region, mover.tapped),
        (18, submerged(18).region, true)
    );
    assert!(s.players[0].hand.contains(&card("Mariner's Curse")));
}

// Generated routes exercise both projection and application of every
// listed continuation. The player can also supply unlisted legal chunks.
proptest! {
    #![proptest_config(ProptestConfig {
        cases: 24,
        failure_persistence: None,
        rng_seed: proptest::test_runner::RngSeed::Fixed(182),
        ..ProptestConfig::default()
    })]
    #[test]
    fn all_route_offers_round_trip_across_chunk_sizes_and_board_reflections(
        length in 28usize..=57,
        chunks in prop::collection::vec(2usize..=MovePath::CAPACITY, 1..=4),
        flip_rows: bool, flip_cols: bool,
    ) {
        let sq = |n:u8| {
            let (x,y) = (n % 5, n / 5);
            (if flip_cols { 4 - x } else { x }) + 5 * (if flip_rows { 3 - y } else { y })
        };
        let route: Vec<_> = pond_detour().into_iter().take(length)
            .map(|loc| Loc { sq: sq(loc.sq), ..loc }).collect();
        let (s,id) = pelleas_board(surface(sq(0)), ALL, ALL, 0);
        let mut host = Session::from_study_state(s);
        let player = 0.try_into().unwrap();
        let mut at = 0;
        for size in std::iter::once(MovePath::CAPACITY).chain(chunks.into_iter().cycle()) {
            let request = host.decision(player).unwrap();
            if at > 0 {
                prop_assert_eq!(host.check_projection(&request), Ok(()));
                playable(host.state(), 0);
                let mover = unit(host.state(), id);
                prop_assert_eq!((mover.sq, mover.region, mover.tapped), (sq(0), Surface, false));
            }
            if at == length {
                let i = request.observation().visible_choices.iter()
                    .position(|a| *a == Action::FinishSelection).unwrap();
                host.submit(player, &request, Choice::Visible(i)).unwrap();
                break;
            }
            let end = (at + size).min(length);
            let part = MovePath::from_steps(&route[at..end]).unwrap();
            let choice = request.route_choice(id, part).unwrap();
            #[cfg(feature = "serde")]
            prop_assert_eq!(
                serde_json::from_value::<Choice>(serde_json::to_value(choice).unwrap()).unwrap(),
                choice
            );
            host.submit(player, &request, choice).unwrap();
            at = end;
        }
        let mover = unit(host.state(), id);
        let last = *route.last().unwrap();
        prop_assert_eq!((mover.sq, mover.region, mover.tapped), (last.sq, last.region, true));
    }
}
