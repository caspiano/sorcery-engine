//! Official FAQs for Great Wall.
use crate::support::*;
use sorcery_engine::grid::CardinalDirection;

/// FAQ, Great Wall: it "will stop most kinds of movement on the surface", such as Grapple Shot. "Teleportation doesn't
/// cross borders", and "airborne units can fly over the wall".
#[test]
fn it_stops_steps_and_drags_on_the_ground_but_no_teleport_and_no_flyer() {
    // The border between squares 6 and 11 is the top of player 1's site on 11, and of player 0's site on 6.
    for (wall, owner, name, crosses) in [
        (11, 1, "Bosk Troll", false), (11, 1, "Cloud Spirit", true), (6, 0, "Bosk Troll", true),
    ] {
        let mut state = realm();
        site(&mut state, wall, owner, "Great Wall");
        let mover = put(&mut state, name, 0, at(6, Surface));
        let enemy = put(&mut state, "Brown Bears", 1, at(16, Surface));
        let label = format!("{name} against player {owner}'s Great Wall");
        assert_eq!(offers(&state, 0).contains(&Action::MoveUnit { unit_id: mover, dest: at(11, Surface) }), crosses, "{label}");

        let mut dragged = state.clone();
        cast_magic(&mut dragged, "Grapple Shot", None, None);
        act(&mut dragged, 0, Action::ChooseUnit { unit_id: mover });
        act(&mut dragged, 0, Action::ChooseDirection { direction: CardinalDirection::North });
        assert_eq!(unit(&dragged, mover).sq, if crosses { 16 } else { 6 }, "{label}");
        let strike = Action::ChooseTarget { target_id: Some(enemy) };
        assert_eq!(offers(&dragged, 0).contains(&strike), crosses, "{label}");

        cast_magic(&mut state, "Teleport", Some(11), None);
        act(&mut state, 0, Action::Teleport { unit_id: mover, dest: at(11, Surface) });
        assert_eq!(unit(&state, mover).sq, 11, "{label}");
    }
}
