//! Resolve water pursuit before continuing the interrupted basic move.
use crate::engine::PromptReply;
use crate::turn::order::TriggerOrder;
use super::{MovePath, shot::Path};
use crate::{
    ecs::geometry,
    effects::{ScriptRegistry, TraceHit},
    engine::Action,
    movement::forced::{ForcedMovement, Leg, Tail, own_shortest_routes},
    grid::{Loc, Region},
    state::{GameState, Phase, PlayerId},
};
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) struct Trigger {
    pub(crate) source: u16,
    target: u16,
    at: Loc,
    player: PlayerId,
    // A mount and its passengers arrive together, including when defending.
    #[cfg_attr(feature = "ecs-replay", serde(skip_serializing_if = "Option::is_none"))]
    carrier: Option<u16>,
}

#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) struct Pursuit {
    pending: VecDeque<Trigger>,
    seen: Vec<(u16, u16)>,
    routes: Vec<MovePath>,
    #[cfg_attr(feature = "ecs-replay", serde(skip_serializing_if = "Option::is_none"))]
    order: Option<TriggerOrder<Trigger, 2>>,
    interrupted: Option<Path>,
    /// An entry whose later triggers wait for the hunt to end.
    #[cfg_attr(feature = "ecs-replay", serde(skip_serializing_if = "Option::is_none"))]
    entries: Option<Box<crate::summon::EntryBatch>>,
}

/// Detect a hunter once for each entering unit, even when several portions
/// of the hunter occupy this body. A later silence cannot cancel the event.
fn triggers(s: &GameState, target: u16, at: Loc) -> impl Iterator<Item = Trigger> + '_ {
    let mut body = None;
    s.units.iter().filter_map(move |u| {
        if !matches!(at.region, Region::Surface | Region::Underwater) || u.id == target || !u.is_alive() {
            return None;
        }
        let crate::generated_rule_permissions::WaterPursuit::FightOnArrival { enemies_only } =
            crate::abilities_layer::active_rule(s, u, crate::cards::CardId::water_pursuit)?;
        let entrant = &s.units[s.unit_index(target)?];
        if enemies_only && entrant.controller == u.controller {
            return None;
        }
        let water = *body.get_or_insert_with(|| {
            crate::catalog::minion_combat::water_body_mask(at.sq, s.terrain_masks())
        });
        if geometry::occupied_sites(s, u) & water == 0 {
            return None;
        }
        let carrier = entrant.carried_by.or_else(|| s.realm.riders_of(target).next().map(|_| target));
        Some(Trigger { source: u.id, target, at, player: u.controller, carrier })
    })
}

pub(crate) fn hunter(s: &GameState, target: u16, at: Loc) -> Option<PlayerId> {
    triggers(s, target, at).next().map(|trigger| trigger.player)
}

pub(crate) fn enter(s: &mut GameState, target: u16, at: Loc) {
    let events: smallvec::SmallVec<[_; 2]> = triggers(s, target, at).collect();
    for event in events {
        let batch = s.pursuit.get_or_insert_with(Default::default);
        // Reciprocal pursuits cannot repeatedly trigger the same pair in one chain.
        let pair = (event.source, event.target);
        if !batch.seen.contains(&pair) {
            batch.seen.push(pair);
            batch.pending.push_back(event);
        }
    }
}

impl Pursuit {
    /// Codex, Range of Motion. Choose the order of the hunter's fights
    /// before the first one can remove a passenger or kill the hunter.
    fn order_arrivals(&mut self, first: Trigger) -> bool {
        let Some(carrier) = first.carrier else { return false };
        let mut order = TriggerOrder::default();
        order.capture(self.pending.iter(), |&event| {
            (event.source == first.source && event.carrier == Some(carrier)).then_some(event)
        });
        if order.remaining().len() < 2 {
            return false;
        }
        self.order = Some(order);
        true
    }

    fn choose(&mut self, target: u16) -> Result<(), &'static str> {
        let order = self.order.as_mut().ok_or("no pursuit order pending")?;
        order.choose(|event| event.target == target)?;
        if order.complete_if_forced() {
            let first = self.pending[0];
            // Preserve the positions of other hunters' triggers.
            for event in &mut self.pending {
                if event.source == first.source && event.carrier == first.carrier {
                    *event = order.next_declared().expect("each arrival ordered once");
                    event.carrier = None;
                }
            }
            self.order = None;
        }
        Ok(())
    }
}

pub(crate) fn ordering_source(s: &GameState) -> Option<u16> {
    let order = s.pursuit.as_ref()?.order.as_ref()?;
    Some(order.remaining().first()?.source)
}

