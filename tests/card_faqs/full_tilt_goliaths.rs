//! Official FAQs for Full-tilt Goliaths.
use crate::support::*;

fn silenced(state: &GameState) -> Vec<u8> {
    (0..20).filter(|&sq| state.sites[usize::from(sq)].is_some() && state.site_is_silenced(sq)).collect()
}

/// FAQ, Full-tilt Goliaths: "Nearby sites only, at the moment the genesis resolves. (Units, artifacts, and auras are not affected.)"
#[test]
fn it_silences_the_sites_nearby_when_it_enters_and_nothing_else() {
    let mut state = realm();
    for sq in [11, 12, 16] { site(&mut state, sq, 1, "Valley"); }
    void(&mut state, &[8]);
    let spirit = put(&mut state, "Cloud Spirit", 0, at(6, Surface));
    let dagger = put(&mut state, "Bosk Troll", 0, at(6, Surface));
    artifact(&mut state, "Poisonous Dagger", 0, at(6, Surface), Some(dagger));
    cast_aura(&mut state, "Flood", 11);
    let goliaths = cast_minion(&mut state, "Full-tilt Goliaths", at(7, Surface));
    let nearby = [1, 2, 3, 6, 7, 11, 12, 13];
    assert_eq!(silenced(&state), nearby);

    let keywords = |id| state.unit_keywords(unit(&state, id));
    assert!(keywords(spirit).has(Keywords::AIRBORNE) && keywords(goliaths).has(Keywords::CHARGE), "units keep their abilities");
    assert!(keywords(dagger).has(Keywords::LETHAL), "so do artifacts");
    for sq in [11, 12] { assert_ne!(state.terrain_masks().water & 1 << sq, 0, "the Flood still floods {sq}"); }

    // The snow stays where it fell. It does not follow the Goliaths, or cover a site that is played later.
    act(&mut state, 0, Action::MoveUnit { unit_id: goliaths, dest: at(6, Surface) });
    hold(&mut state, 0, "Valley");
    act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 8 });
    assert_eq!(silenced(&state), nearby);
}
