//! Official FAQs for Perilous Bridge.
use crate::support::*;
use sorcery_engine::engine::CardinalDirection::North;

/// FAQ, Perilous Bridge: "a non-Airborne minion cannot use Grapple Shot to pass through this border, and a Pudge Butcher
/// cannot pull a non-Airborne unit through it."
#[test]
fn a_shot_drags_only_airborne_units_through_the_top_border() {
    for (name, below, passes) in [
        ("Bosk Troll", "Valley", true),
        ("Bosk Troll", "Perilous Bridge", false),
        ("Plumed Pegasus", "Perilous Bridge", true),
    ] {
        let mut start = realm();
        site(&mut start, 7, 0, below);

        let mut state = start.clone();
        let pudge = put(&mut state, "Pudge Butcher", 0, at(7, Surface));
        let pulled = put(&mut state, name, 1, at(12, Surface));
        act(&mut state, 0, Action::activate(pudge, Activation::LaunchProjectile));
        act(&mut state, 0, Action::ChooseDirection { direction: North });
        assert_eq!(unit(&state, pulled).sq, if passes { 7 } else { 12 }, "Pudge pulls {name} to {below}");

        let mut state = start;
        let ally = put(&mut state, name, 0, at(7, Surface));
        put(&mut state, "Brown Bears", 1, at(12, Surface));
        cast_magic(&mut state, "Grapple Shot", None, None);
        act(&mut state, 0, Action::ChooseUnit { unit_id: ally });
        act(&mut state, 0, Action::ChooseDirection { direction: North });
        assert_eq!(unit(&state, ally).sq, if passes { 12 } else { 7 }, "{name} shoots from {below}");
    }
}

/// FAQ, Perilous Bridge: "Teleport effects do not pass through borders, however, and are not considered movement on the ground"
#[test]
fn a_ground_unit_can_teleport_past_the_top_border() {
    let mut state = realm();
    site(&mut state, 7, 0, "Perilous Bridge");
    let troll = put(&mut state, "Bosk Troll", 0, at(7, Surface));
    assert!(!offers(&state, 0).contains(&Action::MoveUnit { unit_id: troll, dest: at(12, Surface) }));
    cast_magic(&mut state, "Blink", None, None);
    act(&mut state, 0, Action::Teleport { unit_id: troll, dest: at(12, Surface) });
    assert_eq!(unit(&state, troll).sq, 12);
}
