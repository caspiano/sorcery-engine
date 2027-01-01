//! Official FAQs for Trade Encampment.
use crate::support::*;
use sorcery_engine::session::{EventKind, Player, Session};

/// FAQ, Trade Encampment: "Do I have to reveal the traded artifacts?" "Yes, you must reveal them to ensure it is a fair trade."
#[test]
fn the_opponent_sees_both_traded_artifacts() {
    let mut state = realm();
    void(&mut state, &[14]);
    state.players[0].hand = ["Trade Encampment", "Scarecrow"].map(card).to_vec();
    state.players[0].collection = ["Just a Rock", "Wiccan Tools"].map(card).to_vec();
    let mut session = Session::from_study_state(state);
    let mut seen = vec![];
    for action in [
        Action::AvatarPlaySite { hand_idx: 0, sq: 14 },
        Action::ChooseCard { card: Some(card("Scarecrow")) },
        Action::ChooseCard { card: Some(card("Wiccan Tools")) },
    ] {
        session.play(Player::P0, action).unwrap();
        let view = session.observe(Player::P1);
        seen.extend(view.players[0].revealed_hand.iter().chain(&view.revealed_spells).copied());
        seen.extend(session.last_events(Player::P1).into_iter().filter_map(|event| match event.kind {
            EventKind::ZoneMove { card, .. } => card,
            _ => None,
        }));
    }
    let player = &session.state().players[0];
    assert_eq!((player.hand.as_slice(), player.collection.as_slice()), (&[card("Wiccan Tools")][..], &["Just a Rock", "Scarecrow"].map(card)[..]));
    assert!(!seen.contains(&card("Just a Rock")), "it was not traded");
    for name in ["Wiccan Tools", "Scarecrow"] { assert!(seen.contains(&card(name)), "the opponent never sees {name}"); }
}
