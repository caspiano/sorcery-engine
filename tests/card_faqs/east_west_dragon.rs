//! Official FAQs for East-West Dragon.
use crate::support::*;

/// FAQ, East-West Dragon: "Does diagonal movement include 'sideways' movement?" "No."
/// The Dragon is Airborne, so it has 1 paid step in any direction and free steps along its row.
#[test]
fn a_diagonal_step_is_not_free() {
    let mut state = realm();
    let dragon = put(&mut state, "East-West Dragon", 0, at(6, Surface));
    let mut reached: Vec<u8> = offers(&state, 0).iter().filter_map(|action| match action {
        Action::MoveUnit { unit_id, dest } if *unit_id == dragon => Some(dest.sq),
        _ => None,
    }).collect();
    reached.sort();
    // Free diagonals would reach the top row, 15 to 19.
    assert_eq!(reached, (0..15).filter(|&sq| sq != 6).collect::<Vec<_>>());
    act(&mut state, 0, Action::MoveUnit { unit_id: dragon, dest: at(14, Surface) });
    assert_eq!(unit(&state, dragon).sq, 14, "1 paid step up, and the rest sideways");

    // With nothing beside it, every step is diagonal or vertical, and it has only 1.
    let mut state = realm();
    void(&mut state, &[5, 7, 10, 12]);
    let dragon = put(&mut state, "East-West Dragon", 0, at(6, Surface));
    for (sq, legal) in [(11, true), (0, true), (2, true), (13, false), (17, false)] {
        let step = Action::MoveUnit { unit_id: dragon, dest: at(sq, Surface) };
        assert_eq!(offers(&state, 0).contains(&step), legal, "square {sq}");
    }
}
