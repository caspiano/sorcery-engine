//! Official FAQs for Floodplain.
use crate::support::*;
use sorcery_engine::engine::{OptionalEffect, SiteTarget};

/// FAQ, Floodplain and Maelström: "Can I use Floodplain before Maelström triggers?" "No. Floodplain is an activated ability,
/// which can only be activated during your Main Phase."
#[test]
fn it_cannot_flood_a_site_before_maelstrom_pulls() {
    // Player 1 has Floodplain, a Valley, Maelström and a Pond on squares 15 to 18.
    let mut state = realm();
    for (sq, name) in [(15, "Floodplain"), (16, "Valley"), (17, "Maelström"), (18, "Pond")] { site(&mut state, sq, 1, name); }
    for sq in [11, 12, 13] { site(&mut state, sq, 0, "Valley"); }
    let ashore = put(&mut state, "Bosk Troll", 0, at(16, Surface));
    let afloat = put(&mut state, "Bosk Troll", 0, at(18, Surface));
    let flood = Action::ActivateSite { sq: 15, target: SiteTarget::Site(16) };

    act(&mut state, 0, Action::EndTurn);
    assert_eq!(state.phase, Phase::Start);
    let pull = [true, false].map(|accept| Action::ChooseOptional { effect: OptionalEffect::PullTowardSite { sq: 17 }, accept });
    let offered = offers(&state, 1);
    assert!(offered.len() == 2 && pull.iter().all(|action| offered.contains(action)), "only to pull or not: {offered:?}");
    act(&mut state, 1, pull[0]);
    assert_eq!((unit(&state, ashore).sq, unit(&state, afloat).sq), (16, 17), "the Valley was not flooded");

    act(&mut state, 1, Action::DrawChoice { deck: DeckChoice::Spellbook });
    assert_eq!(state.phase, Phase::Main);
    act(&mut state, 1, flood);
    assert_ne!(state.terrain_masks().water & 1 << 16, 0);
}
