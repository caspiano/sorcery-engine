//! Official FAQs for Courtesan Thaïs.
use crate::support::*;

/// FAQ, Courtesan Thaïs: "You still need 2 fire affinity to cast this minion."
#[test]
fn she_needs_two_fire_threshold() {
    for (fire, castable) in [(0, false), (1, false), (2, true)] {
        let mut state = realm();
        for sq in 0..15 { site(&mut state, sq, 0, if sq < fire { "Wasteland" } else { "Valley" }); }
        assert_eq!(state.thresholds_of(0).fire, fire);
        hold(&mut state, 0, "Courtesan Thaïs");
        let cast = Action::CastMinion { hand_idx: 0, sq: 7, region: Surface };
        assert_eq!(offers(&state, 0).contains(&cast), castable, "{fire} fire");
    }
}
