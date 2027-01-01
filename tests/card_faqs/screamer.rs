//! Official FAQs for Screamer.
use crate::support::*;

/// FAQ, Screamer, on forced movement: "No, the enemy is taking their own step which can benefit from movement abilities such
/// as Voidwalk or Airborne."
#[test]
fn the_enemy_steps_away_with_its_own_movement_abilities() {
    for (name, expected) in [
        ("Bosk Troll", vec![at(2, Surface), at(12, Surface)]),
        ("Barging Barghest", vec![at(2, Surface), at(12, Surface), at(8, Void)]),
        ("Plumed Pegasus", vec![at(2, Surface), at(3, Surface), at(12, Surface), at(13, Surface)]),
        // "An Immobile unit could not take a step at all" (Codex, Step), though a push would move it.
        ("Pudge Butcher", vec![]),
    ] {
        let mut state = realm();
        void(&mut state, &[8]);
        let enemy = put(&mut state, name, 1, at(7, Surface));
        cast_minion(&mut state, "Screamer", at(6, Surface));
        assert!(unit(&state, enemy).tapped, "{name}");
        let steps: Vec<_> = offers(&state, 0).into_iter().filter_map(|action| match action {
            Action::ChooseUnitStep { unit_id, dest } if unit_id == enemy => Some(dest),
            _ => None,
        }).collect();
        assert_eq!(steps, expected, "{name}");
        let Some(&dest) = expected.last() else { continue };
        act(&mut state, 0, Action::ChooseUnitStep { unit_id: enemy, dest });
        assert_eq!((unit(&state, enemy).sq, unit(&state, enemy).region), (dest.sq, dest.region), "{name}");
    }
}
