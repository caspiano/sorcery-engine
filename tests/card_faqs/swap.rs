//! Official FAQs for Swap.
use crate::support::*;
use sorcery_engine::actions::{CastTarget, SwapTarget};

/// FAQ, Swap: "If one of the targets cannot be targeted or teleported (e.g. Iron Man Talus), neither target moves."
#[test]
fn neither_target_moves_if_one_of_them_cannot() {
    for (name, moves) in [("Ogre Goons", true), ("Iron Man Talus", false)] {
        let mut state = realm();
        let first = put(&mut state, name, 1, at(7, Surface));
        let second = put(&mut state, "Foot Soldier", 1, at(13, Surface));
        hold(&mut state, 0, "Swap");
        let target = |unit_id, sq| SwapTarget::Minion { unit_id, at: at(sq, Surface), placement: None };
        let swap = Action::CastSpell {
            source: CastSource::Hand(0), caster_id: avatar(&state, 0),
            target: CastTarget::Swap { first: target(first, 7), second: target(second, 13) },
        };
        act(&mut state, 0, swap);
        assert!(!state.has_pending_response());
        assert_eq!([first, second].map(|id| unit(&state, id).sq), if moves { [13, 7] } else { [7, 13] }, "{name}");
        assert_eq!(state.players[0].cemetery.as_slice(), [card("Swap")]);
    }
}
