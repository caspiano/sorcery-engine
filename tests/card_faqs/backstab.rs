//! Official FAQs for Backstab.
use crate::support::*;

/// FAQ, Backstab: "Your spellcaster must target both minions (which are in different regions), but that's impossible ...
/// You can only target minions in the region where the spell is being cast."
#[test]
fn a_minion_in_the_void_cannot_strike_a_minion_atop_a_site() {
    // Mover, victim, and whether the Avatar atop a site and the Head in the void may cast it.
    for (mover, victim, allowed) in [
        (at(7, Void), at(8, Surface), [false, false]),
        (at(6, Surface), at(7, Void), [false, false]),
        (at(7, Void), at(12, Void), [false, true]),
        (at(6, Surface), at(11, Surface), [true, false]),
    ] {
        let mut state = realm();
        void(&mut state, &[7, 12]);
        let casters = [avatar(&state, 0), put(&mut state, "Hauntless Head", 0, at(7, Void))];
        let stalker = put(&mut state, "Spectral Stalker", 0, mover);
        let prey = put(&mut state, "Spectral Stalker", 1, victim);
        unit_mut(&mut state, prey).tapped = true;
        hold(&mut state, 0, "Backstab");
        let casts = casters.map(|caster_id| Action::CastMagic { hand_idx: 0, caster_id, target_sq: None, target_unit: Some(stalker) });
        let offered = offers(&state, 0);
        assert_eq!(casts.map(|cast| offered.contains(&cast)), allowed, "{mover:?} to {victim:?}");
        for (cast, _) in casts.into_iter().zip(allowed).filter(|(_, allowed)| *allowed) {
            act(&mut state, 0, cast);
            act(&mut state, 0, Action::ChooseUnit { unit_id: prey });
            assert!(!alive(&state, prey));
            assert_eq!(unit(&state, stalker).sq, victim.sq);
        }
    }
}
