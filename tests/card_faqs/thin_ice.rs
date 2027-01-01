//! Official FAQs for Thin Ice.
use crate::support::*;

/// FAQ, Thin Ice: "you could order the end of turn triggers so that the Beast takes a step away from the Thin Ice first, then
/// you would only submerge other minions atop Thin Ice if their total power was still 5 or greater"
#[test]
fn the_power_is_counted_as_its_trigger_resolves() {
    // The other minions, whether the Beast leaves first, and whether the ice breaks.
    for (others, beast_first, breaks) in [(1, true, false), (2, true, true), (1, false, true)] {
        let mut state = realm();
        site(&mut state, 7, 0, "Thin Ice");
        let beast = put(&mut state, "Questing Beast", 0, at(7, Surface));
        let goons: Vec<_> = (0..others).map(|_| put(&mut state, "Ogre Goons", 0, at(7, Surface))).collect();
        act(&mut state, 0, Action::EndTurn);
        act(&mut state, 0, if beast_first { Action::OrderEndTrigger { source_id: beast } } else { Action::OrderEndSiteTrigger { sq: 7 } });
        if beast_first { act(&mut state, 0, Action::ChooseStep { dest: Some(at(8, Surface)) }); }
        assert_eq!(state.active_player, 1, "both triggers are done");
        // Without Submerge, a submerged minion drowns.
        assert!(goons.iter().all(|&id| alive(&state, id) != breaks), "{others} others, Beast first {beast_first}");
        assert_eq!(alive(&state, beast).then(|| unit(&state, beast).sq), beast_first.then_some(8));
    }
}
