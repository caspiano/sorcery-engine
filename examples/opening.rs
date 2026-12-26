// SPDX-License-Identifier: MPL-2.0
use sorcery_engine::{
    cards::card_by_name,
    engine::{Action, DeckSpec, create_game_with_first},
};

fn main() -> Result<(), &'static str> {
    let deck = DeckSpec {
        avatar: card_by_name("Sorcerer").unwrap(),
        atlas: vec![card_by_name("Valley").unwrap(); 10],
        spellbook: vec![card_by_name("Bosk Troll").unwrap(); 10],
        collection: vec![],
    };
    let mut game = create_game_with_first([deck.clone(), deck], 17, 0);
    // Opening choices are independent. Normal turn order starts after both.
    for player in [0, 1] {
        let offers = game.actions(player);
        assert!(offers.contains(&Action::KeepHand));
        game.apply(player, Action::KeepHand)?;
    }
    let next = game.action_player();
    let choices = game.actions(next);
    assert!(!choices.is_empty());
    println!(
        "Both players kept. Legal actions for player {next} = {}",
        choices.len()
    );
    Ok(())
}
