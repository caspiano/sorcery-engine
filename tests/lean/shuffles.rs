// SPDX-License-Identifier: MPL-2.0
use sorcery_engine::{
    cards::card_by_name,
    engine::{DeckSpec, create_game_with_first},
};
use std::fmt::Write;

pub fn run(_: &str) -> String {
    let mut out = String::new();
    let deck = DeckSpec {
        avatar: card_by_name("Sorcerer").unwrap(),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    };
    let mut state = create_game_with_first([deck.clone(), deck], 1, 0);
    for seed in [0, 1, 17, 42, 0x80000000, 0xffffffff, 0x92d4860b] {
        state.seed = seed;
        for n in (0..17).chain([30, 60, 90, 101]) {
            let before = state.seed;
            let mut cards: Vec<_> = (0..n).collect();
            state.shuffle(&mut cards);
            writeln!(out, "{before} {cards:?} {}", state.seed).unwrap();
        }
    }
    out
}
