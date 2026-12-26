//! Registration checks operate on quantities. A client never needs to expand an imported count.
use super::{CopyRule, DeckRules};
use crate::{
    cards::{CardId, CardType},
    engine::DeckSpec,
    generated_cards::CARDS,
    state::GameFormat,
};
use std::{collections::BTreeMap, fmt};

/// A registered pile. Unresolved draft entries and maybeboards are outside the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeckZone {
    /// The single starting avatar.
    Avatar,
    /// Main spell pile.
    Spellbook,
    /// Main site pile.
    Atlas,
    /// Cards available from outside the main piles.
    Collection,
}

/// One row of a deck registration. Repeated rows are combined by definition and applicable mark.
#[derive(Clone, Copy, Debug)]
pub struct DeckEntry {
    /// Registered pile.
    pub zone: DeckZone,
    /// Catalogue identity with any pre-game mark.
    pub card: CardId,
    /// Number of physical cards. Must be positive.
    pub quantity: usize,
}

/// A registration error. Catalogue IDs in UnknownCard must not be dereferenced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeckViolation {
    /// A row had zero copies.
    ZeroQuantity(DeckZone, CardId),
    /// Unknown catalogue index.
    UnknownCard(DeckZone, u16),
    /// Tokens are never registered.
    Token(DeckZone, CardId),
    /// Wrong card type for its pile.
    WrongZone(DeckZone, CardId),
    /// An absent, invalid or unexpected pre-game mark.
    InvalidMark(DeckZone, CardId),
    /// A registered copy carries a serial allocated during a game.
    RuntimeSerial(DeckZone, CardId),
    /// The avatar count must be exactly one.
    AvatarCount(usize),
    /// Pile, observed count and minimum.
    TooFew(DeckZone, usize, usize),
    /// Pile, observed count and maximum.
    TooMany(DeckZone, usize, usize),
    /// Definition, applicable rule, observed count and allowance.
    Copies(CardId, CopyRule, usize, usize),
    /// A Unique in Duplicator's main piles lacks a partner.
    IncompletePair(CardId),
}

impl fmt::Display for DeckViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use DeckViolation::*;
        let name = |c: CardId| CARDS.get(c.0 as usize).map_or("Unknown card", |d| d.name);
        match *self {
            ZeroQuantity(z, c) => write!(f, "{} · Zero copies in {z:?}.", name(c)),
            UnknownCard(z, id) => write!(f, "Unknown card ID {id} in {z:?}."),
            Token(z, c) => write!(f, "{} · Token in {z:?}.", name(c)),
            WrongZone(z, c) => write!(f, "{} · Invalid card type in {z:?}.", name(c)),
            InvalidMark(_, c) => write!(f, "{} · Choose a valid X before setup.", name(c)),
            RuntimeSerial(z, c) => write!(f, "{} · Runtime card serial in {z:?}.", name(c)),
            AvatarCount(_) => write!(f, "Select one Avatar."),
            TooFew(z, n, min) => write!(f, "{z:?} needs {} more cards.", min.saturating_sub(n)),
            TooMany(DeckZone::Atlas, _, 0) => write!(f, "This Avatar uses an empty Atlas."),
            TooMany(z, n, max) => write!(f, "{z:?} allows at most {max} cards ({n} supplied)."),
            IncompletePair(c) => write!(f, "{} · requires a matching pair of Uniques.", name(c)),
            Copies(c, rule, n, max) => {
                write!(f, "{} · ", name(c))?;
                match rule {
                    CopyRule::Pair if max == 0 => {
                        write!(f, "Duplicator’s decks can only contain Uniques")?
                    }
                    CopyRule::Pair => write!(f, "Duplicator allows up to {max} in its decks")?,
                    CopyRule::Atlas => write!(f, "Pathfinder’s Atlas limit of {max}")?,
                    CopyRule::Collection if max == 0 => {
                        write!(f, "Duplicator already has this Unique in its decks")?
                    }
                    _ => {
                        if let Some(def) = CARDS.get(c.0 as usize) {
                            write!(f, "{:?} ", super::registration_rarity(def))?;
                        }
                        write!(f, "limit of {max}")?;
                    }
                }
                write!(f, " ({n} copies).")
            }
        }
    }
}
impl std::error::Error for DeckViolation {}

impl DeckRules {
    /// Apply the chosen format to the original avatar. Limited ignores ordinary rarity caps.
    pub fn for_format(format: GameFormat, avatar: Option<CardId>) -> Self {
        let mut rules = Self::constructed(avatar);
        rules.format = format;
        rules
    }
}

/// Validate a counted registration. Reports pile errors, then row errors in input order,
/// then copy errors in catalogue and mark order. Counts saturate instead of wrapping.
pub fn validate_entries(
    format: GameFormat,
    entries: &[DeckEntry],
) -> Result<(), Vec<DeckViolation>> {
    validate(format, entries.iter().copied())
}

const SERIAL_ERROR: &str = "Registered cards cannot carry runtime serials";
const MARK_ERROR: &str = "Mark each Map before setup using [X=A1] through [X=E4], excluding C";

