//! Official FAQs for Cloud City, shared with The Rack.
use crate::support::*;
use sorcery_engine::ecs::geometry::{locations, occupied_squares};
use sorcery_engine::engine::{PullApartSource, SiteTarget};
use sorcery_engine::grid::CardinalDirection;

/// Player 1's Avatar starts on `from`. Player 0's Troll strikes it with The Rack, and stretches it to `to`.
fn stretched(mut state: GameState, from: u8, to: u8) -> GameState {
    let victim = avatar(&state, 1);
    unit_mut(&mut state, victim).sq = from;
    let attacker_id = put(&mut state, "Bosk Troll", 0, at(from, Surface));
    artifact(&mut state, "The Rack", 0, at(from, Surface), Some(attacker_id));
    act(&mut state, 0, Action::AttackUnit { attacker_id, target_id: victim });
    act(&mut state, 0, Action::ChooseEntityAt { entity_id: victim, at: at(to, Surface) });
    assert_eq!(occupied_squares(unit(&state, victim)), 1 << from | 1 << to);
    state
}

/// Player 1's Avatar is stretched from `from` to `to`, and Cloud City flies from 6 to 1.
fn city_has_flown(from: u8, to: u8) -> GameState {
    let mut state = realm();
    site(&mut state, 6, 0, "Cloud City");
    void(&mut state, &[1]);
    let mut state = stretched(state, from, to);
    let soldier = put(&mut state, "Foot Soldier", 1, at(6, Surface));
    act(&mut state, 0, Action::ActivateSite { sq: 6, target: SiteTarget::Destination(1) });
    assert_eq!(unit(&state, soldier).sq, 1, "a unit of normal size flies along");
    state
}

fn places(state: &GameState) -> Vec<Loc> {
    let mut places: Vec<_> = locations(state, unit(state, avatar(state, 1))).collect();
    places.sort_by_key(|place| place.sq);
    places
}

/// FAQ, Cloud City and The Rack: "As the avatar is now oversized, it will not be moved." "the avatar will now be occupying
/// that void square."
#[test]
fn a_stretched_avatar_stays_behind_and_occupies_the_void() {
    for (from, to) in [(7, 6), (6, 7)] {
        assert_eq!(places(&city_has_flown(from, to)), [at(6, Void), at(7, Surface)], "stretched from {from}");
    }
}

/// FAQ, Cloud City and The Rack: "See ((mandatory actions)) for what happens if your avatar is in the void." There the
/// Codex says "you may and must use their ability to play a site under them".
#[test]
fn a_stretched_avatar_must_play_a_site_in_the_void_it_occupies() {
    for (from, to) in [(7, 6), (6, 7)] {
        let mut state = city_has_flown(from, to);
        pass_turn(&mut state);
        hold(&mut state, 1, "Valley");
        let under = Action::AvatarPlaySite { hand_idx: 0, sq: 6 };
        assert_eq!(offers(&state, 1), [under], "stretched from {from}");
        act(&mut state, 1, under);
        assert_eq!(places(&state), [at(6, Surface), at(7, Surface)]);
    }
}

/// FAQ, Cloud City and The Rack: "another site will be left in its place (e.g. [[Rift Valley]]). In these situations, the
/// avatar will end up occupying the surface of the new site."
#[test]
fn a_stretched_avatar_ends_up_on_the_rift_valley() {
    for (from, to) in [(7, 6), (6, 7)] {
        let mut state = realm();
        void(&mut state, &[9]);
        let mut state = stretched(state, from, to);
        let soldier = put(&mut state, "Foot Soldier", 1, at(7, Surface));
        hold(&mut state, 0, "Rift Valley");
        let source = PullApartSource::Site { hand_idx: Some(0), copy_from: None };
        act(&mut state, 0, Action::PullApart { source, sq: 7, direction: CardinalDirection::East });
        assert_eq!(state.sites[7].unwrap().card, card("Rift Valley"));
        assert_eq!(unit(&state, soldier).sq, 8);
        assert_eq!(places(&state), [at(6, Surface), at(7, Surface)]);
    }
}

/// FAQ, Cloud City and The Rack: "the avatar does not "enter" the new location that it is occupying."
#[test]
fn a_stretched_avatar_does_not_enter_the_site_that_moves_under_it() {
    for (from, to) in [(7, 6), (6, 7)] {
        let mut state = realm();
        site(&mut state, 5, 0, "Vaults of Zul");
        let mut state = stretched(state, from, to);
        cast_minion(&mut state, "Atlas Wanderers", at(6, Surface));
        act(&mut state, 0, Action::ChooseSiteGenesisTarget { source_sq: 6, target_sq: 5 });
        assert_eq!(state.sites[6].unwrap().card, card("Vaults of Zul"));
        assert_eq!(places(&state), [at(6, Surface), at(7, Surface)]);
        assert!(!state.sites[6].unwrap().vault_claimed && state.players[1].hand.is_empty());

        // Walking in does enter: the first Avatar to stop at the Vaults draws three cards.
        let own = avatar(&state, 0);
        unit_mut(&mut state, own).sq = 11;
        act(&mut state, 0, Action::MoveUnit { unit_id: own, dest: at(6, Surface) });
        act(&mut state, 0, Action::DeclareDrawSplit { sites: 3 });
        assert!(state.sites[6].unwrap().vault_claimed);
    }
}