fn present(s: &GameState, id: u16, at: Loc) -> bool {
    s.unit_index(id)
        .is_some_and(|i| s.units[i].is_alive() && geometry::occupies(s, &s.units[i], at))
}
fn shortest(s: &GameState, t: Trigger) -> Vec<MovePath> {
    if !present(s, t.target, t.at) {
        return vec![];
    }
    let water = s.terrain_masks().water;
    own_shortest_routes(s, t.source, t.at, |unit| water & geometry::occupied_sites(s, unit) != 0)
}
pub(crate) fn waiting(s: &GameState) -> bool {
    s.pursuit
        .as_ref()
        .is_some_and(|b| b.interrupted.is_none() && !b.pending.is_empty())
}
pub(crate) fn interrupt(s: &mut GameState, path: Path) {
    s.pursuit.as_mut().unwrap().interrupted = Some(path)
}
/// Hold the rest of an entry until every hunter it woke has fought.
pub(crate) fn hold_entries(s: &mut GameState, batch: crate::summon::EntryBatch) {
    let pursuit = s.pursuit.as_mut().expect("a waiting pursuit");
    debug_assert!(pursuit.entries.is_none());
    pursuit.entries = Some(Box::new(batch));
}
/// Whether a hunt has just been set off that an entry can wait for.
pub(crate) fn interrupts_entry(s: &GameState) -> bool {
    s.death_flow.is_none() && s.pursuit.as_ref().is_some_and(|b| b.entries.is_none() && !b.pending.is_empty())
}
pub(crate) fn player(s: &GameState) -> Option<PlayerId> {
    let b = s.pursuit.as_ref()?;
    (b.order.is_some() || !b.routes.is_empty()).then(|| b.pending[0].player)
}
pub(crate) fn offer(s: &GameState, out: &mut Vec<Action>) {
    let b = s.pursuit.as_ref().unwrap();
    if let Some(order) = &b.order {
        out.extend(order.remaining().iter().map(|event| Action::ChooseUnit { unit_id: event.target }));
        return;
    }
    out.extend(b.routes.iter().map(|&path| Action::Pursue {
        source_id: b.pending[0].source,
        path,
    }));
}
pub(crate) fn respond<const TRACE: bool, R: ScriptRegistry>(
    s: &mut GameState,
    PromptReply { player: p, action: a, registry: r, trace: tr }: PromptReply<'_, TRACE, R>,
) -> Result<(), &'static str> {
    if player(s) != Some(p) {
        return Err("wrong pursuit controller");
    }
    let b = s.pursuit.as_mut().unwrap();
    if let Action::ChooseUnit { unit_id } = a {
        return b.choose(unit_id);
    }
    let Action::Pursue { source_id, path } = a else {
        return Err("choose a pursuit route");
    };
    if b.pending[0].source != source_id || !b.routes.contains(&path) {
        return Err("invalid pursuit route");
    }
    b.routes.clear();
    let t = b.pending.pop_front().unwrap();
    follow::<TRACE, R>(s, t, path, r, tr);
    Ok(())
}
fn follow<const TRACE: bool, R: ScriptRegistry>(
    s: &mut GameState,
    t: Trigger,
    path: MovePath,
    r: &R,
    tr: &mut Vec<TraceHit>,
) {
    let leg = Leg {
        id: t.source,
        dest: t.at,
        path: (!path.is_empty()).then_some(path),
        own_step: true,
    };
    ForcedMovement::new(t.player, [leg], Tail::Pursue(t)).run::<TRACE, R>(s, r, tr);
}
pub(crate) fn fight<const TRACE: bool, R: ScriptRegistry>(
    s: &mut GameState,
    t: Trigger,
    r: &R,
    tr: &mut Vec<TraceHit>,
) {
    if present(s, t.source, t.at) && present(s, t.target, t.at) {
        let u = s.units[s.unit_index(t.source).unwrap()];
        crate::combat::fight_moved_unit::<TRACE, R>(s, u, t.target, t.at, r, tr);
    }
}
pub(crate) fn holds_entries(s: &GameState) -> bool {
    s.pursuit.as_ref().is_some_and(|b| b.entries.is_some())
}
/// Finish an entry that a hunt holds, before the effects that follow an action.
pub(crate) fn resume_entries<const TRACE: bool, R: ScriptRegistry>(
    s: &mut GameState,
    r: &R,
    tr: &mut Vec<TraceHit>,
) {
    run::<TRACE, R>(s, true, r, tr);
}
pub(crate) fn resume<const TRACE: bool, R: ScriptRegistry>(
    s: &mut GameState,
    r: &R,
    tr: &mut Vec<TraceHit>,
) {
    run::<TRACE, R>(s, false, r, tr);
}
fn run<const TRACE: bool, R: ScriptRegistry>(
    s: &mut GameState,
    entries_only: bool,
    r: &R,
    tr: &mut Vec<TraceHit>,
) {
    while s.pursuit.as_ref().is_some_and(|b| !entries_only || b.entries.is_some()) && s.phase != Phase::Over && !s.has_pending_response() {
        let Some(t) = s.pursuit.as_ref().unwrap().pending.front().copied() else {
            // The entry interrupted any move, so it finishes first.
            if let Some(batch) = s.pursuit.as_mut().unwrap().entries.take() {
                if s.pursuit.as_ref().unwrap().interrupted.is_none() {
                    s.pursuit = None;
                }
                crate::engine::check_state_based_with::<TRACE, R>(s, r, tr);
                batch.resume::<TRACE, R>(s, r, tr);
                continue;
            }
            match s.pursuit.take().unwrap().interrupted {
                Some(Path::Attack(m)) => m.resume::<TRACE, R>(s, r, tr),
                Some(Path::Defend(d)) => d.resume::<TRACE, R>(s, r, tr),
                None => return,
            }
            continue;
        };
        if s.live_unit(t.source).is_some() && s.pursuit.as_mut().unwrap().order_arrivals(t) {
            return;
        }
        let routes = shortest(s, t);
        let b = s.pursuit.as_mut().unwrap();
        if routes.len() > 1 {
            b.routes = routes;
            return;
        }
        b.pending.pop_front();
        if let Some(path) = routes.first() {
            follow::<TRACE, R>(s, t, *path, r, tr)
        }
    }
}
