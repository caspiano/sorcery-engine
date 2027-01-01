//! Official FAQs for Dragonlord.
use crate::support::*;
use sorcery_engine::catalog::borrowed_abilities::set_aside_dragon;

/// Player 0's Dragonlord has paid for the abilities of its set-aside Dragon this turn.
fn borrowed(dragon: &str) -> (GameState, u16) {
    let mut state = realm_for("Dragonlord", "Sorcerer");
    assert!(set_aside_dragon(&mut state, 0, card(dragon)));
    let source_id = avatar(&state, 0);
    act(&mut state, 0, Action::ActivateAbility { source_id, ability: Activation::BorrowSetAside });
    (state, source_id)
}

/// Discards Flame Strike for Ignis Rex's ability, at square 7.
fn breathe(state: &mut GameState, source_id: u16) {
    hold(state, 0, "Flame Strike");
    act(state, 0, Action::ActivateAbility { source_id, ability: Activation::DiscardAt { hand_idx: 0, sq: 7 } });
}

/// FAQ, Dragonlord: "No, power is a characteristic, not an ability. The Dragonlord will only gain the abilities printed
/// in the text box."
#[test]
fn it_gains_the_dragons_abilities_but_not_its_power() {
    let (mut state, me) = borrowed("Ignis Rex");
    assert_eq!(state.unit_power(unit(&state, me)), 1, "Ignis Rex has 6");
    assert!(state.unit_keywords(unit(&state, me)).has(Keywords::AIRBORNE));
    let troll = put(&mut state, "Bosk Troll", 1, at(7, Surface));
    breathe(&mut state, me);
    assert!(!alive(&state, troll));
}

/// FAQ, Dragonlord, on Ignis Rex's ability: "the Dragonlord will deal fire damage."
#[test]
fn ignis_rexs_ability_deals_fire_damage() {
    let (mut state, me) = borrowed("Ignis Rex");
    // The Phoenix gains power from fire damage, and a real Ignis Rex is immune to it.
    let [bears, phoenix, ignis] = ["Brown Bears", "Askelon Phoenix", "Ignis Rex"].map(|name| put(&mut state, name, 1, at(7, Surface)));
    breathe(&mut state, me);
    assert_eq!([bears, phoenix, ignis].map(|id| unit(&state, id).damage), [3, 0, 0]);
    assert_eq!([bears, phoenix, ignis].map(|id| state.unit_power(unit(&state, id))), [4, 5, 6]);
}

/// FAQ, Dragonlord: "Same answer for Adtonitum and air damage."
#[test]
fn adtonitums_ability_does_not_deal_fire_damage() {
    let (mut state, me) = borrowed("Adtonitum");
    let phoenix = put(&mut state, "Askelon Phoenix", 1, at(7, Surface));
    act(&mut state, 0, Action::MoveUnit { unit_id: me, dest: at(7, Surface) });
    act_on(&mut state, 0, |action| matches!(action, Action::ChooseDamage { deal: true, .. }));
    let struck = unit(&state, phoenix);
    assert_eq!((struck.damage, state.unit_power(struck)), (3, 4), "the Phoenix only turns fire damage into power");
}
