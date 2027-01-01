//! Official FAQs for Fey Changeling, and for Roaming Monster, which shares one.
use crate::support::*;

fn places(state: &GameState) -> Vec<(u8, Region)> {
    offers(state, 0).into_iter().filter_map(|action| match action {
        Action::CastMinion { sq, region, .. } => Some((sq, region)),
        _ => None,
    }).collect()
}

/// FAQ, Fey Changeling: "You cannot choose to summon a minion underground, underwater, or in the void unless it has the
/// appropriate ability."
#[test]
fn it_is_summoned_to_the_surface_of_any_site_and_nowhere_else() {
    let mut state = realm();
    void(&mut state, &[7]);
    hold(&mut state, 0, "Fey Changeling");
    let mut found = places(&state);
    found.sort_by_key(|&(sq, _)| sq);
    assert_eq!(found, (0..20).filter(|&sq| sq != 7).map(|sq| (sq, Surface)).collect::<Vec<_>>());
    // Square 4 is a Valley and square 5 is a Pond.
    for (name, place) in [("Sewer Rats", (4, Underground)), ("Sewer Rats", (5, Underwater)), ("Nommo Monitor", (7, Void))] {
        hold(&mut state, 0, name);
        assert!(places(&state).contains(&place), "{name} has the ability");
    }
}

/// FAQ, Fey Changeling and Roaming Monster: "does that mean I can play this minion for free?" "No. This effect simply
/// provides additional locations where you may summon this minion."
#[test]
fn a_minion_that_may_be_summoned_to_any_site_still_costs_its_mana() {
    for (name, cost) in [("Fey Changeling", 3), ("Roaming Monster", 5)] {
        for (mana, legal) in [(cost - 1, false), (cost, true)] {
            let mut state = realm();
            hold(&mut state, 0, name);
            let spare = state.available_mana(0) - mana;
            assert!(state.pay_mana(0, spare as u8));
            assert_eq!(places(&state).contains(&(16, Surface)), legal, "{name} with {mana} mana");
            if legal {
                act(&mut state, 0, Action::CastMinion { hand_idx: 0, sq: 16, region: Surface });
                assert_eq!(state.available_mana(0), 0);
                assert_eq!(unit(&state, named(&state, name)).sq, 16);
            }
        }
    }
}
