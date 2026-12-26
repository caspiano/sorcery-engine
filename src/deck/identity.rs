//! Registration identity includes pre-game choices and excludes runtime copy serials.
use crate::{cards::CardId, engine::DeckSpec, generated_cards::CARDS, grid::GRID_W};
use std::fmt;

/// One registered definition and mark, scoped to the current catalogue.
/// Display a validated card to obtain the spelling accepted by [crate::cards::card_by_name].
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct RegisteredCard(u16, u8);

impl CardId {
    /// Key for comparing registered copies. Ordinary CardId equality ignores marks.
    pub fn registered(self) -> RegisteredCard {
        RegisteredCard(self.0, self.2)
    }
}

impl fmt::Display for RegisteredCard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some(def) = CARDS.get(usize::from(self.0)) else {
            return write!(f, "Unknown card ID {}", self.0);
        };
        f.write_str(def.name)?;
        if let Some(square) = self.1.checked_sub(1) {
            let column = char::from(b'A' + square % GRID_W as u8);
            write!(f, " [X={column}{}]", square / GRID_W as u8 + 1)?;
        }
        Ok(())
    }
}

/// Order-independent multiset identity for a registered deck within one build.
/// Keep the original ordered DeckSpec for shuffling and replay.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DeckKey {
    avatar: RegisteredCard,
    atlas_len: usize,
    spellbook_len: usize,
    cards: Vec<RegisteredCard>,
}

impl DeckSpec {
    /// Compare lists including Collection and marks, ignoring order within each pile.
    pub fn registration_key(&self) -> DeckKey {
        let mut cards =
            Vec::with_capacity(self.atlas.len() + self.spellbook.len() + self.collection.len());
        for pile in [&self.atlas, &self.spellbook, &self.collection] {
            let start = cards.len();
            cards.extend(pile.iter().map(|card| card.registered()));
            cards[start..].sort_unstable();
        }
        DeckKey {
            avatar: self.avatar.registered(),
            atlas_len: self.atlas.len(),
            spellbook_len: self.spellbook.len(),
            cards,
        }
    }
}
