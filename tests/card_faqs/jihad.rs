//! Official FAQs for Jihad.
use crate::support::*;

/// FAQ, Jihad: "The term 'summon' means 'enter the realm.' So, does that mean I can play minions here for free?" "No. This
/// effect simply provides additional locations where you may summon your fire minions."
#[test]
fn it_adds_places_to_summon_fire_minions_but_they_still_cost_mana() {
    let at_enemy_site = |name: &str, aura: bool, mana: u16| {
        let mut state = realm();
        if aura { cast_aura(&mut state, "Jihad", 11); }
        hold(&mut state, 0, name);
        let spare = state.available_mana(0) - mana;
        assert!(state.pay_mana(0, spare as u8));
        (state, Action::CastMinion { hand_idx: 0, sq: 16, region: Surface })
    };
    // Flametongue Newt is a fire minion that costs 2. Bosk Troll isn't a fire minion.
    for (name, aura, mana, offered) in [
        ("Flametongue Newt", true, 2, true), ("Flametongue Newt", true, 1, false), ("Flametongue Newt", true, 0, false),
        ("Flametongue Newt", false, 2, false), ("Bosk Troll", true, 20, false),
    ] {
        let (mut state, cast) = at_enemy_site(name, aura, mana);
        assert_eq!(offers(&state, 0).contains(&cast), offered, "{name}, Jihad {aura}, {mana} mana");
        if offered {
            act(&mut state, 0, cast);
            assert_eq!((state.available_mana(0), unit(&state, named(&state, name)).sq), (0, 16));
        }
    }
}
