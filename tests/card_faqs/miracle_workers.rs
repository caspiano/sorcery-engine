//! Official FAQs for Miracle Workers.
use crate::support::*;

/// FAQ, Miracle Workers on The Geistwood: "Miracle Workers only return minions from the cemetery, and deathrites
/// resolve while the minions are still in the realm. The Miracle Workers could return other minions that died earlier that turn."
#[test]
fn on_the_geistwood_they_return_a_minion_that_died_earlier_but_none_that_dies_with_them() {
    for (ground, earlier) in [("The Geistwood", true), ("The Geistwood", false), ("Valley", true)] {
        let mut state = realm();
        site(&mut state, 12, 0, ground);
        for name in ["Miracle Workers", "Bosk Troll"] { put(&mut state, name, 0, at(12, Surface)); }
        if earlier {
            let wizard = put(&mut state, "Apprentice Wizard", 0, at(6, Surface));
            cast_magic(&mut state, "Zap!", Some(6), Some(wizard));
            assert!(!alive(&state, wizard));
        }
        cast_magic(&mut state, "Major Explosion", Some(12), None);
        let picks: Vec<Option<CardId>> = offers(&state, 0).into_iter().filter_map(|action| match action {
            Action::ChooseCemeteryCard { card } => Some(card.map(|CemeteryCard { owner, index }| state.players[usize::from(owner)].cemetery[index])),
            _ => None,
        }).collect();
        if ground == "The Geistwood" && earlier {
            assert_eq!(picks, [Some(card("Apprentice Wizard")), None]);
            act_on(&mut state, 0, |action| matches!(action, Action::ChooseCemeteryCard { card: Some(_) }));
            assert_eq!(state.players[0].hand, [card("Apprentice Wizard")]);
        } else {
            assert_eq!(picks, [], "{ground}, earlier death {earlier}");
            assert!(state.players[0].hand.is_empty());
        }
        for name in ["Miracle Workers", "Bosk Troll"] { assert!(state.players[0].cemetery.contains(&card(name))); }
    }
}
