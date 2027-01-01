//! Official FAQs for Saint of Redemption.
use crate::support::*;

/// FAQ, Saint of Redemption: "if a player casts Black Mass, they will not be able to reveal any minions, as none of them can be Evil."
#[test]
fn black_mass_finds_no_evil_minion_while_the_saint_is_in_the_realm() {
    for saint in [false, true] {
        let mut state = realm();
        if saint { put(&mut state, "Saint of Redemption", 1, at(19, Surface)); }
        state.players[0].spellbook = ["Ghoul", "Zap!", "Vile Imp", "Blink"].map(card).to_vec().into();
        cast_magic(&mut state, "Black Mass", None, None);
        let found: Vec<_> = offers(&state, 0).into_iter().filter(|action| matches!(action, Action::ChooseCard { card: Some(_) })).collect();
        assert_eq!(found.len(), if saint { 0 } else { 2 }, "{found:?}");
    }
}

/// FAQ, Saint of Redemption: "the Saint redeems all minions, and even the Persecutor's brand will not condemn a redeemed soul!"
#[test]
fn a_branded_minion_is_not_evil_beside_the_saint() {
    for saint in [false, true] {
        let mut state = realm_for("Persecutor", "Sorcerer");
        if saint { put(&mut state, "Saint of Redemption", 1, at(19, Surface)); }
        let troll = put(&mut state, "Bosk Troll", 1, at(14, Surface));
        let caster_id = avatar(&state, 0);
        act(&mut state, 0, Action::activate(caster_id, Activation::Printed { slot: 0, target_sq: None, target_unit: Some(troll) }));
        hold(&mut state, 0, "Begone!");
        let begone = Action::CastMagic { hand_idx: 0, caster_id, target_sq: None, target_unit: Some(troll) };
        assert_eq!(offers(&state, 0).contains(&begone), !saint);
    }
}
