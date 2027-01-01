//! A cemetery cast at an ally's location. The offering stays through entry.
use super::{CastPrice, Paid, cast_origins, caster_cost, commit_permanent};
use crate::game::ActionError;
use crate::{
    ecs::geometry,
    effects::{ScriptRegistry, TraceHit},
    engine::{Action, CastSource},
    grid::bit,
    casting::minion::{self as minion_cast, LocationQuote},
    state::{GameState, PlayerId},
    summon::MinionEntry,
};

/// Grigori Rasputin's ability, also while Vivien the Enchantress has it in the cemetery.
fn inheritance(s: &GameState, card: crate::cards::CardId) -> Option<crate::generated_rule_permissions::Inheritance> {
    crate::catalog::borrowed_abilities::printed_rule(s, card, crate::cards::CardId::inheritance)
}

fn prepare(
    s: &GameState,
    p: PlayerId,
    a: Action,
) -> Result<(Paid, LocationQuote), ActionError> {
    let Action::CastByBanishment {
        cemetery_idx,
        caster_id,
        origin,
        ally,
        dest,
    } = a
    else {
        return Err(ActionError::RuleViolation("expected cemetery cast"));
    };
    let card = *s.controlled_cemetery(p)
        .get(cemetery_idx)
        .ok_or("invalid cemetery index")?;
    let crate::generated_rule_permissions::Inheritance::BanishAllyToCastHereWithPowerAndAbilities {evil_only}=inheritance(s, card).ok_or("illegal cemetery spell")?;
    if s.spell_prohibited(card) {
        return Err(ActionError::RuleViolation("illegal cemetery spell"));
    }
    let u = &s.units[s.unit_index(ally).ok_or("missing ally")?];
    if u.controller != p
        || u.is_avatar
        || u.marked_for_death
        || u.death_request.is_some()
        || (evil_only && !s.treats_as_evil(u, p))
        || !geometry::occupies(s, u, dest)
    {
        return Err(ActionError::RuleViolation("requires an Evil ally here"));
    }
    let terrain = s.terrain_masks();
    if minion_cast::effect_locations(s, p, card, &terrain)[dest.region as usize] & bit(dest.sq) == 0
    {
        return Err(ActionError::RuleViolation("illegal location"));
    }
    let (Some(slot), base) = caster_cost(s, p, card, caster_id, origin, Some(CastSource::Cemetery(cemetery_idx))).ok_or("invalid caster")?
    else {
        return Err(ActionError::RuleViolation("requires unit caster"));
    };
    if !cast_origins(s, &s.units[slot], card).any(|at| at == origin) {
        return Err(ActionError::RuleViolation("invalid origin"));
    }
    crate::casting::costs::validate(
        s,
        p,
        card,
        caster_id,
        Some(dest),
        None,
    )?;
    let threshold_met = s.thresholds_of(p).meets(card.def().thresholds)
        || crate::catalog::artifacts_avatars::mix_ignores_threshold(s, caster_id, card.def());
    let price = CastPrice {
        available: crate::casting::costs::budget_after_access(s, p, crate::collection::access_cost(s).into())
            .ok_or(ActionError::InsufficientResources("not enough mana for cemetery access"))?,
        base,
        threshold_met,
        caster: caster_id,
        offer: None,
    };
    let quote = price.for_minion(s, p, card, dest, &terrain, false)?;
    let entry =
        MinionEntry::inheriting(s, card, s.effective_cemetery_owner(p), p, dest, ally, u.card).map_err(|_| "invalid entry")?;
    Ok((
        Paid::Minion(
            entry,
            card,
            s.effective_cemetery_owner(p),
            dest,
            false,
            false,
        ),
        quote,
    ))
}

pub(crate) fn offer(s: &GameState, p: PlayerId, out: &mut Vec<Action>) {
    for (cemetery_idx, &card) in s.controlled_cemetery(p).iter().enumerate() {
        let Some(crate::generated_rule_permissions::Inheritance::BanishAllyToCastHereWithPowerAndAbilities {evil_only})=inheritance(s, card) else {continue};
        for caster in minion_cast::hand_casters(s, p) {
            for origin in cast_origins(s, caster, card) {
                for u in s
                    .units
                    .iter()
                    .filter(|u| u.controller == p && !u.is_avatar && (!evil_only || s.treats_as_evil(u,p)))
                {
                    for dest in geometry::locations(s, u) {
                        let a = Action::CastByBanishment {
                            cemetery_idx,
                            caster_id: caster.id,
                            origin,
                            ally: u.id,
                            dest,
                        };
                        if prepare(s, p, a).is_ok() {
                            out.push(a);
                        }
                    }
                }
            }
        }
    }
}
pub(crate) fn cast<const TRACE: bool, R: ScriptRegistry>(
    s: &mut GameState,
    p: PlayerId,
    a: Action,
    r: &R,
    trace: &mut Vec<TraceHit>,
) -> Result<(), ActionError> {
    let (paid, quote) = prepare(s, p, a)?;
    let Action::CastByBanishment {
        cemetery_idx,
        caster_id,
        dest,
        ..
    } = a
    else {
        unreachable!()
    };
    let owner = s.effective_cemetery_owner(p);
    let card = s.players[owner as usize].remove_cemetery_card(cemetery_idx, crate::access_fee::Fee::PAID);
    crate::catalog::special_actions::note_minion_cast(s, p, card, dest);
    s.record_mana_spent(p, crate::collection::access_cost(s).into());
    quote.pay_cast(s, p, card);
    commit_permanent::<TRACE, R>(s, p, card, caster_id, paid, r, trace);
    Ok(())
}
