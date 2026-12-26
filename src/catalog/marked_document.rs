//! X is recorded before setup in the original owner's orientation.
//! Coordinates A1..E4 run west to east, then near to far.
use crate::{
    cards::CardId,
    engine::Action,
    grid::{GRID_W, NUM_SQUARES},
    state::{Artifact, GameState, PlayerId, Unit},
};

use crate::generated_rule_permissions::{MarkedReward::*, MapBonus::*};
fn legal(card:CardId,sq:u8)->bool {
    let Some(BanishAtMarkForTreasure {exclude_center,..})=card.marked_reward() else {return false};
    (sq as usize)<NUM_SQUARES && (!exclude_center || (sq as usize)%GRID_W!=GRID_W/2)
}
impl CardId {
    pub fn marked_square(self) -> Option<u8> {
        self.2
            .checked_sub(1)
            .filter(|&sq| legal(self,sq))
    }
    pub(crate) fn mark(mut self, label: &str) -> Option<Self> {
        let [column @ b'A'..=b'E', row @ b'1'..=b'4'] = *label.as_bytes() else {
            return None;
        };
        let sq = (row - b'1') * GRID_W as u8 + column - b'A';
        if !legal(self,sq) {
            return None;
        }
        self.2 = sq + 1;
        Some(self)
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
