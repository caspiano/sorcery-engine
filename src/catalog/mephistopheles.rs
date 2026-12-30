//! The same activated ability works on the replacement Avatar and on
//! Mephistopheles summoned directly as a minion.
use crate::cards::{CardId, CardType};
use crate::effects::{EffectCtx, ScriptRegistry, TraceHit};
use crate::engine::Action;
use crate::grid::{Loc, Region, adjacent_area, bit};
use crate::state::{GameState, PlayerId, Unit};
use crate::summon::{EffectEntries, EffectEntry, EntrySource, Origin};

fn available(unit: &Unit, player: PlayerId) -> bool {
    unit.controller == player
        && unit.card.summons_evil_from_hand()
        && !unit.is_disabled()
        && !unit.silenced
        && !unit.marked_for_death
        && unit.turn_actions & Unit::ACTIVATED == 0
}

fn destinations(state: &GameState, source: &Unit, card: CardId) -> [u32; 4] {
    let def = card.def();
    if def.cast_type() != CardType::Minion || !state.evil_in_hand(source.controller, card) {
        return [0; 4];
    }
    let adjacent = adjacent_area(source.sq, state.edges_connected());
    let terrain = state.terrain_masks();
    let mut masks = crate::casting::minion::effect_locations(state, source.controller, card, &terrain);
    masks[Region::Void as usize] = 0;
    masks.map(|m| m & adjacent)
}

pub(crate) fn offer(state: &GameState, player: PlayerId, out: &mut Vec<Action>) {
    if state.remaining_unit_slots() == 0 {
        return;
    }
    for source in state.units.iter().filter(|u| available(u, player)) {
        for (hand_idx, &card) in state.players[player as usize].hand.iter().enumerate() {
            for (region, mask) in crate::casting::minion::REGIONS
                .into_iter()
                .zip(destinations(state, source, card))
            {
                for sq in crate::ecs::geometry::squares(mask) {
                    out.push(Action::SummonEvil {
                        source_id: source.id,
                        hand_idx,
                        dest: Loc { sq, region },
                    });
                }
            }
        }
    }
}

pub(crate) fn summon<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    player: PlayerId,
    source_id: u16,
    hand_idx: usize,
    dest: Loc,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) -> Result<(), &'static str> {
    let illegal = "illegal Mephistopheles summon";
    let slot = state.unit_index(source_id).ok_or(illegal)?;
    let source = &state.units[slot];
    let card = *state.players[player as usize]
        .hand
        .get(hand_idx)
        .ok_or(illegal)?;
    if state.remaining_unit_slots() == 0
        || !available(source, player)
        || dest.sq as usize >= state.sites.len()
        || destinations(state, source, card)[dest.region as usize] & bit(dest.sq) == 0
    {
        return Err(illegal);
    }
    let ctx = EffectCtx::from_unit(source);
    state.units[slot].turn_actions |= Unit::ACTIVATED;
    state.units[slot].begin_interaction();
    state.players[player as usize].remove_hand_card(hand_idx);
    // This is a direct summon from hand. Resolve replacements and entry
    // choices before placing the minion, without casting a spell.
    let entry = EffectEntry::new(state, Origin::Hand, card, player, player, dest);
    EffectEntries::new(EntrySource::Effect(ctx), [entry]).resume::<TRACE, R>(state, registry, trace);
    Ok(())
}
