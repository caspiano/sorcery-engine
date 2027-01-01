//! Deck construction, registration and incremental copy checks.
//! Use [DeckSpec::validate](crate::engine::DeckSpec::validate) for complete piles
//! or [validate_entries] for a counted list.
#![deny(missing_docs)]

mod identity;
mod validation;
pub use identity::{DeckKey, RegisteredCard};
pub use validation::{DeckEntry, DeckViolation, DeckZone, validate_entries};

use crate::cards::{CardDef, CardId, CardType, Rarity};
use crate::generated_rule_permissions::{MapBonus, borrowing::Borrow};
use crate::state::GameFormat;

// The Imposter FAQ counts each Avatar as Unique in the Collection.
// Its printed rarity still applies to effects during play.
fn registration_rarity(card: &CardDef) -> Rarity {
    if card.card_type == CardType::Avatar {
        Rarity::Unique
    } else {
        card.rarity
    }
}

/// One definition's multiplicities across registered zones.
#[derive(Clone, Copy, Default, Debug)]
pub struct Copies {
    /// Copies in the spellbook.
    pub spellbook: usize,
    /// Copies in the atlas.
    pub atlas: usize,
    /// Copies in the Collection.
    pub collection: usize,
}

/// Independent checks permit reporting more than one violation per card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyRule {
    /// Combined rarity limit after spellbook exemptions.
    Rarity,
    /// Duplicator's main piles.
    Pair,
    /// Duplicator's separate Collection allowance.
    Collection,
    /// Pathfinder's additional restriction on sites.
    Atlas,
}

impl CopyRule {
    /// All copy limits in diagnostic order.
    pub const ALL: [Self; 4] = [Self::Rarity, Self::Pair, Self::Collection, Self::Atlas];
}

/// An applicable upper bound. A partial pair may still be edited.
#[derive(Clone, Copy, Debug)]
pub struct CopyCheck {
    /// Number of copies subject to this rule.
    pub count: usize,
    /// Largest permitted count.
    pub limit: usize,
}
impl CopyCheck {
    /// Zero for a legal count. Compare old and new excess when editing an invalid draft.
    pub fn excess(self) -> usize {
        self.count.saturating_sub(self.limit)
    }
}

/// Construction policies for a draft, including drafts without an avatar.
#[derive(Clone, Copy, Debug, Default)]
pub struct DeckRules {
    format: GameFormat,
    /// Whether sites belong in the spellbook instead of an atlas.
    pub sites_in_spellbook: bool,
    /// Whether main piles require pairs of Unique cards.
    pub pairs_of_uniques: bool,
    /// Whether the same site may occur only once in the atlas.
    pub unique_atlas: bool,
    /// Whether distinct document marks have separate allowances.
    pub distinct_marks: bool,
}

