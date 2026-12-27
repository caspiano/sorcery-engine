// SPDX-License-Identifier: MPL-2.0
use sorcery_engine::prelude::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let deck = DeckSpec {
        avatar: card_by_name("Magician").unwrap(),
        atlas: vec![],
        spellbook: vec![card_by_name("Grey Wolves").unwrap(); 60],
        collection: vec![],
    };
    let mut game = GameConfig {
        decks: [deck.clone(), deck],
        seed: 17,
        first_player: 0,
        references: [None; 2],
        format: GameFormat::Constructed,
    }
    .deal()?;
    while game.phase == Phase::Mulligan {
        let player = game.pending_decisions().next().unwrap().player();
        game.apply(player, Action::KeepHand)?;
    }
    for decision in game.pending_decisions() {
        println!(
            "Both players kept. Legal actions for player {} = {}",
            decision.player(),
            decision.actions().len()
        );
    }
    Ok(())
}
