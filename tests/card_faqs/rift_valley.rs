//! Official FAQs for Rift Valley.
use crate::support::*;
use sorcery_engine::engine::{CardinalDirection, CardinalDirection::{East, West}, PullApartSource};

fn rift(sq: u8, direction: CardinalDirection) -> Action {
    Action::PullApart { source: PullApartSource::Site { hand_idx: Some(0), copy_from: None }, sq, direction }
}

fn rifts(state: &GameState) -> Vec<Action> {
    offers(state, 0).into_iter().filter(|action| matches!(action, Action::PullApart { .. })).collect()
}

/// A realm with only these sites, player 0's Avatar on 2 and Rift Valley in hand.
fn sparse(sites: &[(u8, u8)]) -> GameState {
    let mut state = realm();
    state.sites.fill(None);
    for &(sq, player) in sites { site(&mut state, sq, player, "Valley"); }
    hold(&mut state, 0, "Rift Valley");
    state
}

/// FAQ, Rift Valley, on pulling apart a row with a single site: "No. That's not what "pull apart" means."
#[test]
fn it_needs_two_sites_side_by_side_to_pull_apart() {
    assert_eq!(rifts(&sparse(&[(2, 0), (11, 0), (15, 1)])), []);
    assert_eq!(rifts(&sparse(&[(2, 0), (11, 0), (13, 0), (15, 1)])), [], "a gap already separates them");
    let state = sparse(&[(2, 0), (11, 0), (12, 0), (15, 1)]);
    assert_eq!(rifts(&state), [rift(11, West), rift(12, East)]);
}

/// FAQ, Rift Valley, on whether it can be played non-adjacent to your other sites this way: "Yes."
#[test]
fn it_can_pull_apart_sites_that_are_not_next_to_yours() {
    let mut state = sparse(&[(2, 0), (17, 1), (18, 1)]);
    let ordinary: Vec<_> = offers(&state, 0).into_iter().filter(|action| matches!(action, Action::AvatarPlaySite { .. })).collect();
    assert_eq!(ordinary, [1, 3, 7].map(|sq| Action::AvatarPlaySite { hand_idx: 0, sq }));
    act(&mut state, 0, rift(17, West));
    let sites: Vec<_> = state.sites.iter().flatten().map(|site| (site.sq, site.card, site.controller)).collect();
    let valley = card("Valley");
    assert_eq!(sites, [(2, valley, 0), (16, valley, 1), (17, card("Rift Valley"), 0), (18, valley, 1)]);
}

/// FAQ, Rift Valley, on having no sites after Roots of Yggdrasil destroyed everything: "Since it's not the first turn of the
/// game, you aren't forced to play under yourself."
#[test]
fn without_sites_after_the_first_turn_it_can_pull_apart_rubble() {
    let mut state = realm();
    void(&mut state, &[9]);
    site(&mut state, 12, 0, "Roots of Yggdrasil");
    let ally = put(&mut state, "Bosk Troll", 0, at(12, Surface));
    cast_magic(&mut state, "Raze", Some(12), Some(ally));
    assert!(state.sites.iter().flatten().all(|site| site.is_rubble));
    hold(&mut state, 0, "Rift Valley");
    assert!(offers(&state, 0).contains(&Action::AvatarPlaySite { hand_idx: 0, sq: 2 }), "under the Avatar");
    let mut opening = state.clone();
    opening.turn = 1;
    assert!(!offers(&opening, 0).contains(&rift(7, East)), "the first site of the game goes under the Avatar");

    act(&mut state, 0, rift(7, East));
    assert_eq!(state.sites[7].unwrap().card, card("Rift Valley"));
    for sq in [6, 8, 9] { assert!(state.sites[sq].unwrap().is_rubble, "{sq}"); }
}

/// FAQ, Rift Valley and Smokestacks of Gnaak: "Rift Valley enters the realm using its ability, and only loses its ability
/// once it's in the realm"
#[test]
fn it_can_pull_apart_sites_next_to_smokestacks() {
    let mut state = sparse(&[(2, 0), (6, 0), (7, 0), (12, 1)]);
    site(&mut state, 12, 1, "Smokestacks of Gnaak");
    act(&mut state, 0, rift(7, East));
    assert_eq!(state.sites[7].unwrap().card, card("Rift Valley"));
    assert_eq!(state.sites[8].unwrap().card, card("Valley"));
    assert!(state.site_is_silenced(7));
}
