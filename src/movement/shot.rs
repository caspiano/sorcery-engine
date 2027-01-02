//! A basic move can suspend before the first step or after a completed step.
use crate::{
    combat::Defense,
    effects::{ScriptRegistry, TraceHit},
    engine::{Action, PromptReply, MoveAttack},
    grid::CardinalDirection,
    state::{GameState, Phase, PlayerId},
};

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) enum Path {
    Attack(MoveAttack),
    Defend(Box<Defense>),
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) struct Shot {
    player: PlayerId,
    id: u16,
    path: Path,
    resolving: bool,
}
pub(crate) fn suspend(s: &mut GameState, id: u16, path: Path) {
    let player = s.units[s.unit_index(id).unwrap()].controller;
    s.path_shot = Some(Box::new(Shot {
        player,
        id,
        path,
        resolving: false,
    }));
}
pub(crate) fn player(s: &GameState) -> Option<PlayerId> {
    s.path_shot
        .as_ref()
        .filter(|f| !f.resolving)
        .map(|f| f.player)
}
pub(crate) fn offer(out: &mut Vec<Action>) {
    out.push(Action::PathShot { direction: None });
    out.extend(CardinalDirection::ALL.map(|direction| Action::PathShot {
        direction: Some(direction),
    }));
}
pub(crate) fn respond<const TRACE: bool, R: ScriptRegistry>(
    s: &mut GameState,
    PromptReply { player: p, action: a, registry: r, trace }: PromptReply<'_, TRACE, R>,
) -> Result<(), &'static str> {
    let Action::PathShot { direction } = a else {
        return Err("choose a ranged strike or continue");
    };
    if player(s) != Some(p) {
        return Err("not this player's shot");
    }
    let frame = s.path_shot.as_mut().unwrap();
    let id = frame.id;
    if let Some(direction) = direction {
        let i = s.unit_index(id).ok_or("missing shooter")?;
        let range = crate::combat::projectile::ranged_range(s, &s.units[i]);
        if range == 0 {
            return Err("lost ranged strike");
        }
        s.path_shot.as_mut().unwrap().resolving = true;
        crate::combat::projectile::launch_ranged::<TRACE, R>(s, p, i, range, direction, r, trace);
    }
    if direction.is_none() {
        s.path_shot.as_mut().unwrap().resolving = true;
    }
    if let Some(f) = s.path_shot.as_mut() {
        let walk = match &mut f.path {
            Path::Attack(m) => &mut m.walk,
            Path::Defend(d) => d.walking.as_mut().unwrap(),
        };
        walk.shot_used = direction.is_some();
        walk.shot_passed = true;
    }
    Ok(())
}
pub(crate) fn resume<const TRACE: bool, R: ScriptRegistry>(
    s: &mut GameState,
    r: &R,
    trace: &mut Vec<TraceHit>,
) {
    if s.phase == Phase::Over {
        s.path_shot = None;
        return;
    }
    if !s.path_shot.as_ref().is_some_and(|f| f.resolving) || s.interrupts(crate::storyline::Flow::PathShot) {
        return;
    }
    match s.path_shot.take().unwrap().path {
        Path::Attack(m) => m.resume::<TRACE, R>(s, r, trace),
        Path::Defend(d) => d.resume::<TRACE, R>(s, r, trace),
    }
}
