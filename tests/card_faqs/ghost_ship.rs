//! Official FAQs for Ghost Ship.
use crate::support::*;

/// FAQ, Ghost Ship: "If I teleport my Ghost Ship from the void to a site, does its ability trigger?" "Yes."
#[test]
fn a_teleport_from_the_void_to_a_site_summons_a_spirit() {
    for from in [Void, Surface] {
        let mut state = realm();
        if from == Void {
            void(&mut state, &[12]);
        }
        let ship = put(&mut state, "Ghost Ship", 0, at(12, from));
        state.players[1].cemetery.push(card("Cloud Spirit"));
        cast_magic(&mut state, "Teleport", Some(6), None);
        act(&mut state, 0, Action::Teleport { unit_id: ship, dest: at(6, Surface) });
        assert_eq!((unit(&state, ship).sq, unit(&state, ship).region), (6, Surface));
        let haunt = Action::ChooseCemeteryCard { card: Some(CemeteryCard { owner: 1, index: 0 }) };
        assert_eq!(offers(&state, 0).contains(&haunt), from == Void, "a teleport between 2 sites is not from the void");
        if from == Void {
            act(&mut state, 0, haunt);
            let spirit = unit(&state, named(&state, "Cloud Spirit"));
            assert_eq!((spirit.sq, spirit.region, spirit.controller), (6, Surface, 0));
            assert!(state.players[1].cemetery.is_empty());
        }
        assert!(!state.has_pending_response());
    }
}
