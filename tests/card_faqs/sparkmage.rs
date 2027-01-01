//! Official FAQs for Sparkmage.
use crate::support::*;

fn printed(source_id: u16, target_sq: Option<u8>) -> Action {
    Action::ActivateAbility { source_id, ability: Activation::Printed { slot: 0, target_sq, target_unit: None } }
}

/// FAQ, Sparkmage, on a Mix Aer: "Yes. The Sparkmage ability considers printed threshold on the spell."
#[test]
fn a_threshold_that_was_waived_still_counts() {
    let mut state = realm_for("Sparkmage", "Sorcerer");
    for sq in [3, 7, 11] { site(&mut state, sq, 0, "Valley"); }
    assert_eq!(state.thresholds_of(0).air, 0);
    let me = avatar(&state, 0);
    let mix = artifact(&mut state, "Mix Aer", 0, at(2, Surface), Some(me));
    let [first, second] = [7, 8].map(|sq| put(&mut state, "Ten-tonne Slug", 1, at(sq, Surface)));
    hold(&mut state, 0, "Arc Lightning");
    let zap = Action::CastMagic { hand_idx: 0, caster_id: me, target_sq: Some(7), target_unit: Some(first) };
    assert!(!offers(&state, 0).contains(&zap), "it needs two air");
    act(&mut state, 0, printed(mix, None));
    act(&mut state, 0, zap);
    assert_eq!(unit(&state, first).damage, 4);
    act(&mut state, 0, printed(me, Some(8)));
    assert_eq!(unit(&state, second).damage, 2, "Arc Lightning has two air printed");
}
