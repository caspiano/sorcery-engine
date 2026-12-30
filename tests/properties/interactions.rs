//! Every dependency reported by the card compiler gets boards in the
//! property suite, even when its cards rarely appear together by chance.
use crate::RULES;
use crate::table::{Piece, Scenario, offers, piece, settle};
use sorcery_engine::cards::CardType;
use sorcery_engine::engine::Action;

fn source(effect: &str) -> &str {
    effect.split_once('#').expect("effect with a card name").0
}

/// Put dependants beside a weak Mortal and an Undead. Artifacts get a
/// bearer and one-shot cards enter through an offered cast.
fn board(cards: &[(&str, u8)], active: u8) -> Scenario {
    let mut game = Scenario::plain(vec![piece("Foot Soldier", 0, 7), piece("Skeleton", 1, 7)]);
    game.active = active;
    for &(name, owner) in cards {
        let item = piece(name, owner, 7);
        match item.card.def().card_type {
            CardType::Avatar => game.avatars[owner as usize] = item.card,
            CardType::Magic | CardType::Aura => {
                // The base realm supplies two Water. Mesmerism needs four.
                if item.card.def().thresholds.water > 2 {
                    let sites = if owner == 0 { [0, 4] } else { [19, 15] };
                    game.pieces
                        .extend(sites.map(|sq| piece("Stream", owner, sq)));
                }
                game.hands[owner as usize].push(item.card);
            }
            CardType::Minion if matches!(name, "Bodach Bogeyman" | "Hyperparasite") => {
                game.pieces.push(item);
                game.pieces.push(Piece {
                    carried: true,
                    ..piece("Foot Soldier", 1 - owner, 7)
                });
            }
            CardType::Artifact if !item.card.def().is_monument => {
                game.pieces.push(piece("Foot Soldier", owner, 7));
                game.pieces.push(Piece {
                    carried: true,
                    ..item
                });
            }
            _ => game.pieces.push(item),
        }
    }
    if !game.hands[active as usize].is_empty() {
        let mut state = game.build();
        settle(&mut state);
        let actions = offers(&state, active);
        // Prefer a captive so that changing sides can also change disability.
        let index = actions
            .iter()
            .enumerate()
            .filter_map(|(index, a)| match a {
                Action::CastAura { anchor_sq: 6, .. } => Some((true, index)),
                Action::CastMagic {
                    target_unit: Some(id),
                    ..
                } => {
                    let target = &state.units[state.unit_index(*id)?];
                    (target.controller != active).then_some((target.carried_by.is_some(), index))
                }
                _ => None,
            })
            .max()
            .unwrap_or_else(|| panic!("missing cast on {}", game.describe()))
            .1;
        game.choices.push(index.try_into().unwrap());
    }
    game
}

#[test]
fn every_layer_dependency_runs_through_the_game_properties() {
    let report = include_str!("../../verification/fixtures/layer-order.txt");
    assert!(!report.is_empty());
    std::thread::scope(|scope| {
        for row in report.lines() {
            scope.spawn(move || check_row(row));
        }
    });
}

fn check_row(row: &str) {
    let fields: Vec<_> = row.split('\t').collect();
    let [_, later, _, _, earlier, _, _, dependency] = fields[..] else {
        panic!("invalid layer report row {row}")
    };
    for owner in [0, 1] {
        let mut cards = vec![(source(later), 0), (source(earlier), owner)];
        if let Some(via) = dependency.strip_prefix("via ") {
            cards.push((source(via), 0));
        }
        for reverse in [false, true] {
            if reverse {
                cards.reverse();
            }
            for active in [0, 1] {
                let mut game = board(&cards, active);
                game.order = 1 + u64::from(active) + 2 * u64::from(owner) + 4 * u64::from(reverse);
                game.choices.extend([17, 37, 101]);
                for (name, rule) in RULES {
                    rule(&game).unwrap_or_else(|error| {
                        panic!("{row}\n{name}: {error}\n{}", game.describe())
                    });
                }
            }
        }
    }
}
