//! Official FAQs for Squirming Mass.
use crate::support::*;

/// FAQ, Squirming Mass: "The current power of the minion that dies."
#[test]
fn it_gains_the_current_power_of_the_minion_that_dies() {
    // All three victims have 3 printed power.
    for (modifier, kill, gains) in [(None, "Arc Lightning", 3), (Some("Overpower"), "Poison Nova", 5), (Some("Shrink"), "Zap!", 0)] {
        let mut state = realm();
        let mass = put(&mut state, "Squirming Mass", 0, at(12, Surface));
        let victim = put(&mut state, "Ogre Goons", 0, at(7, Surface));
        let aim = |state: &mut GameState, name: &str| {
            hold(state, 0, name);
            act_on(state, 0, |a| matches!(a, Action::CastMagic { target_unit, .. } if target_unit.is_none_or(|id| id == victim)));
            if state.has_pending_response() { act_on(state, 0, |a| matches!(a, Action::ChooseUnit { unit_id } if *unit_id == victim)); }
        };
        if let Some(name) = modifier { aim(&mut state, name); }
        assert_eq!(state.unit_power(unit(&state, victim)), gains, "{modifier:?}");
        aim(&mut state, kill);
        assert!(!alive(&state, victim), "{kill}");
        assert_eq!(state.unit_power(unit(&state, mass)), gains, "after {modifier:?}");
    }
}
