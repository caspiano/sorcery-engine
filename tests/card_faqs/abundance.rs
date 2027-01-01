//! Official FAQs for Abundance.
use crate::support::*;

/// FAQ, Abundance: "they will get the benefit as well, if your Abundance affects their sites!"
#[test]
fn it_gives_mana_to_the_opponents_sites_too() {
    for (anchor_sq, extra) in [(1, 0), (11, 2)] {
        let mut state = realm();
        cast_aura(&mut state, "Abundance", anchor_sq);
        pass_turn(&mut state);
        assert_eq!(state.available_mana(1), 5 + extra, "five sites, and {extra} of them under the aura");
    }
}

/// FAQ, Abundance: "The extra Mana is provided immediately, as soon as the site is affected by the aura.
/// The extra mana is lost immediately if the aura stops affecting that site."
#[test]
fn its_mana_comes_and_goes_with_the_aura() {
    let mut state = realm();
    let mana = state.available_mana(0);
    cast_aura(&mut state, "Abundance", 6);
    assert_eq!(state.available_mana(0), mana - 5 + 4);
    cast_magic(&mut state, "Disenchant", Some(7), None);
    assert!(state.auras.is_empty());
    assert_eq!(state.available_mana(0), mana - 5 - 2);
}

/// FAQ, Abundance: "3 mana, because 1 (a site entering the realm under your control) + 1 (Abundance) + 1 (Genesis effect) = 3."
#[test]
fn an_ordinary_tower_played_into_it_gives_three_mana() {
    for tower in ["Dark Tower", "Gothic Tower", "Lone Tower"] {
        for (abundance, second_tower, gain) in [(true, false, 3), (false, false, 2), (true, true, 2)] {
            let mut state = realm();
            void(&mut state, &[7]);
            if abundance { cast_aura(&mut state, "Abundance", 6); }
            if second_tower { site(&mut state, 0, 0, tower); }
            hold(&mut state, 0, tower);
            let mana = state.available_mana(0);
            act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 7 });
            assert_eq!(state.available_mana(0), mana + gain, "{tower}, Abundance {abundance}, another one {second_tower}");
        }
    }
}
