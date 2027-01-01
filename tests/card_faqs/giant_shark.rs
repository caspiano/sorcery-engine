//! Official FAQs for Giant Shark.
use crate::support::*;

/// Squares 5 to 8 are 1 body of water, with player 1's Shark at the west end.
fn sea(shark_region: Region) -> (GameState, u16) {
    let mut state = realm();
    for sq in 5..=8 {
        site(&mut state, sq, 0, "Pond");
    }
    void(&mut state, &[9]);
    let shark = put(&mut state, "Giant Shark", 1, at(5, shark_region));
    (state, shark)
}

fn swim(state: &mut GameState, player: u8, unit_id: u16, dest: Loc) {
    state.active_player = player;
    walk(state, player, unit_id, dest);
}

/// FAQ, Giant Shark: will it fight units that are Airborne or Stealthed? "Yes. This isn't an attack (which has
/// targeting restrictions), but actually a fight." Will it fight your own units? "Yes."
#[test]
fn it_fights_units_it_could_not_attack() {
    // The mover, its side, whether it has Stealth, and the damage it deals to the Shark.
    for (name, player, stealth, strikes) in [
        ("Bosk Troll", 0, false, 3), ("Cloud Spirit", 0, false, 2), ("Bosk Troll", 0, true, 3), ("Bosk Troll", 1, false, 3),
    ] {
        let label = format!("{name} of player {player}, Stealth: {stealth}");
        let (mut state, shark) = sea(Surface);
        let mover = put(&mut state, name, player, at(2, Surface));
        unit_mut(&mut state, mover).stealth = stealth;

        // Beside it on the Shark's own turn, only the plain enemy can be attacked.
        let mut beside = state.clone();
        beside.active_player = 1;
        unit_mut(&mut beside, mover).sq = 5;
        let attack = Action::AttackUnit { attacker_id: shark, target_id: mover };
        assert_eq!(offers(&beside, 1).contains(&attack), name == "Bosk Troll" && player == 0 && !stealth, "{label}");

        swim(&mut state, player, mover, at(7, Surface));
        assert!(!alive(&state, mover), "{label}");
        assert_eq!((unit(&state, shark).sq, unit(&state, shark).damage), (7, strikes), "{label}");
    }
}

/// FAQ, Giant Shark: "If a unit moves within the same site (e.g. surface to underwater, or underwater to surface)" it
/// doesn't trigger, "since the unit is not entering or moving between different sites."
#[test]
fn it_ignores_a_unit_that_changes_region_within_a_site() {
    for (from, to, hunted) in [
        (at(6, Surface), at(6, Underwater), false), (at(6, Underwater), at(6, Surface), false),
        (at(6, Surface), at(7, Surface), true), (at(6, Underwater), at(7, Underwater), true),
    ] {
        let (mut state, shark) = sea(from.region);
        let kelpie = put(&mut state, "Coral-Reef Kelpie", 0, from);
        swim(&mut state, 0, kelpie, to);
        assert_eq!(alive(&state, kelpie), !hunted, "{from:?} to {to:?}");
        let (sq, damage) = if hunted { (7, 3) } else { (5, 0) };
        assert_eq!((unit(&state, shark).sq, unit(&state, shark).damage), (sq, damage), "{from:?} to {to:?}");
    }
}

/// FAQ, Giant Shark: can its path go from surface to underwater, or back? "Yes, as long as the path specified is the
/// fewest steps possible to the target."
#[test]
fn its_path_changes_region_only_as_often_as_the_shortest_route_needs() {
    for (shark_region, prey_region) in [(Surface, Underwater), (Underwater, Surface)] {
        let (mut state, shark) = sea(shark_region);
        let kelpie = put(&mut state, "Coral-Reef Kelpie", 0, at(8, prey_region));
        swim(&mut state, 0, kelpie, at(7, prey_region));
        // 2 steps east and 1 change of region, in any order.
        let mut routes: Vec<Vec<Loc>> = offers(&state, 1).into_iter().map(|action| match action {
            Action::Pursue { source_id, path } if source_id == shark => path.steps().collect(),
            other => panic!("{other:?}"),
        }).collect();
        routes.sort_by_key(|route| route.iter().position(|step| step.region == prey_region));
        let expected = [0, 1, 2].map(|change: usize| {
            let steps = [1, 2, 3].map(|n: usize| {
                let east = if n > change { n - 1 } else { n };
                at(5 + east as u8, if n > change { prey_region } else { shark_region })
            });
            steps.to_vec()
        });
        assert_eq!(routes, expected);
        for route in expected {
            let mut branch = state.clone();
            act_on(&mut branch, 1, |action| matches!(action, Action::Pursue { path, .. } if path.steps().eq(route.iter().copied())));
            let hunter = unit(&branch, shark);
            assert_eq!((hunter.sq, hunter.region, hunter.damage), (7, prey_region, 3));
            assert!(!alive(&branch, kelpie));
        }
    }
}

/// FAQ, Giant Shark: through a Silence aura, "the movement and fight still occur", because "the effects of the ability
/// are still on the Storyline".
#[test]
fn a_silence_on_its_way_stops_neither_the_movement_nor_the_fight() {
    // The aura covers squares 6, 7, 11 and 12. The Shark starts outside it, then inside it.
    for (start, prey_enters, hunts) in [(5, 8, true), (5, 7, true), (6, 8, false)] {
        let (mut state, shark) = sea(Surface);
        unit_mut(&mut state, shark).sq = start;
        let troll = put(&mut state, "Bosk Troll", 0, at(prey_enters - 5, Surface));
        cast_aura(&mut state, "Silence", 6);
        assert_eq!(unit(&state, shark).silenced, !hunts);
        swim(&mut state, 0, troll, at(prey_enters, Surface));
        assert_eq!(alive(&state, troll), !hunts, "from {start}");
        let (sq, damage) = if hunts { (prey_enters, 3) } else { (start, 0) };
        assert_eq!((unit(&state, shark).sq, unit(&state, shark).damage), (sq, damage), "from {start}");
    }
}
