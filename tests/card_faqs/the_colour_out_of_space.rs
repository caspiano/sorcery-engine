//! Official FAQs for The Colour Out of Space.
use crate::support::*;

/// FAQ, The Colour Out of Space, away from the void and within Abundance: "it can provide additional mana. 0 + 1 = 1."
#[test]
fn abundance_gives_it_one_mana_when_it_would_give_none() {
    for (next_to_void, before, after) in [(false, 0, 1), (true, 1, 2)] {
        let mut state = realm();
        let others = if next_to_void { void(&mut state, &[8]); 13 } else { 14 };
        site(&mut state, 7, 0, "The Colour Out of Space");
        assert_eq!(state.source_mana(0), others + before);
        // Abundance covers 6, 7, 11 and 12. The other three give one more each.
        cast_aura(&mut state, "Abundance", 6);
        assert_eq!(state.source_mana(0), others + 3 + after, "next to the void: {next_to_void}");
    }
}
