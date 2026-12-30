//! Flaming Sword deals one batch to every other enemy for each sword and
//! strike. Snapshot the enemies and modified amount before prevention. A
//! sword's damage is a separate event and cannot trigger another strike.

use crate::cards::CardId;
use crate::catalog::area_effects::AfterStrike;
use crate::damage::scripted::{self, Return};
use crate::effects::{ScriptRegistry, TraceHit};
use crate::state::{GameState, Phase};
use smallvec::SmallVec;

#[derive(Clone, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) struct Splash {
    pub source: u16,
    pub weapon: CardId,
    pub recipients: SmallVec<[u16; 4]>,
    pub amount: i16,
}

impl Splash {
    pub fn hits(&self) -> impl Iterator<Item = (u16, i16)> + '_ {
        self.recipients.iter().map(|&id| (id, self.amount))
    }
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) struct Sequence {
    remaining: Vec<Splash>,
    source: u16,
    after: AfterStrike,
}

impl Sequence {
    pub(super) fn cancel(self, state: &mut GameState) {
        self.after.cancel(state);
    }

    pub(super) fn damaged(&mut self, id: u16) {
        if let AfterStrike::Fight(battle) = &mut self.after {
            battle.credit_splash(self.source, id);
        }
    }

    pub(super) fn resume<const TRACE: bool, R: ScriptRegistry>(
        mut self,
        state: &mut GameState,
        registry: &R,
        trace: &mut Vec<TraceHit>,
    ) {
        while let Some(hit) = self.remaining.pop() {
            if state.phase == Phase::Over {
                break;
            }
            self.source = hit.source;
            if let Some(pending) =
                scripted::card_damage(state, hit.weapon, Some(hit.source), hit.hits(), |id| self.damaged(id))
            {
                *pending = Return::Splash(Box::new(self));
                return;
            }
        }
        self.after.resolve::<TRACE, R>(state, registry, trace);
    }
}

pub(crate) fn resolve<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    mut hits: Vec<Splash>,
    after: AfterStrike,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    hits.reverse();
    Sequence {
        remaining: hits,
        source: 0,
        after,
    }
    .resume::<TRACE, R>(state, registry, trace);
}
