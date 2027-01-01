//! Official FAQs for Ignis Rex.
use crate::support::*;

/// FAQ, Ignis Rex: "Fire sites and fire spells are fire cards." Codex, Element: a fire spell needs fire threshold "or has"
/// a fire frame, and a site or spell of several elements "is each of those elements".
#[test]
fn a_fire_card_is_a_fire_site_or_a_fire_spell() {
    for (name, fire) in [
        ("Wasteland", true), ("Ruins", true), ("Firebolts", true), ("Flametongue Newt", true), ("Jihad", true), ("Purple Knight", true),
        ("Valley", false), ("Spire", false), ("Ersatz Platz", false), ("Bosk Troll", false), ("Lightning Bolt", false), ("Key to the City", false),
    ] {
        let mut state = realm();
        let rex = put(&mut state, "Ignis Rex", 0, at(6, Surface));
        let slug = put(&mut state, "Ten-tonne Slug", 1, at(7, Surface));
        hold(&mut state, 0, name);
        let burn = Action::activate(rex, Activation::DiscardAt { hand_idx: 0, sq: 7 });
        assert_eq!(offers(&state, 0).contains(&burn), fire, "{name}");
        if fire {
            act(&mut state, 0, burn);
            assert_eq!((unit(&state, slug).damage, state.players[0].cemetery.last()), (3, Some(&card(name))), "{name}");
        }
    }
}
