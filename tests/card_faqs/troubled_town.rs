//! Official FAQs for Troubled Town.
use crate::support::*;
use sorcery_engine::actions::CastTarget;

/// FAQ, Troubled Town, on Townsfolk from outside the card pool in limited play: "You do not need them in your collection in
/// draft or sealed. You still need to meet the threshold requirement to cast them, though!"
#[test]
fn limited_play_supplies_both_townsfolk_but_not_their_threshold() {
    // Serava Townsfolk need water, and Eltham Townsfolk earth.
    for (format, water, offered) in [
        (GameFormat::Limited, true, [true, true]),
        (GameFormat::Limited, false, [false, true]),
        (GameFormat::Constructed, true, [false, false]),
    ] {
        let mut state = realm();
        state.format = format;
        if !water { for sq in [1, 5, 9, 13] { site(&mut state, sq, 0, "Valley"); } }
        void(&mut state, &[14]);
        hold(&mut state, 0, "Troubled Town");
        act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 14 });
        assert!(state.players[0].collection.is_empty());
        let caster_id = avatar(&state, 0);
        let cast = |name| Action::CastSpell {
            source: CastSource::Collection(card(name)), caster_id, target: CastTarget::minion(at(14, Surface)),
        };
        let townsfolk = ["Serava Townsfolk", "Eltham Townsfolk"];
        assert_eq!(townsfolk.map(|name| offers(&state, 0).contains(&cast(name))), offered, "{format:?}, water {water}");
        for (name, _) in townsfolk.into_iter().zip(offered).filter(|(_, offered)| *offered) {
            let mut state = state.clone();
            act(&mut state, 0, cast(name));
            assert_eq!(unit(&state, named(&state, name)).sq, 14);
        }
    }
}
