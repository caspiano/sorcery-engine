//! Official FAQs for Shackled Demon.
use crate::support::*;

fn releases(state: &GameState) -> Vec<Action> {
    offers(state, 0).into_iter().filter(|a| matches!(a, Action::ActivateAbility { ability: Activation::FreeCaptive { .. }, .. })).collect()
}

/// FAQ, Shackled Demon: "Only units can tap, so a spellcaster artifact or site would be unable to release the demon."
#[test]
fn only_a_unit_can_tap_to_release_him() {
    let mut state = realm();
    let me = avatar(&state, 0);
    unit_mut(&mut state, me).sq = 0;
    artifact(&mut state, "Char Omphalos", 0, at(6, Surface), None);
    site(&mut state, 8, 0, "River of Flame");
    let demon = cast_minion(&mut state, "Shackled Demon", at(7, Surface));
    assert!(unit(&state, demon).is_disabled());
    assert_eq!(releases(&state), [], "beside a Spellcaster artifact and a Spellcaster site");

    let wizard = put(&mut state, "Apprentice Wizard", 0, at(12, Surface));
    let [release] = releases(&state)[..] else { panic!("the wizard alone can release him") };
    assert!(matches!(release, Action::ActivateAbility { source_id, .. } if source_id == wizard));
    act(&mut state, 0, release);
    assert!(unit(&state, wizard).tapped && !unit(&state, demon).is_disabled());
}
