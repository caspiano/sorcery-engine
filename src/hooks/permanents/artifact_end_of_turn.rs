use crate::ecs::{geometry, relocate};
use crate::effects::{HookKind, ScriptRegistry, TraceHit};
use crate::generated_rule_permissions::ArtifactPull;
use crate::grid::{GRID_H, GRID_W, Loc, adjacent_area, adjacent_mask, nearby_mask, xy_of};
use crate::movement::{CrossingWalls, forced, protected_from_forced_move, spell::AfterFire};
use crate::state::{Artifact, GameState, PlayerId, UNIT_CAPACITY};

pub(crate) fn attachment_choices(state: &GameState, artifact_id: u16)
    -> smallvec::SmallVec<[crate::ecs::turn::Choice; 4]>
{
    use crate::{ecs::{geometry, turn::Choice}, engine::Action, generated_rule_permissions::TurnEvent, grid::Loc};
    let mut choices = smallvec::SmallVec::new();
    let Some(a) = state.artifacts.iter().find(|a| a.id == artifact_id) else { return choices };
    let Some(TurnEvent::EndAttachIfAbandoned { diagonal }) = a.card.turn_event() else { return choices };
    if a.carried_by.is_some() || state.acid_rain_at(a.sq) { return choices }
    let wrap = state.edges_connected();
    let area = if diagonal { nearby_mask(a.sq, wrap) } else { adjacent_area(a.sq, wrap) };
    for u in &state.units {
        if !u.is_avatar && u.is_alive() && geometry::squares(area & geometry::occupied_squares(u))
            .any(|sq| geometry::occupies(state, u, Loc { sq, region: a.region })) {
            choices.push(Choice::Reply(Action::ChooseBearer { artifact_id, unit_id: u.id }));
        }
    }
    choices
}

pub(crate) fn attach(state: &mut GameState, artifact_id: u16, unit_id: u16) {
    let unit = state.units[state.unit_index(unit_id).expect("validated bearer")];
    let artifact = state.artifacts.iter_mut().find(|a| a.id == artifact_id).expect("validated artifact");
    artifact.carried_by = Some(unit_id);
    artifact.sq = unit.sq;
    artifact.region = unit.region;
}

pub(crate) fn pull_artifacts<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    rock: Artifact,
    rule: ArtifactPull,
    controller: PlayerId,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    let ArtifactPull::StepTowardSource { include_bearer, same_region } = rule;
    let terrain = state.terrain_masks();
    let (rx, ry) = xy_of(rock.sq);
    let distance = |sq| {
        let (x, y) = xy_of(sq);
        let (dx, dy) = (x.abs_diff(rx), y.abs_diff(ry));
        if terrain.wrap { dx.min(GRID_W - dx) + dy.min(GRID_H - dy) } else { dx + dy }
    };

    // Plan from the original locations. Several carried items pull their bearer
    // together, and a blocked bearer cannot prevent the artifacts from moving.
    let mut items = Vec::new();
    let mut destinations = [None; UNIT_CAPACITY];
    for (slot, item) in state.artifacts.iter().copied().enumerate() {
        if item.sq == rock.sq || (same_region && item.region != rock.region)
            || (!include_bearer && item.carried_by.is_some())
        {
            continue;
        }
        let candidates = adjacent_mask(item.sq, terrain.wrap) & terrain.locations(item.region);
        let Some(sq) = geometry::squares(candidates).find(|&sq| distance(sq) < distance(item.sq))
        else { continue };
        items.push((slot, item, Loc { sq, region: item.region }));
        if let Some(index) = item.carried_by.and_then(|id| state.unit_index(id)) {
            let unit = &state.units[index];
            let to = Loc {
                sq: geometry::translated_square(item.sq, sq, unit.sq),
                region: unit.region,
            };
            if forced::step_legal(state, unit, to, terrain) {
                destinations[index].get_or_insert(to);
            }
        }
    }
    let mut eligible = 0;
    for (index, unit) in state.units.iter().enumerate() {
        if !unit.marked_for_death && unit.cage().is_none()
            && !protected_from_forced_move(state, controller, unit)
            && !crate::catalog::minion_flights::in_belly(state, unit)
        {
            eligible |= 1u64 << index;
        }
    }
    let walls = CrossingWalls::capture(state, terrain.wrap);
    let mut moves = relocate::plan_unit_displacements(state, &destinations, eligible)
        .expect("checked artifact pulls")
        .commit();
    for (slot, item, to) in items {
        if TRACE {
            trace.push(TraceHit {
                card: item.card,
                controller: item.controller,
                hook_kind: HookKind::ArtifactStep { from: item.sq, to: to.sq },
            });
        }
        if state.artifacts[slot].sq != to.sq {
            state.artifacts[slot].carried_by = None;
            state.artifacts[slot].sq = to.sq;
            relocate::relocate_cage_prisoners(state, &item, to, &mut moves);
        }
    }
    state.refresh_ongoing_effects();
    AfterFire::pushed::<TRACE, R>(moves, walls, state, registry, trace);
}
