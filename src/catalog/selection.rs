//! Shared unit and square selection helpers.

use crate::effects::unit_ward_blocks;
use crate::generated_rule_permissions::selection::Selection;
use crate::state::{GameState, PlayerId, Unit};

pub(super) fn squares(mut mask: u32) -> impl Iterator<Item = u8> {
    std::iter::from_fn(move || {
        if mask == 0 {
            return None;
        }
        let sq = mask.trailing_zeros() as u8;
        mask &= mask - 1;
        Some(sq)
    })
}

impl<T: Copy> Selection<T> {
    pub(super) fn visible(self, state: &GameState, source: &Unit, candidate: &Unit) -> bool {
        !self.targeted() || state.can_target_unit(source, candidate)
    }

    /// Targeting is resolved before any movement, damage or destruction.
    /// A friendly target can still spend Ward against subsequent damage.
    pub(super) fn ward_blocks(self, actor: PlayerId, target: &mut Unit) -> bool {
        self.targeted() && unit_ward_blocks(target, actor)
    }
}
