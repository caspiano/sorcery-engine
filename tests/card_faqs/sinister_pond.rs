//! Official FAQs for Sinister Pond.
use crate::support::*;
use sorcery_engine::actions::SiteTarget;

/// FAQ, Sinister Pond: "Start with the cost of the Evil minion in your hand, then subtract the cost of the Mortal at the
/// Pond. Remember that costs cannot be negative, so if the result is below zero, treat it as zero instead."
#[test]
fn the_price_is_the_evil_cost_minus_the_mortal_cost_and_never_below_zero() {
    for (mortal, evil, price) in [("Sawbones", "Mesmer Demon", 2), ("Apprentice Wizard", "Mesmer Demon", 0), ("Sir Pellinore", "Vile Imp", 0)] {
        let mut state = realm();
        site(&mut state, 7, 0, "Sinister Pond");
        let id = put(&mut state, mortal, 0, at(7, Surface));
        hold(&mut state, 0, evil);
        let transform = Action::ActivateSite { sq: 7, target: SiteTarget::Transform { unit_id: id, hand_idx: 0 } };
        let all = state.available_mana(0);
        assert!(state.pay_mana(0, (all - price) as u8));
        if price > 0 {
            let mut short = state.clone();
            assert!(short.pay_mana(0, 1));
            assert!(!offers(&short, 0).contains(&transform), "{mortal} to {evil} with {} mana", price - 1);
        }
        act(&mut state, 0, transform);
        assert_eq!((unit(&state, id).card, state.available_mana(0)), (card(evil), 0), "{mortal} to {evil}");
        assert!(state.players[0].hand.is_empty());
    }
}
