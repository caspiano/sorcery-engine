use crate::catalog::zone_choices::is_artifact;
use crate::ecs::{geometry, relocate};
use crate::effects::{HookKind, ScriptRegistry, TraceHit};
use crate::generated_rule_permissions::ArtifactPull;
use crate::grid::{GRID_H, GRID_W, Loc, adjacent_area, adjacent_mask, nearby_mask, xy_of};
use crate::movement::{CrossingWalls, forced, protected_from_forced_move, spell::AfterFire};
use crate::slots::Slots;
use crate::state::{Artifact, GameState, PerUnit, PlayerId, Unit};

pub(crate) fn attachment_choices(state: &GameState, artifact_id: u16)
    -> smallvec::SmallVec<[crate::ecs::turn::Choice; 4]>
{
    use crate::{ecs::{geometry, turn::Choice}, engine::Action, generated_rule_permissions::TurnEvent, grid::Loc};
    let mut choices = smallvec::SmallVec::new();
    let Some(a) = state.artifacts.iter().find(|a| a.id == artifact_id) else { return choices };
    let Some(TurnEvent::EndAttachIfAbandoned { diagonal }) = a.card.turn_event() else { return choices };
    if a.carried_by.is_some() || state.artifact_silenced_by_acid_rain(a) { return choices }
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
    let slot = state.artifacts.iter().position(|a| a.id == artifact_id).expect("validated artifact");
    let at = Loc { sq: state.artifacts[slot].sq, region: state.artifacts[slot].region };
    let part = geometry::nearest_part(state, &unit, at);
    let artifact = &mut state.artifacts[slot];
    artifact.carried_by = Some(unit_id);
    artifact.sq = part.sq;
    artifact.region = part.region;
}

/// The squares 1 step closer to the Rock from `at`. All are equally near it.
fn pull_steps(state: &GameState, rock: &Artifact, same_region: bool, at: Loc) -> Steps {
    if at.sq == rock.sq || (same_region && at.region != rock.region) {
        return Steps::new();
    }
    let terrain = state.terrain_masks();
    let (rx, ry) = xy_of(rock.sq);
    let distance = |sq| {
        let (x, y) = xy_of(sq);
        let (dx, dy) = (x.abs_diff(rx), y.abs_diff(ry));
        if terrain.wrap { dx.min(GRID_W - dx) + dy.min(GRID_H - dy) } else { dx + dy }
    };
    let candidates = adjacent_mask(at.sq, terrain.wrap) & terrain.locations(at.region);
    geometry::squares(candidates).filter(|&sq| distance(sq) < distance(at.sq)).collect()
}

/// The first artifact carried with `item`. What 1 unit carries in a square is pulled together.
fn pull_leader(state: &GameState, item: &Artifact) -> u16 {
    let Some(bearer) = item.carried_by else { return item.id };
    state.artifacts.iter()
        .filter(|other| other.carried_by == Some(bearer) && other.sq == item.sq)
        .map(|other| other.id)
        .min().unwrap_or(item.id)
}

type Steps = smallvec::SmallVec<[u8; 4]>;

/// An artifact the Rock pulls. An Automaton is one too, though it's stored as a unit.
struct Pulled {
    id: u16,
    /// What it's pulled together with. The Rock's controller picks 1 step for them all.
    leader: u16,
    /// Its row in `artifacts`, or None for an Automaton.
    slot: Option<usize>,
    /// The unit that moves: the bearer, or the Automaton itself.
    unit: Option<u16>,
    at: Loc,
    steps: Steps,
}

/// Whether the Rock can move this unit at all.
fn can_be_pulled(state: &GameState, controller: PlayerId, unit: &Unit) -> bool {
    !unit.marked_for_death && unit.cage().is_none()
        && !protected_from_forced_move(state, controller, unit)
        && !crate::catalog::minion_flights::in_belly(state, unit)
}

