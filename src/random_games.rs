//! Games between random legal decks, for tests that need to see the whole state.
use crate::cards::CardType;
use crate::generated_cards::CARDS;
use crate::prelude::*;
use crate::state::GameState;

pub(crate) struct Dice(u64);

impl Dice {
    pub(crate) fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub(crate) fn roll(&mut self, sides: usize) -> usize {
        self.0 = self.0.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(0x1405_7b7e_f767_814f);
        (self.0 >> 33) as usize % sides
    }

    /// One copy of each card keeps to every rarity limit.
    fn deck(&mut self) -> DeckSpec {
        let mut draw = |count: usize, keep: fn(CardType) -> bool| -> Vec<&'static str> {
            let mut pool: Vec<_> = CARDS.iter().filter(|card| !card.is_token && keep(card.card_type)).collect();
            (0..count).map(|_| pool.swap_remove(self.roll(pool.len())).name).collect()
        };
        let avatar = draw(1, |kind| kind == CardType::Avatar)[0];
        let spells = draw(60, |kind| !matches!(kind, CardType::Avatar | CardType::Site));
        let sites = draw(30, |kind| kind == CardType::Site);
        let deck = spells.into_iter().fold(DeckSpec::new(avatar).unwrap(), |deck, name| deck.spellbook(1, name).unwrap());
        sites.into_iter().fold(deck, |deck, name| deck.atlas(1, name).unwrap())
    }
}

/// Play a game with random choices. Before each choice, `look` sees the state and what is offered.
/// `GAMES` sets how many games a test plays.
pub(crate) fn play(default: u32, mut look: impl FnMut(u32, &mut GameState, &[Action], &mut Dice)) {
    let number = |name: &str, or: u32| std::env::var(name).map_or(or, |number| number.parse().unwrap());
    for seed in number("FROM", 1)..=number("GAMES", default) {
        let mut dice = Dice(u64::from(seed));
        // A few Avatars can't use such a deck.
        let Ok(mut game) = GameConfig::new([dice.deck(), dice.deck()]).seed(seed).deal() else { continue };
        for _ in 0..1_500 {
            if game.phase == Phase::Over {
                break;
            }
            let (player, offered) = {
                let decision = game.pending_decisions().next().unwrap();
                (decision.player(), decision.actions().to_vec())
            };
            look(seed, &mut game, &offered, &mut dice);
            game.apply(player, offered[dice.roll(offered.len())]).unwrap();
        }
    }
}
