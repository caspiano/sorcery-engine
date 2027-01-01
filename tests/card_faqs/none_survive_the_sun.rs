//! Official FAQs for None Survive the Sun.
use crate::support::*;

/// FAQ, None Survive the Sun: it doesn't damage minions in the void. Only "minions on the surface burn," per card text.
#[test]
fn it_burns_only_minions_on_the_surface() {
    let mut state = realm();
    void(&mut state, &[0, 11]);
    // The sun is over 6, 7, 11 and 12. Everything here has 1 life.
    cast_aura(&mut state, "None Survive the Sun", 6);
    let in_void = [0, 11].map(|sq| put(&mut state, "Wills-o'-the-Wisp", 1, at(sq, Void)));
    let below = [at(12, Underground), at(5, Underwater)].map(|place| {
        let id = put(&mut state, "Foot Soldier", 1, place);
        unit_mut(&mut state, id).extra_keywords.0 |= Keywords::BURROWING | Keywords::SUBMERGE;
        id
    });
    let atop = [7, 10].map(|sq| put(&mut state, "Foot Soldier", 1, at(sq, Surface)));
    act(&mut state, 0, Action::EndTurn);
    for id in [in_void, below].concat() { assert!(alive(&state, id)); }
    for id in atop { assert!(!alive(&state, id)); }
}
