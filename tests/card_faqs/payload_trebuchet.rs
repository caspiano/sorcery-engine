//! Official FAQs for Payload Trebuchet.
use crate::support::*;
use sorcery_engine::engine::LaunchCost;

/// FAQ, Payload Trebuchet and Siege Ballista, on whether both units need to have been in play for a turn or have Charge:
/// "Yes. Summoning sick units can't be tapped to pay costs."
#[test]
fn both_crew_members_need_a_turn_in_play_or_charge() {
    for weapon in ["Payload Trebuchet", "Siege Ballista"] {
        for (newcomer, ready) in [("Bosk Troll", false), ("Wild Fanatic", true)] {
            for new_bearer in [true, false] {
                let mut state = realm();
                let old = put(&mut state, "Bosk Troll", 0, at(7, Surface));
                let new = put(&mut state, newcomer, 0, at(7, Surface));
                let (bearer, helper) = if new_bearer { (new, old) } else { (old, new) };
                let source = artifact(&mut state, weapon, 0, at(7, Surface), Some(bearer));
                let target = put(&mut state, "Brown Bears", 1, at(9, Surface));
                hold(&mut state, 0, "Minor Explosion");
                let fire = Action::activate(source, if weapon == "Siege Ballista" {
                    Activation::WithUnit { unit_id: helper, target_id: target }
                } else {
                    Activation::LaunchAt { helper_id: helper, sq: 9, cost: LaunchCost::Discard, index: 0 }
                });
                assert!(offers(&state, 0).contains(&fire), "{weapon}: both have been here for a turn");
                unit_mut(&mut state, new).entered_turn = state.turn;
                assert_eq!(offers(&state, 0).contains(&fire), ready, "{weapon}: new {newcomer}, bearer {new_bearer}");
                if ready {
                    act(&mut state, 0, fire);
                    assert!(unit(&state, bearer).tapped && unit(&state, helper).tapped);
                    assert_eq!(unit(&state, target).damage, 3);
                }
            }
        }
    }
}
