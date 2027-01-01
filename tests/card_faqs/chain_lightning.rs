//! Official FAQs for Chain Lightning.
use crate::support::*;

/// FAQ, Chain Lightning: "All targets take the damage simultaneously."
#[test]
fn a_first_target_that_dies_still_shields_the_second() {
    // Shield Maidens: "Nearby allies take 1 less damage." They die from this damage, so a Troll hit after them would take 2.
    for (maidens_first, maidens_alive, damage) in [(true, true, 1), (false, true, 1), (true, false, 2)] {
        let mut state = realm();
        let maidens = put(&mut state, if maidens_alive { "Shield Maidens" } else { "Eltham Townsfolk" }, 1, at(7, Surface));
        let troll = put(&mut state, "Bosk Troll", 1, at(8, Surface));
        unit_mut(&mut state, maidens).damage = 1;
        let (first, second) = if maidens_first { (maidens, troll) } else { (troll, maidens) };
        let sq = unit(&state, first).sq;
        cast_magic(&mut state, "Chain Lightning", Some(sq), Some(first));
        act(&mut state, 0, Action::ChooseUnit { unit_id: second });
        assert_eq!(unit(&state, troll).damage, 0, "nothing is hit until every target is declared");
        act(&mut state, 0, Action::ChooseCost { choice: sorcery_engine::engine::CostChoice::Finish });
        assert!(!alive(&state, maidens));
        assert_eq!(unit(&state, troll).damage, damage);
    }
}
