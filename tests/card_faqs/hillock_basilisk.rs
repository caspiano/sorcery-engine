//! Official FAQs for Hillock Basilisk.
use crate::support::*;

/// FAQ, Hillock Basilisk: "the minion will not be at rest until all of its events on the storyline are resolved,
/// including its Genesis ability."
#[test]
fn a_minion_summoned_in_its_gaze_resolves_its_genesis_first() {
    // Player 1's Basilisk on square 11 faces square 6.
    for (sq, disabled) in [(11, true), (6, true), (12, false)] {
        let mut state = realm();
        put(&mut state, "Hillock Basilisk", 1, at(11, Surface));
        let wizard = cast_minion(&mut state, "Apprentice Wizard", at(sq, Surface));
        assert_eq!(state.players[0].hand.len(), 1, "its Genesis draws a spell on {sq}");
        assert!(!state.has_pending_response());
        assert_eq!(unit(&state, wizard).is_disabled(), disabled, "at rest on {sq}");
    }
}

/// The same answer while the Genesis waits for a choice.
#[test]
fn a_genesis_with_a_target_still_resolves_in_its_gaze() {
    let mut state = realm();
    let basilisk = put(&mut state, "Hillock Basilisk", 1, at(11, Surface));
    let imp = cast_minion(&mut state, "Vile Imp", at(6, Surface));
    assert!(!unit(&state, imp).is_disabled(), "not at rest yet");
    act(&mut state, 0, Action::ChooseEntity { entity_id: Some(basilisk) });
    assert_eq!(unit(&state, basilisk).damage, 2);
    assert!(unit(&state, imp).is_disabled());
}
