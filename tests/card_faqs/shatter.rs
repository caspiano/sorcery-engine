//! Official FAQs for Shatter.
use crate::support::*;

/// FAQ, Shatter: "Does the disabled minion have to be near the caster?" "Yes."
#[test]
fn the_disabled_minion_must_be_near_the_caster() {
    let mut state = realm();
    let wizard = put(&mut state, "Apprentice Wizard", 0, at(11, Surface));
    // The Avatar is on 2, and the wizard on 11. Square 8 is near only the Avatar, 16 only the wizard, 14 neither.
    let sleepers = [8, 16, 14].map(|sq| {
        let id = put(&mut state, "Ogre Goons", 1, at(sq, Surface));
        unit_mut(&mut state, id).disabled = true;
        id
    });
    hold(&mut state, 0, "Shatter");
    let shatter = |caster_id, target| Action::CastMagic { hand_idx: 0, caster_id, target_sq: None, target_unit: Some(target) };
    let offered = offers(&state, 0);
    for (caster, near) in [(avatar(&state, 0), [true, false, false]), (wizard, [false, true, false])] {
        assert_eq!(sleepers.map(|id| offered.contains(&shatter(caster, id))), near);
    }
    act(&mut state, 0, shatter(wizard, sleepers[1]));
    assert_eq!(sleepers.map(|id| alive(&state, id)), [true, false, true]);
}
