//! Official FAQs for Tide Naiads.
use crate::support::*;

/// FAQ, Tide Naiads: "They would need to enter the underground location to flood it, and they cannot enter underground
/// locations without burrowing."
#[test]
fn they_cannot_swim_from_water_to_underground() {
    for (name, burrows) in [("Tide Naiads", false), ("Hounds of Ondaros", true)] {
        let mut state = realm();
        site(&mut state, 7, 0, "Pond");
        site(&mut state, 12, 0, "Pond");
        let id = put(&mut state, name, 0, at(7, Underwater));
        let go = |sq, region| Action::MoveUnit { unit_id: id, dest: at(sq, region) };
        let offered = offers(&state, 0);
        assert!(offered.contains(&go(12, Underwater)), "{name} to the next water site");
        assert!(!offered.contains(&go(8, Underwater)), "{name}: 8 is land");
        assert_eq!(offered.contains(&go(8, Underground)), burrows, "{name}");
    }
}
