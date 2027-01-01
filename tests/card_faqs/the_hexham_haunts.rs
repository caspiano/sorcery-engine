//! Official FAQs for The Hexham Haunts.
use crate::support::*;

/// FAQ, The Hexham Haunts: "You may summon the Haunts to an affected site, and they must be burrowed. But the Haunts won't
/// gain Charge and Evil Presence will remain in the realm because the Haunts were not summoned 'here'"
#[test]
fn evil_presence_lets_them_in_burrowed_but_gives_nothing() {
    let summon = |region| Action::CastMinion { hand_idx: 0, sq: 18, region };
    for (name, region, here) in [("The Hexham Haunts", Underground, false), ("Cloud Spirit", Surface, true)] {
        let mut state = realm();
        hold(&mut state, 0, name);
        assert!(!offers(&state, 0).contains(&summon(region)), "18 is the opponent's site");
        cast_aura(&mut state, "Evil Presence", 12);
        hold(&mut state, 0, name);
        let other = if region == Surface { Underground } else { Surface };
        assert!(!offers(&state, 0).contains(&summon(other)), "{name}");
        act(&mut state, 0, summon(region));
        let spirit = named(&state, name);
        assert_eq!((unit(&state, spirit).sq, unit(&state, spirit).region), (18, region));
        assert_eq!(state.unit_keywords(unit(&state, spirit)).has(Keywords::CHARGE), here, "{name}");
        assert_eq!(state.auras.is_empty(), here, "{name}");
        assert_eq!(state.players[0].hand.contains(&card("Evil Presence")), here, "{name}");
    }
}
