//! Terraform replaces one site at a time, including each site's Genesis.
use smallvec::SmallVec;

use crate::cards::{CardId, CardType};
use crate::ecs::{geometry, interrupt::Window, prompt::PromptFrame};
use crate::effects::{EffectCtx, HookKind, ScriptRegistry, TraceHit};
use crate::engine::{Action, PromptReply};
use crate::grid::{GRID_H, bit, nearby_mask, sq_of, xy_of};
use crate::state::{GameState, Phase, PlayerId, Site};

#[derive(Clone, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) struct Terraform {
    #[cfg_attr(feature = "ecs-replay", serde(skip_serializing_if = "Option::is_none"))]
    spell: Option<(CardId, PlayerId)>,
    first_side: PlayerId,
    column: usize,
    next_row: usize,
    #[cfg_attr(feature = "ecs-replay", serde(skip_serializing_if = "Option::is_none"))]
    copy_choice: Option<PromptFrame<u8, Action>>,
}

impl Terraform {
    pub(crate) fn chooser(&self) -> Option<PlayerId> {
        self.copy_choice.as_ref().map(PromptFrame::chooser)
    }

    pub(crate) fn actions(&self, player: PlayerId, out: &mut Vec<Action>) {
        if let Some(choice) = &self.copy_choice {
            out.extend_from_slice(choice.choices(player));
        }
    }

    fn finish(self, state: &mut GameState) {
        if let Some((card, owner)) = self.spell {
            state.put_in_cemetery(owner, card);
        }
    }
}

pub(crate) fn start<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    ctx: EffectCtx,
    spell: Option<(CardId, PlayerId)>,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    if TRACE {
        trace.push(TraceHit {
            card: ctx.source_card,
            controller: ctx.controller,
            hook_kind: HookKind::Cast,
        });
    }
    state.terraform = Some(Box::new(Terraform {
        spell,
        first_side: match ctx.source_card.atlas_replacement() {
            Some(crate::generated_rule_permissions::AtlasReplacement::ColumnFromControllers { start_at_home }) => ctx.controller ^ u8::from(!start_at_home),
            None => return,
        },
        column: xy_of(ctx.sq).0,
        next_row: 0,
        copy_choice: None,
    }));
    resume::<TRACE, R>(state, registry, trace);
}

fn can_play_at(state: &GameState, card: CardId, sq: u8) -> bool {
    card.def().card_type == CardType::Site
        && crate::sites::play::preserves_void(state, card, sq)
}

fn candidates(state: &GameState, sq: u8) -> impl Iterator<Item = u8> + '_ {
    let nearby = nearby_mask(sq, state.edges_connected()) & !bit(sq);
    geometry::squares(nearby).filter(move |&source| {
        state.sites[usize::from(source)].is_some_and(|site| can_play_at(state, site.card, sq))
    })
}

fn replace<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    sq: u8,
    player: PlayerId,
    copy: Option<Site>,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    let (card, publicly_known) = state.players[usize::from(player)]
        .take_atlas_top()
        .expect("validated replacement site");
    let site = if let Some(copy) = copy {
        let site = crate::sites::play::mirror_copy(card, player, sq, copy);
        if TRACE {
            trace.push(TraceHit {
                card: site.card,
                controller: player,
                hook_kind: HookKind::SiteCopy,
            });
        }
        site
    } else {
        let mut site = Site::played(card, player, sq);
        site.trap_revealed = site.face_down.is_some() && publicly_known;
        site
    };
    crate::sites::play::replace_site::<TRACE, R>(state, site, registry, trace);
}

pub(crate) fn resume<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    let Some(mut effect) = state.terraform.take() else {
        return;
    };
    loop {
        if state.phase == Phase::Over {
            state.terraform = Some(effect);
            return;
        }
        if effect.copy_choice.is_some()
            || state.death_flow.is_some()
            || Window::pending(state).is_some()
            || state.trap_reactivation.is_some()
        {
            state.terraform = Some(effect);
            return;
        }

        if effect.next_row == GRID_H {
            effect.finish(state);
            return;
        }
        let row = if effect.first_side == 0 {
            effect.next_row
        } else {
            GRID_H - 1 - effect.next_row
        };
        effect.next_row += 1;
        let sq = sq_of(effect.column, row);
        let Some(old) = state.sites[usize::from(sq)] else {
            continue;
        };
        let player = old.controller;
        let Some(&top) = state.players[usize::from(player)].atlas.last() else {
            continue;
        };
        if !can_play_at(state, top, sq) {
            continue;
        }
        let copy = if crate::sites::play::is_mirror(top) {
            let mut sources = candidates(state, sq);
            let first = sources.next();
            if let Some((first, second)) = first.zip(sources.next()) {
                let choices: SmallVec<[Action; 4]> = [first, second]
                    .into_iter()
                    .chain(sources)
                    .map(|source_sq| Action::ChooseSquare { sq: Some(source_sq) })
                    .collect();
                effect.copy_choice = Some(PromptFrame::open(state, player, sq, choices));
                state.terraform = Some(effect);
                return;
            }
            first.and_then(|source| state.sites[usize::from(source)])
        } else {
            None
        };
        replace::<TRACE, R>(state, sq, player, copy, registry, trace);
    }
}

pub(crate) fn cancel(state: &mut GameState) {
    if let Some(effect) = state.terraform.take() {
        effect.finish(state);
    }
}

pub(crate) fn respond<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    PromptReply { player, action, registry, trace }: PromptReply<'_, TRACE, R>,
) -> Result<(), &'static str> {
    let Action::ChooseSquare { sq: Some(source_sq) } = action else {
        return Err("choose a Mirror Realm source for Terraform");
    };
    let effect = state.terraform.as_ref().expect("pending Terraform");
    let choice = effect
        .copy_choice
        .as_ref()
        .expect("pending Mirror Realm choice");
    let sq = choice.continuation();
    if !choice.choices(player).contains(&action)
        || !state.sites[usize::from(sq)].is_some_and(|site| site.controller == player)
        || !state.players[usize::from(player)]
            .atlas
            .last()
            .is_some_and(|&card| crate::sites::play::is_mirror(card))
        || !candidates(state, sq).any(|source| source == source_sq)
    {
        return Err("illegal Terraform copy source");
    }
    let copy = state.sites[usize::from(source_sq)].expect("offered Mirror Realm source");
    let mut effect = state.terraform.take().expect("pending Terraform");
    let mut choice = effect
        .copy_choice
        .take()
        .expect("pending Mirror Realm choice");
    choice
        .accept(player, &action)
        .expect("validated Mirror Realm source");
    choice.finish();
    replace::<TRACE, R>(state, sq, player, Some(copy), registry, trace);
    state.terraform = Some(effect);
    Ok(())
}
