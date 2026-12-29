//! Project Curiosa draws and site plays onto the Lean Collection trace.

use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::observation::observe;
use sorcery_engine::effects::NoopRegistry;
use sorcery_engine::engine::{Action, DeckSpec, apply_action_without_hooks, create_game_in_format, Activation};
use sorcery_engine::grid::{Region, sq_of};
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};
use std::fmt::Write;

const CARDS: [(char, &str); 5] = [
    ('a', "Harbinger"),
    ('v', "Valley"),
    ('t', "Icicle Dome"),
    ('w', "Toolbox"),
    ('x', "Zap!"),
];

fn card(name: &str) -> CardId {
    card_by_name(name).expect("trace card")
}

fn key(id: CardId) -> char {
    CARDS
        .iter()
        .find(|(_, name)| card(name) == id)
        .expect("known trace card")
        .0
}

fn id(letter: char) -> CardId {
    card(
        CARDS
            .iter()
            .find(|(c, _)| *c == letter)
            .expect("trace card key")
            .1,
    )
}

fn counts(state: &GameState) -> String {
    let opponent = observe(state, 1.try_into().unwrap(), &NoopRegistry);
    assert!(opponent.collection.is_empty() && opponent.visible_choices.is_empty());
    let seat = &opponent.players[0];
    assert!(seat.revealed_hand.is_empty());
    let backs = seat.revealed_hand_backs;
    format!(
        "{},{},{},{},{}",
        seat.hand_count, seat.collection_count, backs.avatar, backs.site, backs.spell
    )
}

fn trace(draws: &str, played: &str) -> String {
    let deck = || DeckSpec {
        avatar: card("Avatar of Earth"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    };
    let mut state = create_game_in_format([deck(), deck()], 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    state.players[0].collection = draws.chars().rev().map(id).collect();
    let avatar = state.players[0].avatar_unit_id;
    let home = sq_of(2, 0);
    let target = sq_of(3, 0);
    state.sites[home as usize] = Some(Site::played(card("Valley"), 0, home));
    let mut result = counts(&state);
    for chosen in draws.chars() {
        let source_id = state.alloc_id();
        state.artifacts.push(Artifact {
            id: source_id,
            card: card("Erik's Curiosa"),
            owner: 0,
            controller: 0,
            sq: home,
            region: Region::Surface,
            carried_by: Some(avatar),
            tapped: false,
            facing: 0,
        });
        apply_action_without_hooks(
            &mut state,
            0,
            Action::ActivateAbility {
                source_id,
                ability: Activation::Printed { slot: 0, target_sq: None, target_unit: None },
            },
        )
        .unwrap();
        result.push(' ');
        result.push_str(&counts(&state));
        let choices: String = observe(&state, 0.try_into().unwrap(), &NoopRegistry)
            .visible_choices
            .into_iter()
            .map(|choice| match choice {
                Action::DrawFromCollection { card } => key(card),
                _ => panic!("expected a Collection draw choice"),
            })
            .collect();
        result.push(' ');
        result.push_str(&choices);
        apply_action_without_hooks(
            &mut state,
            0,
            Action::DrawFromCollection { card: id(chosen) },
        )
        .unwrap();
        result.push(' ');
        result.push_str(&counts(&state));
    }
    if let Some(letter) = played.chars().next() {
        let hand_idx = state.players[0]
            .hand
            .iter()
            .position(|&card| card == id(letter))
            .unwrap();
        apply_action_without_hooks(
            &mut state,
            0,
            Action::AvatarPlaySite {
                hand_idx: hand_idx.try_into().unwrap(),
                sq: target,
            },
        )
        .unwrap();
        assert_eq!(
            state.sites[target as usize].unwrap().face_down.is_some(),
            letter == 't'
        );
        result.push(' ');
        result.push_str(&counts(&state));
    }
    result
}

pub fn run(input: &str) -> String {
    let mut out = String::new();
    for line in input.lines() {
        let (draws, play) = line.split_once('/').expect("draws/play");
        writeln!(out, "{line} {}", trace(draws, play)).unwrap();
    }
    out
}
