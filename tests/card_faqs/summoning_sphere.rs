//! Official FAQs for Summoning Sphere.
use crate::support::*;

fn summon(sq: u8, region: Region) -> Action {
    Action::CastMinion { hand_idx: 0, sq, region }
}

/// FAQ, Summoning Sphere: "The effect only allows you to break the restriction of choosing one of your own sites, but not
/// the rule about summoning atop the site."
#[test]
fn only_a_burrower_may_be_summoned_underground_there() {
    let mut state = realm();
    hold(&mut state, 0, "Cave Trolls");
    assert!(!offers(&state, 0).contains(&summon(18, Surface)), "18 is the opponent's site");
    cast_aura(&mut state, "Summoning Sphere", 12);
    for (name, burrows) in [("Bosk Troll", false), ("Cave Trolls", true)] {
        hold(&mut state, 0, name);
        let offered = offers(&state, 0);
        assert!(offered.contains(&summon(18, Surface)) && !offered.contains(&summon(16, Surface)), "{name}");
        assert_eq!(offered.contains(&summon(18, Underground)), burrows, "{name}");
    }
}

/// FAQ, Summoning Sphere, on playing minions there for free: "No. This effect simply provides additional locations where you
/// may summon your minions."
#[test]
fn minions_cost_as_much_there_as_anywhere() {
    let mut state = realm();
    cast_aura(&mut state, "Summoning Sphere", 12);
    let mana = state.available_mana(0);
    assert!(state.pay_mana(0, (mana - 2) as u8));
    hold(&mut state, 0, "Bosk Troll");
    let mut short = state.clone();
    assert!(short.pay_mana(0, 1));
    assert!(!offers(&short, 0).contains(&summon(18, Surface)), "a Bosk Troll costs 2");
    act(&mut state, 0, summon(18, Surface));
    assert_eq!(state.available_mana(0), 0);
}
