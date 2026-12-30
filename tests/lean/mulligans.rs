// SPDX-License-Identifier: MPL-2.0
use sorcery_engine::{
    StaticScriptRegistry,
    cards::{CardId, card_by_name},
    ecs::observation::{observe, observe_for_policy},
    ecs::{observation::Observation, world::Player},
    engine::{Action, DeckSpec, create_game_with_first},
    state::GameState,
};
use std::fmt::Write;

pub fn run(input: &str) -> String {
    let mut out = String::new();
    let id = |name| card_by_name(name).unwrap();
    let cards = [
        "Valley",
        "Stream",
        "Pond",
        "Drowned",
        "Sea Witch",
        "Lilith",
        "Polar Bears",
        "Bog",
        "Deep Sea",
        "Blessed Well",
        "Bone Spear",
        "Swap",
        "Thieving Magpie",
    ]
    .map(id);
    let deck = |avatar| DeckSpec {
        avatar: id(avatar),
        atlas: vec![cards[0]; 10],
        spellbook: vec![cards[3]; 12],
        collection: vec![],
    };
    let base = create_game_with_first(
        [
            deck("Sorcerer"),
            DeckSpec {
                atlas: vec![],
                ..deck("Magician")
            },
        ],
        17,
        0,
    );
    let registry = StaticScriptRegistry::build();
    type Projection = fn(&GameState, Player, &StaticScriptRegistry) -> Observation;
    for line in input.lines() {
        let nums: Vec<usize> = line
            .split_whitespace()
            .map(|s| s.parse().unwrap())
            .collect();
        let [n, a, b, ref picks @ ..] = nums[..] else {
            panic!("invalid opening")
        };
        let seat = n - 6;
        let mut game = base.clone();
        let p = &mut game.players[seat];
        assert_eq!(p.hand.len(), n);
        p.hand.copy_from_slice(&cards[..n]);
        p.atlas = cards[7..7 + a].iter().rev().copied().collect();
        p.spellbook = cards[10..10 + b].iter().rev().copied().collect();
        let mut indices = [0; 3];
        for (dst, i) in indices.iter_mut().zip(picks) {
            *dst = *i as u8;
        }
        let action = if picks.is_empty() {
            Action::KeepHand
        } else {
            Action::Mulligan {
                count: picks.len() as u8,
                indices,
            }
        };
        assert!(game.actions(Player::try_from(seat as u8).unwrap()).contains(&action));
        // Rotate hidden identities within each card back, keeping public counts fixed.
        let mut alternate = game.clone();
        let other = &mut alternate.players[seat];
        other.hand[..3].rotate_left(1);
        other.hand[3..].rotate_left(1);
        other.atlas.reverse();
        other.spellbook.reverse();
        let viewer = (1 - seat as u8).try_into().unwrap();
        let owner = (seat as u8).try_into().unwrap();
        let compare = |left: &GameState, right: &GameState| {
            assert_ne!(left.players[seat].hand, right.players[seat].hand);
            assert_eq!(left.actions(Player::try_from(1 - seat as u8).unwrap()), right.actions(Player::try_from(1 - seat as u8).unwrap()));
            let projections: [Projection; 2] = [observe, observe_for_policy];
            for project in projections {
                assert_eq!(
                    project(left, viewer, &registry),
                    project(right, viewer, &registry)
                );
                for state in [left, right] {
                    assert_eq!(
                        project(state, owner, &registry).hand,
                        state.players[seat].hand
                    );
                }
            }
        };
        compare(&game, &alternate);
        for state in [&mut game, &mut alternate] {
            state.apply(Player::try_from(seat as u8).unwrap(), action).unwrap();
            assert!(state.actions(Player::try_from(seat as u8).unwrap()).is_empty());
        }
        compare(&game, &alternate);
        let p = &game.players[seat];
        let label = |c: &CardId| cards.iter().position(|x| x == c).unwrap();
        writeln!(
            out,
            "{:?} {:?} {:?}",
            p.hand.iter().map(label).collect::<Vec<_>>(),
            p.atlas.iter().rev().map(label).collect::<Vec<_>>(),
            p.spellbook.iter().rev().map(label).collect::<Vec<_>>()
        )
        .unwrap();

        for state in [&mut game, &mut alternate] {
            state.apply(Player::try_from(1 - seat as u8).unwrap(), Action::KeepHand).unwrap();
            assert_eq!(state.turn, 1);
        }
        compare(&game, &alternate);
    }
    out
}
