//! Whole games between random legal decks, from the first draw to the last.
//!
//! The other properties set up a board and take a few actions. Interactions that need many turns
//! to come together only show here. Each game checks that:
//! - an offered action is accepted, and somebody can always act;
//! - nothing panics. Debug builds assert more after every action: each summoned minion has entered
//!   and each unit that is somewhere else has arrived there (`catalog::forced_travel`).
//!
//! `GAMES=5000 cargo test --release --config profile.release.debug-assertions=true --test full_games`
//! plays more of them.
use sorcery_engine::cards::CardType;
use sorcery_engine::generated_cards::CARDS;
use sorcery_engine::prelude::*;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

const ACTIONS: usize = 2_000;

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self.0.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(0x1405_7b7e_f767_814f);
        (self.0 >> 33) as usize % sides
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.roll(from.len())]
    }
}

/// One copy of each card keeps to every rarity limit.
fn deck(dice: &mut Dice) -> DeckSpec {
    let mut draw = |count: usize, keep: fn(CardType) -> bool| -> Vec<&'static str> {
        let mut pool: Vec<_> = CARDS.iter().filter(|card| !card.is_token && keep(card.card_type)).collect();
        (0..count).map(|_| pool.swap_remove(dice.roll(pool.len())).name).collect()
    };
    let avatar = draw(1, |kind| kind == CardType::Avatar)[0];
    let spells = draw(60, |kind| !matches!(kind, CardType::Avatar | CardType::Site));
    let sites = draw(30, |kind| kind == CardType::Site);
    let deck = spells.into_iter().fold(DeckSpec::new(avatar).unwrap(), |deck, name| deck.spellbook(1, name).unwrap());
    sites.into_iter().fold(deck, |deck, name| deck.atlas(1, name).unwrap())
}

/// Play one game. Casting comes first, so that the realm fills up.
fn play(seed: u32, said: &mut String) {
    let mut dice = Dice(u64::from(seed));
    // A few Avatars can't use such a deck. Duplicator needs pairs.
    let mut game = std::iter::repeat_with(|| GameConfig::new([deck(&mut dice), deck(&mut dice)]).seed(seed).deal())
        .take(100).find_map(Result::ok).expect("a legal pair of decks");
    for _ in 0..ACTIONS {
        if game.phase == Phase::Over {
            break;
        }
        let (player, offered) = {
            let decision = game.pending_decisions().next().expect("somebody can act");
            (decision.player(), decision.actions().to_vec())
        };
        let casts: Vec<_> = offered.iter().copied().filter(|action| {
            let name = format!("{action:?}");
            name.starts_with("Cast") || name.starts_with("AvatarPlay")
        }).collect();
        let action = if offered.contains(&Action::EndTurn) && dice.roll(5) == 0 {
            Action::EndTurn
        } else if !casts.is_empty() && dice.roll(3) != 0 {
            dice.pick(&casts)
        } else {
            dice.pick(&offered)
        };
        *said = format!("turn {}, {player:?}: {action:?}", game.turn);
        game.apply(player, action).unwrap_or_else(|error| panic!("an offered action was refused: {error}"));
    }
}

#[test]
fn random_legal_decks_play_out_by_the_rules() {
    let games = std::env::var("GAMES").map_or(96, |games| games.parse().expect("a number of games"));
    let next = AtomicU32::new(1);
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(4, usize::from).min(8) {
            scope.spawn(|| loop {
                let seed = next.fetch_add(1, Relaxed);
                if seed > games {
                    break;
                }
                let mut said = String::new();
                if catch_unwind(AssertUnwindSafe(|| play(seed, &mut said))).is_err() {
                    panic!("game {seed} broke a rule on {said}");
                }
            });
        }
    });
}
