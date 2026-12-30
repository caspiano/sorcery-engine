//! Resolve water pursuit before continuing the interrupted basic move.
use crate::engine::{ChoicePurpose, PromptReply};
use crate::turn::order::{TriggerOrder, storyline_order};
use super::{MovePath, shot::Path};
use crate::{
    ecs::geometry,
    effects::{ScriptRegistry, TraceHit},
    engine::Action,
    movement::forced::{ForcedMovement, Leg, Tail, own_shortest_routes_until},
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
    pub(crate) player: PlayerId,
}

#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) struct Pursuit {
    pending: VecDeque<Trigger>,
    seen: Vec<(u16, u16)>,
    routes: Vec<MovePath>,
    #[cfg_attr(feature = "ecs-replay", serde(skip_serializing_if = "Option::is_none"))]
    chooser: Option<PlayerId>,
    orders: [TriggerOrder<Trigger, 2>; 2],
    interrupted: Option<Path>,
    /// An entry whose later triggers wait for the hunt to end.
    #[cfg_attr(feature = "ecs-replay", serde(skip_serializing_if = "Option::is_none"))]
    entries: Option<Box<crate::summon::EntryBatch>>,
}

/// Detect a hunter once for each entering unit, even when several portions
/// of the hunter occupy this body. A later silence cannot cancel the event.
pub(crate) fn triggers(s: &GameState, target: u16, at: Loc) -> impl Iterator<Item = Trigger> + '_ {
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
        Some(Trigger { source: u.id, target, at, player: u.controller })
    })
}

/// The compact unit chooser suffices if exactly one side of the
/// encounter varies. Otherwise the choice has to identify both cards.
pub(crate) fn order_purpose(mut events: impl Iterator<Item = Trigger>) -> Option<ChoicePurpose> {
    let first = events.next()?;
    let mut same_hunter = true;
    let mut same_target = true;
    for event in events {
        same_hunter &= event.source == first.source;
        same_target &= event.target == first.target;
    }
    match (same_hunter, same_target) {
        (true, false) => Some(ChoicePurpose::OrderPursuit { source_id: first.source }),
        (false, true) => Some(ChoicePurpose::OrderHunters { target_id: first.target }),
        _ => None,
    }
}

impl Trigger {
    pub(crate) fn action(self, purpose: Option<ChoicePurpose>) -> Action {
        match purpose {
            Some(ChoicePurpose::OrderPursuit { .. }) => Action::ChooseUnit { unit_id: self.target },
            Some(ChoicePurpose::OrderHunters { .. }) => Action::ChooseUnit { unit_id: self.source },
            _ => Action::OrderPursuit { source_id: self.source, target_id: self.target },
        }
    }

    /// A summon already ordered this event with the other entry triggers.
    pub(crate) fn resolve(self, state: &mut GameState) {
        let batch = state.pursuit.get_or_insert_with(Default::default);
        if batch.capture(self) {
            batch.pending.push_front(self);
        }
    }
}

pub(crate) fn enter(s: &mut GameState, target: u16, at: Loc) {
    let events: smallvec::SmallVec<[_; 2]> = triggers(s, target, at).collect();
    for event in events {
        let batch = s.pursuit.get_or_insert_with(Default::default);
        if batch.capture(event) {
            batch.orders[usize::from(event.player)].push(event);
        }
    }
}

impl Pursuit {
    fn capture(&mut self, event: Trigger) -> bool {
        // Reciprocal pursuits cannot repeatedly trigger the same pair in one chain.
        let pair = (event.source, event.target);
        if self.seen.contains(&pair) { return false; }
        self.seen.push(pair);
        true
    }

    fn waiting(&self) -> bool {
        !self.pending.is_empty() || self.orders.iter().any(|order| !order.remaining().is_empty())
    }

