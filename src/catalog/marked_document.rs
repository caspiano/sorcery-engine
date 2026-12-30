//! X is recorded before setup in the original owner's orientation.
//! Coordinates A1..E4 run west to east, then near to far.
use crate::{
    cards::{CardId, UnknownCardId},
    engine::Action,
    grid::{GRID_W, NUM_SQUARES},
    state::{Artifact, GameState, PlayerId, Unit},
};

use crate::generated_rule_permissions::{MarkedReward::*, MapBonus::*};
/// A pre-game X in the original owner's orientation. Construct from a
/// zero-based square or the two ASCII bytes of a label such as `*b"A1"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CardMark(u8);

/// Failure to parse or apply a pre-game X.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MarkError {
    /// The supplied identity is absent from this catalogue.
    UnknownCard(UnknownCardId),
    /// The coordinate is outside A1 through E4.
    InvalidCoordinate,
    /// This definition does not accept an X.
    NotMarkable,
    /// This definition excludes the middle column.
    CenterColumn,
}

impl std::fmt::Display for MarkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownCard(error) => write!(f, "{error}"),
            Self::InvalidCoordinate => f.write_str("Choose an X from A1 through E4"),
            Self::NotMarkable => f.write_str("This card cannot have an X"),
            Self::CenterColumn => f.write_str("Choose an X outside column C"),
        }
    }
}

impl std::error::Error for MarkError {}

impl TryFrom<u8> for CardMark {
    type Error = MarkError;

    fn try_from(square: u8) -> Result<Self, Self::Error> {
        if usize::from(square) >= NUM_SQUARES {
            return Err(MarkError::InvalidCoordinate);
        }
        Ok(Self(square))
    }
}

impl TryFrom<[u8; 2]> for CardMark {
    type Error = MarkError;

    fn try_from(label: [u8; 2]) -> Result<Self, Self::Error> {
        let [column @ b'A'..=b'E', row @ b'1'..=b'4'] = label else {
            return Err(MarkError::InvalidCoordinate);
        };
        Ok(Self((row - b'1') * GRID_W as u8 + column - b'A'))
    }
}

impl CardId {
    /// Validated zero-based X, if present and allowed by this definition.
    pub fn marked_square(self) -> Option<u8> {
        let mark = CardMark::try_from(self.2.checked_sub(1)?).ok()?;
        self.check_mark(mark).ok()?;
        Some(mark.0)
    }

    /// Set or replace the pre-game X, preserving the identity and copy serial.
    pub fn with_mark(mut self, mark: CardMark) -> Result<Self, MarkError> {
        self.check_mark(mark)?;
        self.2 = mark.0 + 1;
        Ok(self)
    }

    fn check_mark(self, mark: CardMark) -> Result<(), MarkError> {
        let Some(BanishAtMarkForTreasure { exclude_center, .. }) = self.marked_reward() else {
            return Err(if self.try_def().is_none() {
                MarkError::UnknownCard(UnknownCardId(usize::from(self.0)))
            } else {
                MarkError::NotMarkable
            });
        };
        if exclude_center && usize::from(mark.0) % GRID_W == GRID_W / 2 {
            return Err(MarkError::CenterColumn);
        }
        Ok(())
    }
}

pub(crate) fn movement(s: &GameState, u: &Unit) -> u8 {
    let Some(MarkedDocuments {movement,..})=s.avatar_of(u.controller)
        .filter(|a| !a.is_disabled() && !a.silenced).and_then(|a|a.card.map_bonus()) else {return 0};
    movement.saturating_mul(
    s.artifacts
        .iter()
        .filter(|a| {
            a.carried_by == Some(u.id)
                && a.card.marked_square().is_some()
                && !s.artifact_silenced_by_acid_rain(a)
        })
        .count() as u8)
}
fn ready(s: &GameState, p: PlayerId, a: &Artifact) -> bool {
    let Some(mark) = a.card.marked_square() else {
        return false;
    };
    let Some(BanishAtMarkForTreasure {count,..})=a.card.marked_reward() else {return false};
    let extra=count.saturating_sub(1);
    let sq = if a.owner == 0 {
        mark
    } else {
        NUM_SQUARES as u8 - 1 - mark
    };
    a.sq == sq
        && s.artifact_controller(a) == Some(p)
        && !s.artifact_silenced_by_acid_rain(a)
        && s.remaining_artifact_slots() >= usize::from(extra)
        && s.next_id != 0
        && s.next_id.checked_add(u16::from(extra)).is_some()
}
pub(crate) fn offer(s: &GameState, p: PlayerId, out: &mut Vec<Action>) {
    out.extend(
        s.artifacts
            .iter()
            .filter(|a| ready(s, p, a))
            .map(|a| Action::ClaimTreasure { artifact_id: a.id }),
    );
}
pub(crate) fn claim(s: &mut GameState, p: PlayerId, id: u16) -> Result<(), &'static str> {
    let a = s
        .artifacts
        .iter()
        .find(|a| a.id == id && ready(s, p, a))
        .copied()
        .ok_or("no usable map at X")?;
    let BanishAtMarkForTreasure {count,..}=a.card.marked_reward().ok_or("missing reward")?;
    if !crate::catalog::minion_conditions::banish_artifact_id(s, id) {
        return Err("missing map");
    }
    for _ in 0..count {
        crate::effects::conjure_treasure_at(s, p, a.sq, a.region)
    }
    Ok(())
}