impl DeckEntry {
    fn definition(self) -> Result<&'static crate::cards::CardDef, DeckViolation> {
        let def = CARDS
            .get(usize::from(self.card.0))
            .ok_or(DeckViolation::UnknownCard(self.zone, self.card.0))?;
        if def.is_token {
            return Err(DeckViolation::Token(self.zone, self.card));
        }
        if self.card.1 != 0 {
            return Err(DeckViolation::RuntimeSerial(self.zone, self.card));
        }
        Ok(def)
    }

    fn mark(self) -> Result<Option<u8>, DeckViolation> {
        let mark = self.card.marked_square();
        if mark.is_none() && (self.card.2 != 0 || self.card.marked_reward().is_some()) {
            return Err(DeckViolation::InvalidMark(self.zone, self.card));
        }
        Ok(mark)
    }
}

impl DeckSpec {
    fn entries(&self) -> impl Iterator<Item = DeckEntry> + Clone {
        use DeckZone::*;
        [
            (Avatar, std::slice::from_ref(&self.avatar)),
            (Spellbook, self.spellbook.as_slice()),
            (Atlas, self.atlas.as_slice()),
            (Collection, self.collection.as_slice()),
        ]
        .into_iter()
        .flat_map(|(zone, pile)| {
            pile.iter().map(move |&card| DeckEntry {
                zone,
                card,
                quantity: 1,
            })
        })
    }

    /// Structural checks for trusted fixtures. Format and copy rules belong to [Self::validate].
    pub fn validate_setup(&self) -> Result<(), &'static str> {
        for entry in self.entries() {
            entry.definition().map_err(|issue| match issue {
                DeckViolation::Token(..) => "Tokens cannot be included in a deck or Collection",
                DeckViolation::RuntimeSerial(..) => SERIAL_ERROR,
                _ => "Unknown deck card ID",
            })?;
            entry.mark().map_err(|_| MARK_ERROR)?;
        }
        Ok(())
    }

    /// Compatibility check for marks and Constructed copy limits on marked cards.
    /// For other formats use [Self::validate].
    pub fn validate_marks(&self) -> Result<(), &'static str> {
        if let Err(issues) = self.validate(GameFormat::Constructed) {
            for issue in issues {
                match issue {
                    DeckViolation::RuntimeSerial(..) => return Err(SERIAL_ERROR),
                    DeckViolation::InvalidMark(..) => return Err(MARK_ERROR),
                    DeckViolation::Copies(card, CopyRule::Rarity, ..)
                        if card.marked_reward().is_some() =>
                    {
                        return Err("Exceptional document exceeds its copy limit");
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    /// Validate an ordered registration without shuffling or mutation.
    pub fn validate(&self, format: GameFormat) -> Result<(), Vec<DeckViolation>> {
        validate(format, self.entries())
    }
}

fn validate(
    format: GameFormat,
    entries: impl Iterator<Item = DeckEntry> + Clone,
) -> Result<(), Vec<DeckViolation>> {
    use DeckViolation::*;
    use DeckZone::*;
    let mut errors = Vec::new();
    let mut sizes = [0usize; 4];
    let mut avatar = None;
    for DeckEntry {
        zone,
        card,
        quantity,
    } in entries.clone()
    {
        sizes[zone as usize] = sizes[zone as usize].saturating_add(quantity);
        if zone == Avatar
            && quantity > 0
            && CARDS
                .get(card.0 as usize)
                .is_some_and(|d| d.card_type == CardType::Avatar && !d.is_token)
        {
            avatar = Some(card);
        }
    }
    if sizes[Avatar as usize] != 1 {
        errors.push(AvatarCount(sizes[Avatar as usize]));
        avatar = None;
    }
    let rules = DeckRules::for_format(format, avatar);
    for (zone, min) in [
        (Spellbook, rules.spellbook_min()),
        (Atlas, rules.atlas_min()),
    ] {
        let n = sizes[zone as usize];
        if n < min {
            errors.push(TooFew(zone, n, min));
        }
        if min == 0 && n > 0 {
            errors.push(TooMany(zone, n, 0));
        }
    }
    if let Some(max) = rules
        .collection_max()
        .filter(|&max| sizes[Collection as usize] > max)
    {
        errors.push(TooMany(Collection, sizes[Collection as usize], max));
    }
    let mut counts = BTreeMap::new();
    for entry in entries {
        let DeckEntry {
            zone,
            card,
            quantity,
        } = entry;
        if quantity == 0 {
            errors.push(ZeroQuantity(zone, card));
            continue;
        }
        let def = match entry.definition() {
            Ok(def) => def,
            Err(issue) => {
                errors.push(issue);
                continue;
            }
        };
        let allowed = match zone {
            Avatar => def.card_type == CardType::Avatar,
            Spellbook => rules.allows_spell(card),
            Atlas => def.card_type == CardType::Site,
            Collection => true,
        };
        if !allowed {
            errors.push(WrongZone(zone, card));
            continue;
        }
        let mark = entry.mark().unwrap_or_else(|issue| {
            errors.push(issue);
            None
        });
        if zone == Avatar {
            continue;
        }
        let key = (card.0, if rules.distinct_marks { mark } else { None });
        let (_, n) = counts
            .entry(key)
            .or_insert_with(|| (card, super::Copies::default()));
        let value = match zone {
            Spellbook => &mut n.spellbook,
            Atlas => &mut n.atlas,
            Collection => &mut n.collection,
            Avatar => unreachable!(),
        };
        *value = value.saturating_add(quantity);
    }
    for (card, n) in counts.into_values() {
        if rules.incomplete_pair(card, n) {
            errors.push(IncompletePair(card));
        }
        for rule in CopyRule::ALL {
            if let Some(check) = rules.check(card, n, rule).filter(|v| v.excess() > 0) {
                errors.push(Copies(card, rule, check.count, check.limit));
            }
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}
