//! Official FAQs for Feign Death.
use crate::support::*;

/// FAQ, Feign Death: "If I choose a minion that has no Deathrite ability, does it still gain stealth?" "Yes, it will still gain stealth."
#[test]
fn a_minion_without_a_deathrite_still_gains_stealth() {
    let mut state = realm();
    let troll = put(&mut state, "Bosk Troll", 0, at(7, Surface));
    assert!(!unit(&state, troll).stealth);
    cast_magic(&mut state, "Feign Death", None, Some(troll));
    assert!(alive(&state, troll) && unit(&state, troll).stealth);
    assert_eq!(state.players[0].hand, [card("Foot Soldier")], "and the spell is drawn");
}
