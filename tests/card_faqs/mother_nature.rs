//! Official FAQs for Mother Nature.
use crate::support::*;

/// FAQ, Mother Nature: "Here" references Mother Nature's exact location.
#[test]
fn the_minion_arrives_at_her_exact_location() {
    for region in [Surface, Underground] {
        let mut state = realm();
        let here = at(8, region);
        let mother = put(&mut state, "Mother Nature", 0, here);
        artifact(&mut state, "All-terrain Vestments", 0, here, Some(mother));
        settle(&mut state);
        state.players[0].spellbook.push(card("Cave Trolls"));
        pass_turn(&mut state);
        act(&mut state, 1, Action::EndTurn);
        act_on(&mut state, 0, |action| matches!(action, Action::ChooseEntity { entity_id: Some(_) }));
        let trolls = named(&state, "Cave Trolls");
        assert_eq!((unit(&state, trolls).sq, unit(&state, trolls).region), (8, region));
    }
}
