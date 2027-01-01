//! Official FAQs for Pollimorph.
use crate::support::*;

/// FAQ, Pollimorph, on an aura that Enchantress animated: "It is permanently a Frog token, and occupies a single location."
#[test]
fn an_animated_aura_stays_a_frog_on_one_location() {
    for pollimorph in [true, false] {
        let mut state = realm_for("Enchantress", "Sorcerer");
        cast_aura(&mut state, "Crusade", 6);
        let crusade = state.auras[0].id;
        let bears = put(&mut state, "Brown Bears", 1, at(19, Surface));
        cast_magic(&mut state, "Zap!", Some(19), Some(bears));
        act(&mut state, 0, Action::AnimateAura { aura_id: Some(crusade) });
        let squares = |state: &GameState| sorcery_engine::ecs::geometry::locations(state, unit(state, crusade)).collect::<Vec<_>>();
        assert_eq!(squares(&state).len(), 4);
        if pollimorph {
            cast_magic(&mut state, "Pollimorph", None, Some(crusade));
            act(&mut state, 0, Action::AnimateAura { aura_id: None });
            act(&mut state, 0, Action::ChooseDestination { dest: at(7, Surface) });
        }
        for _ in 0..4 { pass_turn(&mut state); }
        assert_eq!(state.auras.iter().any(|aura| aura.card == card("Crusade")), !pollimorph);
        assert_eq!(state.unit_index(crusade).is_some(), pollimorph);
        if pollimorph {
            assert!(unit(&state, crusade).card.def().name.starts_with("Frog"));
            assert_eq!(squares(&state), [at(7, Surface)]);
        }
    }
}