impl DeckRules {
    /// Constructed rules. None selects ordinary limits for an unfinished draft.
    pub fn constructed(avatar: Option<CardId>) -> Self {
        let Some(id) = avatar.filter(|id| (id.0 as usize) < crate::generated_cards::CARDS.len())
        else {
            return Self::default();
        };
        Self {
            format: GameFormat::Constructed,
            sites_in_spellbook: id.uses_spellbook_for_sites(),
            pairs_of_uniques: id.requires_unique_pairs(),
            unique_atlas: id.requires_unique_atlas(),
            distinct_marks: matches!(
                id.map_bonus(),
                Some(MapBonus::MarkedDocuments { distinct: true, .. })
            ),
        }
    }
    /// The repository's Limited profile uses pool availability instead of rarity caps.
    pub fn limited() -> Self {
        Self {
            format: GameFormat::Limited,
            ..Self::default()
        }
    }
    /// Minimum spellbook size in the selected profile.
    pub fn spellbook_min(self) -> usize {
        if self.format == GameFormat::Limited {
            24
        } else {
            60
        }
    }
    /// Minimum atlas size. Zero means the atlas must be empty.
    pub fn atlas_min(self) -> usize {
        if self.sites_in_spellbook {
            0
        } else if self.format == GameFormat::Limited {
            12
        } else {
            30
        }
    }
    /// Maximum number of registered Collection cards, where applicable.
    pub fn collection_max(self) -> Option<usize> {
        (self.format == GameFormat::Constructed).then_some(10)
    }
    /// Whether the definition belongs in this avatar's spellbook.
    pub fn allows_spell(self, card: CardId) -> bool {
        !card.def().is_token
            && match card.def().card_type {
                CardType::Avatar => false,
                CardType::Site => self.sites_in_spellbook,
                _ => true,
            }
    }
    /// Registration allowance by rarity. Avatars count as Unique in the Collection.
    pub fn rarity_limit(card: CardId) -> usize {
        match registration_rarity(card.def()) {
            Rarity::Ordinary => 4,
            Rarity::Exceptional => 3,
            Rarity::Elite => 2,
            Rarity::Unique => 1,
        }
    }
    /// Whether setup needs a Dragon chosen outside the registered piles.
    pub fn requires_set_aside_dragon(avatar: CardId) -> bool {
        matches!(
            avatar.borrowing(),
            Some(Borrow::SetAsideDragon { .. })
        )
    }
    /// Check the public card selected alongside a deck, outside its copy limits.
    /// A reference is mandatory only when the avatar declares one.
    pub fn validate_reference(avatar: CardId, reference: Option<CardId>) -> Result<(), &'static str> {
        use crate::generated_cards::{CARDS, DRAGON_MINION_TYPE, MINION_TYPES};
        // CardId equality intentionally ignores both runtime serials and pre-game marks.
        let plain = |card: CardId| card.1 == 0 && card.2 == 0;
        if !plain(avatar)
            || !CARDS.get(avatar.0 as usize).is_some_and(|c| c.card_type == CardType::Avatar && !c.is_token)
        {
            return Err("invalid avatar");
        }
        let Some(Borrow::SetAsideDragon { unique, .. }) = avatar.borrowing() else {
            return if reference.is_none() { Ok(()) } else { Err("avatar takes no reference card") };
        };
        let reference = reference.ok_or("missing set-aside Dragon")?;
        let id = usize::from(reference.0);
        let card = CARDS.get(id).ok_or("unknown reference card")?;
        if !plain(reference) {
            return Err("references cannot carry marks or runtime serials");
        }
        if card.cast_type() != CardType::Minion || card.is_token || MINION_TYPES[id] & DRAGON_MINION_TYPE == 0 {
            return Err("expected a Dragon minion");
        }
        if unique && card.rarity != Rarity::Unique {
            return Err("expected a Unique Dragon");
        }
        Ok(())
    }

    /// The exemption applies only to copies in the spellbook.
    pub fn unlimited_spell(card: CardId) -> bool {
        card.unlimited_spellbook_copies()
    }
    /// A final draft requires the second copy even though edits may add one at a time.
    pub fn incomplete_pair(self, card: CardId, n: Copies) -> bool {
        self.pairs_of_uniques
            && card.def().rarity == Rarity::Unique
            && n.spellbook.saturating_add(n.atlas) == 1
    }
    /// Evaluate a copy rule, returning None when it does not apply.
    pub fn check(self, card: CardId, n: Copies, rule: CopyRule) -> Option<CopyCheck> {
        if (self.format == GameFormat::Limited
            && matches!(rule, CopyRule::Rarity | CopyRule::Collection))
            || (self.format == GameFormat::Casual && rule == CopyRule::Collection)
        {
            return None;
        }
        let main = n.spellbook.saturating_add(n.atlas);
        let collection = if self.format == GameFormat::Casual {
            0
        } else {
            n.collection
        };
        let unique = card.def().rarity == Rarity::Unique;
        let (count, limit) = match rule {
            CopyRule::Pair if self.pairs_of_uniques => (main, if unique { 2 } else { 0 }),
            CopyRule::Collection if self.pairs_of_uniques => (
                n.collection,
                if unique && main > 0 {
                    0
                } else {
                    Self::rarity_limit(card)
                },
            ),
            CopyRule::Rarity if !self.pairs_of_uniques => {
                let counted = if Self::unlimited_spell(card) {
                    n.atlas
                } else {
                    main
                };
                (counted.saturating_add(collection), Self::rarity_limit(card))
            }
            CopyRule::Atlas if self.unique_atlas => (n.atlas, 1),
            _ => return None,
        };
        Some(CopyCheck { count, limit })
    }
    /// Check all upper bounds while allowing an unfinished pair.
    pub fn within_limits(self, card: CardId, n: Copies) -> bool {
        CopyRule::ALL.into_iter().all(|rule| {
            self.check(card, n, rule)
                .is_none_or(|check| check.excess() == 0)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exceptions_respect_zone_and_avatar() {
        let id = |name| crate::cards::card_by_name(name).unwrap();
        assert!(DeckRules::requires_set_aside_dragon(id("Dragonlord")));
        assert!(!DeckRules::requires_set_aside_dragon(id("Sorcerer")));
        // An Automaton is an artifact that is a minion.
        DeckRules::validate_reference(id("Dragonlord"), Some(id("Kairos the Archivist"))).unwrap();
        let rules = DeckRules::constructed(Some(id("Magician")));
        assert!(rules.allows_spell(id("Valley")));
        assert_eq!(rules.atlas_min(), 0);
        let pack = Copies {
            spellbook: 60,
            ..Copies::default()
        };
        for name in ["Grey Wolves", "Relentless Crowd"] {
            assert!(rules.within_limits(id(name), pack));
            assert!(!rules.within_limits(
                id(name),
                Copies {
                    collection: 5,
                    ..pack
                }
            ));
        }
        assert!(!rules.within_limits(id("Bosk Troll"), pack));
        assert!(DeckRules::limited().within_limits(id("Bosk Troll"), pack));
        let pairs = DeckRules::constructed(Some(id("Duplicator")));
        assert!(!pairs.within_limits(id("Grey Wolves"), pack));
        let one = Copies {
            spellbook: 1,
            ..Copies::default()
        };
        assert!(pairs.incomplete_pair(id("Golden Dawn"), one));
        assert!(!pairs.within_limits(
            id("Golden Dawn"),
            Copies {
                collection: 1,
                ..one
            }
        ));
        assert!(
            !DeckRules::constructed(Some(id("Pathfinder"))).within_limits(
                id("Valley"),
                Copies {
                    atlas: 2,
                    ..Copies::default()
                }
            )
        );
    }
}
