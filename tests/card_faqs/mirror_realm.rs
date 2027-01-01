//! Official FAQs for Mirror Realm.
use crate::support::*;

/// Play Mirror Realm on 7 as a copy of `name`, which is on 8.
fn mirror(name: &str) -> GameState {
    let mut state = realm();
    site(&mut state, 8, 0, name);
    void(&mut state, &[7]);
    hold(&mut state, 0, "Mirror Realm");
    act(&mut state, 0, Action::PlaySiteCopy { hand_idx: Some(0), sq: 7, source_sq: 8 });
    state
}

/// FAQ, Mirror Realm: when it loses its abilities later, it "remains a copy, but any abilities that were printed on the
/// original site are now ignored."
#[test]
fn smokestacks_played_later_leave_it_a_copy_without_the_abilities() {
    // Hamlet makes an Ordinary minion cost 1 less.
    let mut state = mirror("Hamlet");
    let is_hamlet = |state: &GameState| {
        let site = state.sites[7].unwrap();
        (site.card, site.physical_card()) == (card("Hamlet"), card("Mirror Realm"))
    };
    let price = |state: &GameState| {
        let mut state = state.clone();
        let mana = state.available_mana(0);
        cast_minion(&mut state, "Bosk Troll", at(7, Surface));
        mana - state.available_mana(0)
    };
    assert!(is_hamlet(&state));
    assert_eq!(price(&state), 1);
    void(&mut state, &[11]);
    let me = avatar(&state, 0);
    unit_mut(&mut state, me).tapped = false;
    hold(&mut state, 0, "Smokestacks of Gnaak");
    act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 11 });
    assert!(is_hamlet(&state));
    assert_eq!(price(&state), 2);
}

/// FAQ, Mirror Realm: "Does Mirror Realm also copy the rarity of the chosen site?" "Yes, it's as if you had the exact same card."
#[test]
fn it_copies_the_rarity_of_the_site() {
    // One fire needs an Ordinary or Exceptional site, and the other needs an Elite or Unique one.
    for (name, common) in [("Hamlet", true), ("Town", true), ("Major City", false), ("The Geistwood", false)] {
        let mut state = mirror(name);
        for (fire, burns) in [("Hamlet's Ablaze!", common), ("Castle's Ablaze!", !common)] {
            hold(&mut state, 0, fire);
            assert_eq!(offers(&state, 0).contains(&Action::CastAura { hand_idx: 0, anchor_sq: 7 }), burns, "{fire} on a copy of {name}");
        }
    }
}
