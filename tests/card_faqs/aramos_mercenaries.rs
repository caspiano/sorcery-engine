//! Official FAQs for Aramos Mercenaries.
use crate::support::*;

/// FAQ, Aramos Mercenaries: "Yes, since you're still casting it (and not summoning it directly)."
#[test]
fn discarding_a_card_for_them_still_needs_two_fire() {
    for (fire_sites, offered) in [(1, false), (2, true)] {
        let mut state = realm();
        for sq in [2, 6, 10, 14].into_iter().skip(fire_sites) { site(&mut state, sq, 0, "Valley"); }
        let mana = state.available_mana(0) as u8;
        assert!(state.pay_mana(0, mana));
        state.players[0].hand = vec![card("Aramos Mercenaries"), card("Bosk Troll")];
        let cast = Action::CastMinion { hand_idx: 0, sq: 7, region: Surface };
        assert_eq!(offers(&state, 0).contains(&cast), offered, "{fire_sites} fire");
        if offered {
            act(&mut state, 0, cast);
            act_on(&mut state, 0, |_| true);
            assert_eq!(unit(&state, named(&state, "Aramos Mercenaries")).sq, 7);
            assert_eq!(state.players[0].cemetery.as_slice(), [card("Bosk Troll")]);
            assert!(state.players[0].hand.is_empty());
        }
    }
}
