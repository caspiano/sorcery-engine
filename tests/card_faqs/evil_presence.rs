//! Official FAQs for Evil Presence.
use crate::support::*;

/// FAQ, Evil Presence: "does that mean I can play minions here for free?" "No. This effect simply provides additional
/// locations where you may summon your minions."
#[test]
fn a_spirit_summoned_there_still_costs_its_mana() {
    let spirit = Action::CastMinion { hand_idx: 0, sq: 16, region: Surface };
    let mut state = realm();
    hold(&mut state, 0, "Cloud Spirit");
    assert!(!offers(&state, 0).contains(&spirit), "an enemy site");
    cast_aura(&mut state, "Evil Presence", 10);
    hold(&mut state, 0, "Cloud Spirit");
    for (mana, legal) in [(1, false), (2, true)] {
        let spare = state.available_mana(0) - mana;
        let mut state = state.clone();
        assert!(state.pay_mana(0, spare as u8));
        assert_eq!(offers(&state, 0).contains(&spirit), legal, "with {mana} mana");
        if legal {
            act(&mut state, 0, spirit);
            assert_eq!(state.available_mana(0), 0);
            assert_eq!(unit(&state, named(&state, "Cloud Spirit")).sq, 16);
        }
    }
}
