// SPDX-License-Identifier: MPL-2.0
//! One authoritative game session. The caller authenticates the seat and
//! scopes each response to this match before calling submit.
use sorcery_engine::session::*;

fn keep(decision: &Decision) -> Choice {
    Choice::Visible(
        decision
            .observation()
            .visible_choices
            .iter()
            .position(|action| *action == Action::KeepHand)
            .unwrap(),
    )
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let id = |name| card_by_name(name).unwrap();
    let deck = DeckSpec {
        avatar: id("Magician"),
        atlas: vec![],
        spellbook: vec![id("Grey Wolves"); 60],
        collection: vec![],
    };
    let mut session = Session::new(GameConfig {
        references: [None; 2],
        decks: [deck.clone(), deck],
        seed: 17,
        first_player: Player::P0,
        format: GameFormat::Constructed,
        tournament: Default::default(),
    })?;
    let players = session.pending_players().collect::<Vec<_>>();
    let first = session.decision(players[0]).unwrap();
    let delayed = session.decision(players[1]).unwrap();
    session.submit(players[0], &first, keep(&first))?;
    assert_eq!(
        session.submit(players[1], &delayed, keep(&delayed)),
        Err(SubmitError::Stale)
    );
    let current = session.decision(players[1]).unwrap();
    session.submit(players[1], &current, keep(&current))?;
    assert_eq!(session.revision(), 2);
    Ok(())
}
