//! Official FAQs for Slumbering Giantess.
use crate::support::*;

/// FAQ, Slumbering Giantess: "If attacked by a minion that strikes first, does the Giantess end up striking back?"
/// "Yes, assuming she isn't killed."
#[test]
fn she_strikes_back_at_a_minion_that_struck_first() {
    // Attacker, its extra power, the Giantess's damage if she lives, and whether the attacker lives.
    for (attacker, extra, giantess, lives) in [
        ("Albespine Pikemen", 0, Some(3), false),
        ("Albespine Pikemen", 2, None, true),
        // Strikes at the same time, so she is still asleep as the strikes are made.
        ("Ogre Goons", 0, Some(3), true),
    ] {
        let mut state = realm();
        let giant = cast_minion(&mut state, "Slumbering Giantess", at(7, Surface));
        assert!(unit(&state, giant).is_disabled());
        let attacker_id = put(&mut state, attacker, 1, at(7, Surface));
        unit_mut(&mut state, attacker_id).power_mod = extra;
        pass_turn(&mut state);
        act(&mut state, 1, Action::AttackUnit { attacker_id, target_id: giant });
        if state.has_pending_response() { act(&mut state, 0, Action::Defend { units: Picks::NONE }); }
        assert!(!state.has_pending_response());
        assert_eq!(alive(&state, giant).then(|| unit(&state, giant).damage), giantess, "{attacker} +{extra}");
        assert_eq!(alive(&state, attacker_id), lives, "{attacker} +{extra}");
    }
}