/// Everything that `rock` pulls, by ID.
fn pulled(state: &GameState, rock: &Artifact, rule: ArtifactPull, controller: PlayerId) -> smallvec::SmallVec<[Pulled; 8]> {
    let ArtifactPull::StepTowardSource { include_bearer, same_region } = rule;
    let terrain = state.terrain_masks();
    let mut items: smallvec::SmallVec<[Pulled; 8]> = state.units.iter()
        .filter(|unit| is_artifact(state, unit) && can_be_pulled(state, controller, unit))
        .filter_map(|unit| {
            let at = Loc { sq: unit.sq, region: unit.region };
            let mut steps = pull_steps(state, rock, same_region, at);
            steps.retain(|sq| forced::step_legal(state, unit, Loc { sq: *sq, region: at.region }, terrain));
            (!steps.is_empty()).then_some(Pulled { id: unit.id, leader: unit.id, slot: None, unit: Some(unit.id), at, steps })
        })
        .collect();
    for (slot, item) in state.artifacts.iter().enumerate() {
        if !include_bearer && item.carried_by.is_some() { continue; }
        let at = Loc { sq: item.sq, region: item.region };
        // Equipment goes wherever the Automaton that carries it is pulled.
        let automaton = items.iter().find(|other| Some(other.id) == item.carried_by && other.slot.is_none());
        let (leader, steps) = match automaton {
            Some(automaton) => (automaton.id, automaton.steps.clone()),
            None => (pull_leader(state, item), pull_steps(state, rock, same_region, at)),
        };
        if !steps.is_empty() {
            items.push(Pulled { id: item.id, leader, slot: Some(slot), unit: item.carried_by, at, steps });
        }
    }
    items.sort_unstable_by_key(|item| item.id);
    items
}

/// The next artifact with more than 1 equally near step, and those steps. The Rock's controller
/// chooses, as with other movement along equally short paths (Codex, Move).
pub(crate) fn next_pull_choice(
    state: &GameState, rock: &Artifact, rule: ArtifactPull, controller: PlayerId, chosen: &[(u16, u8)],
) -> Option<(u16, smallvec::SmallVec<[crate::ecs::turn::Choice; 4]>)> {
    // The reply names a step, so its artifact must be stable across slot reordering.
    pulled(state, rock, rule, controller).into_iter()
        .find(|item| item.leader == item.id && item.steps.len() > 1 && chosen.iter().all(|&(id, _)| id != item.id))
        .map(|item| (item.id, item.steps.into_iter().map(|sq| {
            crate::ecs::turn::Choice::Reply(crate::engine::Action::ChooseStep { dest: Some(Loc { sq, region: item.at.region }) })
        }).collect()))
}

pub(crate) fn pull_artifacts<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    rock: Artifact,
    rule: ArtifactPull,
    chosen: &[(u16, u8)],
    controller: PlayerId,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    let terrain = state.terrain_masks();

    // Plan from the original locations. Several carried items pull their bearer
    // together, and a blocked bearer cannot prevent the artifacts from moving.
    let mut items = Vec::new();
    let mut destinations: PerUnit<Option<Loc>> = smallvec::smallvec![None; state.units.len()];
    for item in pulled(state, &rock, rule, controller) {
        let picked = chosen.iter().find(|&&(id, sq)| id == item.leader && item.steps.contains(&sq)).map(|&(_, sq)| sq);
        let sq = picked.unwrap_or(item.steps[0]);
        if let Some(index) = item.unit.and_then(|id| state.unit_index(id)) {
            let unit = &state.units[index];
            let to = Loc {
                sq: geometry::translated_square(item.at.sq, sq, unit.sq),
                region: unit.region,
            };
            if forced::step_legal(state, unit, to, terrain) {
                destinations[index].get_or_insert(to);
            }
        }
        items.push((item, sq));
    }
    let eligible = Slots::of(&state.units, |unit| can_be_pulled(state, controller, unit));
    let walls = CrossingWalls::capture(state, terrain.wrap);
    let mut moves = relocate::plan_unit_displacements(state, &destinations, &eligible)
        .expect("checked artifact pulls")
        .commit();
    for (Pulled { id, slot, at, .. }, sq) in items {
        let row = slot.map(|slot| state.artifacts[slot]);
        if TRACE && let Some((card, controller)) = row.map(|item| (item.card, item.controller))
            .or_else(|| state.unit_index(id).map(|index| (state.units[index].card, state.units[index].controller)))
        {
            trace.push(TraceHit { card, controller, hook_kind: HookKind::ArtifactStep { from: at.sq, to: sq } });
        }
        // An Automaton moved with the other units.
        let (Some(slot), Some(item)) = (slot, row) else { continue };
        let to = Loc { sq, region: at.region };
        if state.artifacts[slot].sq != to.sq {
            state.artifacts[slot].carried_by = None;
            state.artifacts[slot].sq = to.sq;
            relocate::relocate_cage_prisoners(state, &item, to, &mut moves);
        }
    }
    state.refresh_ongoing_effects();
    AfterFire::pushed::<TRACE, R>(moves, walls, None, state, registry, trace);
}
