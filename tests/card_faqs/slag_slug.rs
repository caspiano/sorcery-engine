//! Official FAQs for Slag Slug.
use crate::support::*;

/// FAQ, Slag Slug: "The ability will not trigger until the Slug has entered a new location, so it will not take damage."
#[test]
fn it_does_not_damage_itself() {
    let mut state = realm();
    let slug = put(&mut state, "Slag Slug", 0, at(7, Surface));
    let [left, entered] = [7, 8].map(|sq| put(&mut state, "Brown Bears", 0, at(sq, Surface)));
    act(&mut state, 0, Action::MoveUnit { unit_id: slug, dest: at(8, Surface) });
    assert_eq!(unit(&state, slug).sq, 8);
    assert_eq!([slug, left, entered].map(|id| unit(&state, id).damage), [0, 2, 0]);
}
