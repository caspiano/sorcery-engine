//! Official FAQs for Day of Judgment.
use crate::support::*;
use sorcery_engine::grid::CardinalDirection::{self, East, North, South, West};

/// Player 0 places the cross at `centre`, and its short arm in this direction.
fn judge(state: &mut GameState, centre: u8, direction: CardinalDirection) {
    act(state, 0, Action::ChooseSquare { sq: Some(centre) });
    act(state, 0, Action::ChooseDirection { direction });
}

/// FAQ, Day of Judgment: "Can I rotate the cross?" "Yes."
#[test]
fn the_cross_can_point_in_any_direction() {
    // The long arm covers two squares.
    for (centre, direction, arms) in [
        (12, North, [2, 7, 11, 13, 17]), (7, South, [2, 6, 8, 12, 17]), (12, East, [7, 10, 11, 13, 17]), (12, West, [7, 11, 13, 14, 17]),
    ] {
        let mut state = realm();
        let bears: Vec<_> = (0..20).map(|sq| put(&mut state, "Brown Bears", 1, at(sq, Surface))).collect();
        cast_magic(&mut state, "Day of Judgment", None, None);
        judge(&mut state, centre, direction);
        for (sq, &id) in (0..20).zip(&bears) {
            assert_eq!(alive(&state, id), sq != centre, "{direction:?} {sq}: the centre takes 7");
            if sq != centre { assert_eq!(unit(&state, id).damage, if arms.contains(&sq) { 3 } else { 0 }, "{direction:?} {sq}"); }
        }
    }
}

/// FAQ, Day of Judgment: "The card text uses "affected squares," which include surface, subsurface, and void."
#[test]
fn it_reaches_every_region_of_its_squares() {
    let mut state = realm();
    void(&mut state, &[7]);
    site(&mut state, 11, 0, "Pond");
    site(&mut state, 13, 0, "Valley");
    // One good and one Evil minion in each region: the surface, the void, underwater and underground.
    let places = [at(17, Surface), at(7, Void), at(11, Underwater), at(13, Underground)];
    let good = ["Brown Bears", "Hounds of Ondaros", "Sea Serpent", "Dirium Fomorians"];
    let evil = ["Ghoul", "Forsaken", "Drowned", "Grief Larvae"];
    let [good, damned] = [good, evil].map(|names| std::array::from_fn::<_, 4, _>(|i| put(&mut state, names[i], 1, places[i])));
    settle(&mut state);
    for id in good.into_iter().chain(damned) { assert!(alive(&state, id)); }
    cast_magic(&mut state, "Day of Judgment", None, None);
    judge(&mut state, 12, North);
    assert_eq!(good.map(|id| unit(&state, id).damage), [3; 4]);
    assert!(damned.iter().all(|&id| !alive(&state, id)));
}
