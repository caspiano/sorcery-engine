//! Official FAQs for Altar of Malachai.
use crate::support::*;

/// FAQ, Altar of Malachai: "Damage is still dealt to your avatar for effects that care about dealing damage.
/// You just don't lose the game as a result!"
#[test]
fn the_avatar_still_takes_the_damage_of_the_blow_it_survives() {
    for sacrifice in [true, false] {
        let mut state = realm();
        site(&mut state, 3, 0, "Altar of Malachai");
        pass_turn(&mut state);
        let (mine, theirs) = (avatar(&state, 0), avatar(&state, 1));
        let doomed = unit_mut(&mut state, mine);
        (doomed.life, doomed.deaths_door, doomed.door_turn) = (0, true, 0);
        unit_mut(&mut state, theirs).life = 10;
        // Tapped, so that it can't defend.
        let offering = put(&mut state, "Foot Soldier", 0, at(3, Surface));
        unit_mut(&mut state, offering).tapped = true;
        // Its strike damage against units heals its controller.
        let vampire = put(&mut state, "Daperyll Vampire", 1, at(2, Surface));
        act(&mut state, 1, Action::AttackUnit { attacker_id: vampire, target_id: mine });
        act(&mut state, 0, Action::ChooseEntity { entity_id: sacrifice.then_some(offering) });
        assert_eq!(alive(&state, offering), !sacrifice);
        if sacrifice {
            assert_eq!((state.phase, state.winner), (Phase::Main, None));
            assert_eq!(unit(&state, theirs).life, 14, "the Vampire dealt its 4 damage");
        } else {
            assert_eq!((state.phase, state.winner), (Phase::Over, Some(1)));
        }
    }
}
