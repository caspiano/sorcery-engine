//! Official FAQs for Blood Mana.
use crate::support::*;

/// FAQ, Blood Mana: "Do I still need to meet threshold requirements and pay additional costs, e.g. discarding a site for Craterize?" "Yes!"
#[test]
fn the_next_spell_still_needs_its_threshold_and_additional_cost() {
    for (earth, hand, offered) in [(true, &["Craterize", "Spire"][..], true), (true, &["Craterize"], false), (false, &["Craterize", "Spire"], false)] {
        let mut state = realm();
        if !earth { for sq in [0, 4, 8, 12] { site(&mut state, sq, 0, "Spire"); } }
        cast_magic(&mut state, "Blood Mana", None, None);
        state.players[0].hand = hand.iter().map(|name| card(name)).collect();
        let (me, mana) = (avatar(&state, 0), state.available_mana(0));
        let cast = Action::CastMagic { hand_idx: 0, caster_id: me, target_sq: Some(19), target_unit: None };
        assert_eq!(offers(&state, 0).contains(&cast), offered, "earth {earth}, hand {hand:?}");
        if offered {
            act(&mut state, 0, cast);
            assert!(state.sites[19].unwrap().is_rubble);
            assert_eq!((unit(&state, me).life, state.available_mana(0)), (12, mana));
            assert!(state.players[0].hand.is_empty() && state.players[0].cemetery.contains(&card("Spire")));
        }
    }
}

/// FAQ, Blood Mana: "Let's say your life is 16 and my life is 20. ... instead of mana, you pay 4 life. Your life is now 12 ...
/// The magic resolves, swapping our life totals. My life is now 12 and your life is 20."
#[test]
fn twist_of_fate_exchanges_the_life_left_after_paying_for_it() {
    let mut state = realm();
    let [me, you] = [0, 1].map(|player| avatar(&state, player));
    unit_mut(&mut state, me).life = 16;
    cast_magic(&mut state, "Blood Mana", None, None);
    let mana = state.available_mana(0);
    cast_magic(&mut state, "Twist of Fate", None, None);
    assert_eq!([me, you].map(|id| unit(&state, id).life), [20, 12]);
    assert_eq!(state.available_mana(0), mana);
}
