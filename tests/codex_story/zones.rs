//! Codex, Zone. Compare only detached viewer observations. A trusted
//! GameState includes information that is not available to either seat.
use super::*;
use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::ecs::observation::{Observation, observe};
use sorcery_engine::session::{Placement, Zone};

pub(super) fn see(state: &GameState, seat: u8) -> Observation {
    observe(
        state,
        seat.try_into().unwrap(),
        &StaticScriptRegistry::build(),
    )
}

#[test]
fn each_seat_sees_the_realm_cemeteries_and_counts_but_only_their_own_private_cards() {
    let mut state = realm();
    let troll = veteran(&mut state, "Bosk Troll", 1, 7);
    for (i, player) in state.players.iter_mut().enumerate() {
        player.hand = vec![card("Zap!"); i + 2];
        player.collection = vec![card("White Knight"); i + 1];
        player
            .cemetery
            .extend([card("Plumed Pegasus"), card("Blink")]);
        player.atlas.truncate(i + 3);
        player.spellbook.truncate(i + 5);
    }
    for seat in 0..2 {
        let viewer = usize::from(seat);
        let view = see(&state, seat);
        assert!(
            view.units
                .iter()
                .any(|u| u.id == troll && u.card == card("Bosk Troll"))
        );
        assert_eq!(view.hand, state.players[viewer].hand);
        assert_eq!(view.collection, state.players[viewer].collection);
        for (i, player) in view.players.iter().enumerate() {
            assert_eq!(player.hand_count, i + 2);
            assert_eq!(player.collection_count, i + 1);
            assert_eq!(player.atlas_count, i + 3);
            assert_eq!(player.spellbook_count, i + 5);
            assert_eq!(player.cemetery, state.players[i].cemetery.as_slice());
        }
        let mut hidden = state.clone();
        hidden.players[1 - viewer].hand[0] = card("Blink");
        hidden.players[1 - viewer].collection[0] = card("Brown Bears");
        for player in &mut hidden.players {
            player.spellbook.fill(card("Displace"));
            player.atlas.fill(card("Pond"));
        }
        assert_eq!(see(&hidden, seat), view);
    }
}

#[test]
fn both_players_can_review_banished_cards_after_the_banishment_event() {
    for zone in [
        Zone::Realm(Placement::Square(7)),
        Zone::Cemetery,
        Zone::Banished,
    ] {
        assert!(zone.is_public());
    }
    for zone in [Zone::Hand, Zone::Collection, Zone::Spellbook, Zone::Atlas] {
        assert!(!zone.is_public());
    }
    let mut state = realm();
    state.players[1].banished.push(card("Bosk Troll"));
    let mut other = state.clone();
    other.players[1].banished[0] = card("Brown Bears");
    for seat in 0..2 {
        let first = see(&state, seat);
        let second = see(&other, seat);
        assert_eq!(first.players[1].banished_count, 1);
        assert_eq!(first.players[1].banished, [card("Bosk Troll")]);
        assert_eq!(second.players[1].banished, [card("Brown Bears")]);
        assert!(
            first != second,
            "viewer {seat} sees only the banished count"
        );
    }
}