    /// RB26.10 pp. 31, 37. Finish both players' declarations before the
    /// first fight. A new step can interrupt an earlier group of hunts.
    fn order_arrivals(&mut self, active: PlayerId) -> bool {
        for player in storyline_order(active) {
            if !self.orders[usize::from(player)].complete_if_forced() {
                self.chooser = Some(player);
                return true;
            }
        }
        let mut pos = 0;
        for player in storyline_order(active) {
            while let Some(event) = self.orders[usize::from(player)].next_declared() {
                self.pending.insert(pos, event);
                pos += 1;
            }
        }
        false
    }

    fn choose(&mut self, player: PlayerId, action: Action) -> Result<(), &'static str> {
        let order = &mut self.orders[usize::from(player)];
        let purpose = order_purpose(order.remaining().iter().copied());
        order.choose(|event| event.action(purpose) == action)?;
        self.chooser = None;
        Ok(())
    }
}

pub(crate) fn purpose(s: &GameState) -> Option<ChoicePurpose> {
    let batch = s.pursuit.as_ref()?;
    order_purpose(batch.orders[usize::from(batch.chooser?)].remaining().iter().copied())
}

fn present(s: &GameState, id: u16, at: Loc) -> bool {
    s.unit_index(id)
        .is_some_and(|i| s.units[i].is_alive() && geometry::occupies(s, &s.units[i], at))
}
/// A hunt concerns the entering unit once, even if several portions of it
/// share the hunter's body of water. Reaching any of those portions works.
fn contacts(s: &GameState, t: Trigger) -> smallvec::SmallVec<[Loc; 4]> {
    let Some(unit) = s.live_unit(t.target).filter(|unit| geometry::occupies(s, unit, t.at)) else {
        return smallvec::SmallVec::new();
    };
    if unit.footprint.is_none() {
        return smallvec::smallvec![t.at];
    }
    let water = crate::catalog::minion_combat::water_body_mask(t.at.sq, s.terrain_masks());
    geometry::locations(s, &unit).filter(|at| water & crate::grid::bit(at.sq) != 0).collect()
}
fn shortest(s: &GameState, t: Trigger) -> Vec<MovePath> {
    let destinations = contacts(s, t);
    if destinations.is_empty() { return vec![]; }
    let water = s.terrain_masks().water;
    own_shortest_routes_until(s, t.source,
        |unit| water & geometry::occupied_sites(s, unit) != 0,
        |unit| destinations.iter().any(|&at| geometry::occupies(s, unit, at)),
    )
}
pub(crate) fn waiting(s: &GameState) -> bool {
    s.pursuit
        .as_ref()
        .is_some_and(|b| b.interrupted.is_none() && b.waiting())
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
    s.death_flow.is_none() && s.pursuit.as_ref().is_some_and(|b| b.entries.is_none() && b.waiting())
}
pub(crate) fn player(s: &GameState) -> Option<PlayerId> {
    let b = s.pursuit.as_ref()?;
    b.chooser.or_else(|| (!b.routes.is_empty()).then(|| b.pending[0].player))
}
pub(crate) fn offer(s: &GameState, out: &mut Vec<Action>) {
    let b = s.pursuit.as_ref().unwrap();
    if let Some(player) = b.chooser {
        let purpose = purpose(s);
        out.extend(b.orders[usize::from(player)].remaining().iter().map(|event| event.action(purpose)));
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
    if b.chooser.is_some() {
        return b.choose(p, a);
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
    mut t: Trigger,
    path: MovePath,
    r: &R,
    tr: &mut Vec<TraceHit>,
) {
    let Some(source) = s.live_unit(t.source) else { return };
    let end = super::along_path(&source, path.destination().unwrap_or_else(|| super::at(&source)), path);
    let Some(at) = contacts(s, t).into_iter().find(|&at| geometry::occupies(s, &end, at)) else { return };
    t.at = at;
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
        if s.pursuit.as_mut().unwrap().order_arrivals(s.active_player) {
            return;
        }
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
