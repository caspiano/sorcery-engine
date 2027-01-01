//! Official FAQs for Ultimate Horror.
use crate::support::*;

/// FAQ, Ultimate Horror: "You only need 2 air affinity to cast this minion."
#[test]
fn it_needs_two_air() {
    for air in 0..4 {
        let mut state = realm();
        // The realm has Spires on 3, 7 and 11.
        for sq in &[3, 7, 11][air..] { site(&mut state, *sq, 0, "Valley"); }
        assert_eq!(usize::from(state.thresholds_of(0).air), air);
        hold(&mut state, 0, "Ultimate Horror");
        let cast = Action::CastMinion { hand_idx: 0, sq: 8, region: Surface };
        assert_eq!(offers(&state, 0).contains(&cast), air >= 2, "{air} air");
    }
}
