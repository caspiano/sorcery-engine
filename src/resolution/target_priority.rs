//! Resolve precedence over legal bindings of the same declaration.
//! Keep caster, source, origin and unrelated abilities independent.
use crate::{
    ecs::geometry,
    engine::{Action, Activation, CastTarget, DisplaceTarget},
    grid::bit,
    state::GameState,
};
use smallvec::SmallVec;

fn binding(mut action: Action) -> Option<(Action, Option<u8>, Option<u16>)> {
    use Action::*;
    let (square, id) = match &mut action {
        CastMagic {
            target_sq,
            target_unit,
            ..
        }
        | ActivateAbility {
            ability: Activation::Printed { target_sq, target_unit, .. },
            ..
        } => (target_sq.take(), target_unit.take()),
        ActivateAbility {
            ability: Activation::DiscardAt { sq, .. } | Activation::LaunchAt { sq, .. },
            ..
        } => (Some(std::mem::take(sq)), None),
        ActivateAbility {
            ability: Activation::UnitAt { unit_id, at },
            ..
        } => {
            let sq = at.sq;
            *at = crate::grid::Loc { sq: 0, region: crate::grid::Region::Surface };
            (Some(sq), Some(std::mem::take(unit_id)))
        }
        ActivateAbility {
            ability: Activation::ThrowArtifact { target_id, .. } | Activation::WithUnit { target_id, .. },
            ..
        } => (None, Some(std::mem::take(target_id))),
        CastSiteMagic { target_sq, .. } | CastPlunderedSiteMagic { target_sq, .. } => {
            (target_sq.take(), None)
        }
        CastSpell { target, .. }
        | CastSpellFrom { target, .. }
        | CastBuriedMagic { target, .. }
        | CastCopiedMagic { target, .. } => match *target {
            CastTarget::Magic {
                target_sq,
                target_unit,
            } => {
                *target = CastTarget::Magic {
                    target_sq: None,
                    target_unit: None,
                };
                (target_sq, target_unit)
            }
            CastTarget::Displace(t) => {
                *target = CastTarget::Displace(DisplaceTarget::Artifact(0));
                match t {
                    DisplaceTarget::Artifact(id) | DisplaceTarget::Aura(id) => (None, Some(id)),
                    DisplaceTarget::Minion { unit_id, at } => (Some(at.sq), Some(unit_id)),
                }
            }
            _ => return None,
        },
        _ => return None,
    };
    (id.is_some() || square.is_some()).then_some((action, square, id))
}

fn sources(s: &GameState) -> impl Iterator<Item = (u16,u8,[u8;3])> + '_ {
    s.artifacts
        .iter()
        .filter_map(|a|{
            let crate::generated_rule_permissions::Interaction::TargetPriority{source,site,occupant}=a.card.interaction()? else{return None};
            (!s.artifact_silenced_by_acid_rain(a)).then_some((a.id,a.sq,[source,site,occupant]))
        })
}
pub(crate) fn applies(s: &GameState, a: Action) -> bool {
    sources(s).next().is_some() && binding(a).is_some()
}
pub(crate) fn filter(s: &GameState, actions: &mut Vec<Action>) {
    filter_as(s, actions, None);
}

/// `borrowed` names a unit that uses these abilities of another card.
pub(crate) fn filter_as(s: &GameState, actions: &mut Vec<Action>, borrowed: Option<(u16, crate::cards::CardId)>) {
    let live: SmallVec<[_; 2]> = sources(s).collect();
    if live.is_empty() {
        return;
    }
    let rank = |a: Action| {
        let (key, sq, id) = binding(a)?;
        if let Action::ActivateAbility { source_id, .. } = key {
            let card = borrowed
                .filter(|&(unit, _)| unit == source_id)
                .map(|(_, card)| card)
                .or_else(|| s.unit_index(source_id).map(|i| s.units[i].card))
                .or_else(|| {
                    s.artifacts
                        .iter()
                        .find(|a| a.id == source_id)
                        .map(|a| a.card)
                })?;
            if !card.has_targeted_ability() {
                return None;
            }
        }
        let level = live
            .iter()
            .map(|&(oak, site,[object,location,occupant])| {
                if id == Some(oak) {
                    object
                } else if id.is_none() && sq == Some(site) {
                    location
                } else if id.is_some_and(|id| {
                    s.unit_index(id)
                        .is_some_and(|i| geometry::occupied_squares(&s.units[i]) & bit(site) != 0)
                        || s.artifacts.iter().any(|a| a.id == id && a.sq == site)
                }) {
                    occupant
                } else {
                    0
                }
            })
            .max()?;
        Some((key, level))
    };
    let mut best: Vec<(Action, u8)> = vec![];
    for (key, level) in actions.iter().filter_map(|a| rank(*a)) {
        if let Some((_, old)) = best.iter_mut().find(|(k, _)| *k == key) {
            *old = (*old).max(level)
        } else {
            best.push((key, level))
        }
    }
    actions.retain(|&a| {
        rank(a).is_none_or(|(key, level)| !best.iter().any(|&(k, m)| k == key && m > level))
    });
}
