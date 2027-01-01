//! Official FAQs for Orb of Ba'al Berith.
use crate::support::*;
use sorcery_engine::engine::{CastDeclaration, CastTarget, CostChoice};

/// FAQ, Orb of Ba'al Berith: must I pay Craterize's additional cost again? "No. The Orb copies the spell after costs have been paid."
#[test]
fn a_copied_craterize_costs_no_second_site_or_mana() {
    let mut state = realm();
    artifact(&mut state, "Orb of Ba'al Berith", 0, at(3, Surface), None);
    state.players[0].hand = ["Craterize", "Valley", "Pond"].map(card).to_vec();
    let (mana, caster_id) = (state.available_mana(0), avatar(&state, 0));
    act(&mut state, 0, Action::CastMagic { hand_idx: 0, caster_id, target_sq: Some(12), target_unit: None });
    act(&mut state, 0, Action::ChooseCost { choice: CostChoice::OfferHand { hand_idx: 1 } });
    assert_eq!((state.players[0].hand.as_slice(), mana - state.available_mana(0)), (&[card("Pond")][..], 8));
    let target = CastTarget::Magic { target_sq: Some(10), target_unit: None };
    act(&mut state, 0, Action::ChooseCast { declaration: CastDeclaration::New { origin: None, target } });
    assert!(!state.has_pending_response());
    for sq in [10, 12] { assert!(state.sites[sq].unwrap().is_rubble, "the copy and the original each destroy a site"); }
    assert_eq!(state.players[0].hand, [card("Pond")]);
    // The 2 destroyed sites no longer give their mana.
    assert_eq!(mana - state.available_mana(0), 8 + 2);
}
