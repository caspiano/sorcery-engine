//! Official FAQs for Drums of Doom.
use crate::support::*;
use sorcery_engine::engine::DamageRedirect;

/// Strike a minion of player 1 for 3, with a guard beside it. The Drums are on square 0, so square 6 is nearby them
/// and square 7 is not.
fn strike(struck: &str, struck_sq: u8, guard: &str, guard_sq: u8) -> (GameState, u16, u16) {
    let mut state = realm();
    artifact(&mut state, "Drums of Doom", 0, at(0, Surface), None);
    let target_id = put(&mut state, struck, 1, at(struck_sq, Surface));
    let guard = put(&mut state, guard, 1, at(guard_sq, Surface));
    let attacker_id = put(&mut state, "Bosk Troll", 0, at(struck_sq, Surface));
    unit_mut(&mut state, target_id).disabled = true;
    unit_mut(&mut state, guard).tapped = true;
    act(&mut state, 0, Action::AttackUnit { attacker_id, target_id });
    (state, target_id, guard)
}

/// FAQ, Drums of Doom: "If the minion actually being damaged is not near the Drums, the damage is not Lethal."
#[test]
fn redirected_damage_is_lethal_only_if_the_bodyguard_is_nearby() {
    for (struck, guard) in [("Ten-tonne Slug", "Sir Gawain"), ("Queen of Midland", "Royal Bodyguard")] {
        for (struck_sq, guard_sq, guard_dies) in [(6, 7, false), (7, 6, true)] {
            let (mut state, struck_id, guard_id) = strike(struck, struck_sq, guard, guard_sq);
            // Sir Gawain must take it, and the Royal Bodyguard may.
            if guard == "Royal Bodyguard" {
                let choice = Some(DamageRedirect::Printed { unit_id: guard_id });
                act(&mut state, 1, Action::ChooseDamageRedirect { from: struck_id, choice });
            }
            assert_eq!(unit(&state, struck_id).damage, 0);
            assert_eq!(alive(&state, guard_id), !guard_dies, "{guard} on {guard_sq}");
            if !guard_dies { assert_eq!(unit(&state, guard_id).damage, 3); }
        }
    }
}
