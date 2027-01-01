//! Official FAQs for White Hart.
use crate::support::*;

/// FAQ, White Hart: "minions and locations which are nearby to the Hart, but are not the Hart, cannot be attacked."
#[test]
fn only_the_hart_can_be_attacked_at_its_location() {
    for guarded in [true, false] {
        let mut state = realm();
        site(&mut state, 7, 1, "Valley");
        let hart = put(&mut state, if guarded { "White Hart" } else { "Ogre Goons" }, 1, at(7, Surface));
        let other = put(&mut state, "Foot Soldier", 1, at(7, Surface));
        let attacker_id = put(&mut state, "Bosk Troll", 0, at(7, Surface));
        let offered = offers(&state, 0);
        assert!(offered.contains(&Action::AttackUnit { attacker_id, target_id: hart }));
        for attack in [Action::AttackUnit { attacker_id, target_id: other }, Action::AttackSite { attacker_id, sq: 7 }] {
            assert_eq!(offered.contains(&attack), !guarded, "{attack:?}, White Hart {guarded}");
        }
    }
}
