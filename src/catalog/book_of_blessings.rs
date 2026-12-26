use crate::effects::{HookKind, TraceHit};
use crate::state::{ARTIFACT_CAPACITY, GameState, PlayerId};
use smallvec::SmallVec;

use crate::generated_rule_permissions::CastResponse;

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) struct Blessing {
    pub(crate) book: u16,
    minion: u16,
}

/// Books eligible at cast time for Magic that chooses one unit on resolution.
#[derive(Clone, Copy, Debug, Default)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) struct Deferred([u16; ARTIFACT_CAPACITY]);

impl Deferred {
    pub(crate) fn capture(state: &GameState, caster: Option<u16>) -> Self {
        let mut books = Self::default();
        for (slot, id) in books.0.iter_mut().zip(borne_books(state, caster)) {
            *slot = id;
        }
        books
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0[0] == 0
    }

    pub(crate) fn ward_chosen<const TRACE: bool>(
        self,
        state: &mut GameState,
        player: PlayerId,
        minion: u16,
        trace: &mut Vec<TraceHit>,
    ) {
        if self.is_empty() || !allied_minion(state, minion, player) {
            return;
        }
        for book in self.0.into_iter().take_while(|&id| id != 0) {
            Blessing { book, minion }.resolve::<TRACE>(state, player, trace);
        }
    }
}

fn allied_minion(state: &GameState, id: u16, player: PlayerId) -> bool {
    state.unit_index(id).is_some_and(|index| {
        let unit = &state.units[index];
        !unit.is_avatar && !unit.marked_for_death && unit.controller == player
    })
}

fn borne_books(state: &GameState, caster: Option<u16>) -> impl Iterator<Item = u16> + '_ {
    state.artifacts.iter().filter_map(move |book| {
        (caster.is_some()
            && matches!(book.card.cast_response(),Some(CastResponse::WardSingleChosenAlliedMinion{bearer_only}) if !bearer_only || book.carried_by==caster)
            && !state.artifact_silenced_by_acid_rain(book))
        .then_some(book.id)
    })
}

pub(crate) fn capture(
    state: &GameState,
    player: PlayerId,
    caster: Option<u16>,
    chosen: Option<u16>,
) -> SmallVec<[Blessing; 1]> {
    let Some(minion) = chosen.filter(|&minion| allied_minion(state, minion, player)) else {
        return SmallVec::new();
    };
    borne_books(state, caster)
        .map(|book| Blessing { book, minion })
        .collect()
}

impl Blessing {
    pub(crate) fn resolve<const TRACE: bool>(
        self,
        state: &mut GameState,
        player: PlayerId,
        trace: &mut Vec<TraceHit>,
    ) {
        let Some(book) = state
            .artifacts
            .iter()
            .find(|book| book.id == self.book && matches!(book.card.cast_response(),Some(CastResponse::WardSingleChosenAlliedMinion{..})))
        else {
            return;
        };
        if TRACE {
            trace.push(TraceHit {
                card: book.card,
                controller: player,
                hook_kind: HookKind::SpellCast,
            });
        }
        #[cfg(feature = "ecs-replay")]
        crate::ecs::snapshot::cast_route(book.card, "Native", "Blessing::resolve");

        if let Some(index) = state.unit_index(self.minion) {
            let unit = &state.units[index];
            if !unit.is_avatar && !unit.marked_for_death {
                state.grant_ward_at(index);
            }
        }
    }
}
