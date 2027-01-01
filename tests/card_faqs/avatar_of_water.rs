//! Official FAQs for Avatar of Water.
use crate::support::*;

/// The squares the Avatar on `sq` may flood. Streams are on 7 and 8, and apart from them on 15.
fn floods(name: &str, sq: u8) -> Vec<u8> {
    let mut state = realm_for(name, "Sorcerer");
    for sq in 0..20 { site(&mut state, sq, 0, if [7, 8, 15].contains(&sq) { "Stream" } else { "Valley" }); }
    let source = avatar(&state, 0);
    unit_mut(&mut state, source).sq = sq;
    let mut found: Vec<u8> = offers(&state, 0).into_iter().filter_map(|action| match action {
        Action::ActivateAbility { source_id, ability: Activation::Printed { target_sq: Some(sq), .. } } if source_id == source => Some(sq),
        _ => None,
    }).collect();
    found.sort_unstable();
    found.dedup();
    found
}

/// FAQ, Avatar of Water and Waveshaper: "The body of water (if any) that your Avatar currently occupies.
/// If the Avatar isn't in any body of water, the ability won't function."
#[test]
fn your_body_of_water_is_the_one_your_avatar_is_in() {
    assert_eq!(floods("Avatar of Water", 7), [2, 3, 6, 7, 8, 9, 12, 13], "adjacent to either site of the body");
    assert_eq!(floods("Waveshaper", 7), [1, 2, 3, 4, 6, 7, 8, 9, 11, 12, 13, 14], "near either site of the body");
    for name in ["Avatar of Water", "Waveshaper"] {
        assert!(floods(name, 15).iter().all(|sq| [10, 11, 15, 16].contains(sq)), "{name} uses only its own body of water");
        assert!(floods(name, 15).contains(&10), "{name} on the lone Stream");
        assert!(floods(name, 12).is_empty(), "{name} on land beside the water");
    }
}
