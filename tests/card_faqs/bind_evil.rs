//! Official FAQs for Bind Evil.
use crate::support::*;

/// FAQ, Bind Evil: "The target only needs to be Evil when the spell is cast and resolves. It will continue to be disabled,
/// even if it stops being Evil later, until an adjacent Spellcaster taps specifically to release it."
#[test]
fn a_bound_minion_stays_disabled_when_it_stops_being_evil() {
    for brand in [true, false] {
        let mut state = realm_for(if brand { "Persecutor" } else { "Sorcerer" }, "Sorcerer");
        let name = if brand { "Bosk Troll" } else { "Vile Imp" };
        let [bound, other] = [0; 2].map(|_| put(&mut state, name, 1, at(7, Surface)));
        let wizard = put(&mut state, "Apprentice Wizard", 1, at(12, Surface));
        let caster_id = avatar(&state, 0);
        let bind = |id| Action::CastMagic { hand_idx: 0, caster_id, target_sq: None, target_unit: Some(id) };
        if brand {
            act(&mut state, 0, Action::ActivateAbility {
                source_id: caster_id, ability: Activation::Printed { slot: 0, target_sq: None, target_unit: Some(bound) },
            });
            hold(&mut state, 0, "Bind Evil");
            assert!(!offers(&state, 0).contains(&bind(other)), "a Troll is not Evil by itself");
        }
        cast_magic(&mut state, "Bind Evil", None, Some(bound));
        assert!(unit(&state, bound).is_disabled());
        if !brand {
            hold(&mut state, 0, "Bind Evil");
            assert!(offers(&state, 0).contains(&bind(other)));
            cast_minion(&mut state, "Saint of Redemption", at(1, Surface));
            hold(&mut state, 0, "Bind Evil");
            assert!(!offers(&state, 0).contains(&bind(other)), "no minion is Evil now");
            assert!(unit(&state, bound).is_disabled());
        }
        pass_turn(&mut state);
        assert!(!state.treats_as_evil(unit(&state, bound), 0));
        assert!(unit(&state, bound).is_disabled());
        act_on(&mut state, 1, |action| matches!(action,
            Action::ActivateAbility { source_id, ability: Activation::FreeCaptive { unit_id, .. } } if (*source_id, *unit_id) == (wizard, bound)));
        assert!(unit(&state, wizard).tapped && !unit(&state, bound).is_disabled());
    }
}
