//! Official FAQs for Crusade.
use crate::support::*;

/// FAQ, Crusade: "This effect simply provides additional locations where you may summon your earth minions."
#[test]
fn it_adds_places_to_summon_earth_minions_but_they_still_cost_mana() {
    let places = |state: &GameState| -> Vec<u8> {
        offers(state, 0).into_iter().filter_map(|action| match action {
            Action::CastMinion { sq, region: Surface, .. } if sq >= 15 => Some(sq),
            _ => None,
        }).collect()
    };
    let mut state = realm();
    hold(&mut state, 0, "Bosk Troll");
    assert!(places(&state).is_empty(), "only to your own sites");
    cast_aura(&mut state, "Crusade", 12);
    hold(&mut state, 0, "Hellhounds");
    assert!(places(&state).is_empty(), "only earth minions");
    hold(&mut state, 0, "Bosk Troll");
    assert_eq!(places(&state), [17, 18]);

    let spare = state.available_mana(0) - 2;
    assert!(state.pay_mana(0, spare as u8));
    let mut poor = state.clone();
    assert!(poor.pay_mana(0, 1));
    assert!(places(&poor).is_empty(), "the Troll costs 2");
    let troll = cast_minion(&mut state, "Bosk Troll", at(17, Surface));
    assert_eq!((unit(&state, troll).sq, state.available_mana(0)), (17, 0));
}
