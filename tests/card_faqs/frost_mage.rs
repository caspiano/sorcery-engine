//! Official FAQs for Frost Mage.
use crate::support::*;

/// FAQ, Frost Mage: "If this ability is used on a minion that can't be disabled, is it still immune to damage?" "Yes, it is still immune to damage."
#[test]
fn a_minion_that_cannot_be_disabled_still_takes_no_damage() {
    for (name, disabled) in [("Bosk Troll", true), ("Iron Man Talus", false), ("Arctic Fox", false)] {
        let mut state = realm_for("Frost Mage", "Sorcerer");
        let target = put(&mut state, name, 1, at(7, Surface));
        unit_mut(&mut state, target).stealth = false;
        let mage = avatar(&state, 0);
        act(&mut state, 0, Action::activate(mage, Activation::Printed { slot: 0, target_sq: None, target_unit: Some(target) }));
        assert_eq!(unit(&state, target).is_disabled(), disabled, "{name}");
        cast_magic(&mut state, "Arc Lightning", Some(7), Some(target));
        assert_eq!(unit(&state, target).damage, 0, "{name}");

        // The ice lasts until the Mage's next turn.
        pass_turn(&mut state);
        pass_turn(&mut state);
        cast_magic(&mut state, "Arc Lightning", Some(7), Some(target));
        assert!(!alive(&state, target), "{name}");
    }
}
