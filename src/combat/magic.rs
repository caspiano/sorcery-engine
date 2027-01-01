use crate::engine::TopCast;
use crate::cards::CardId;
use crate::generated_rule_permissions::BattleRule;

#[derive(Clone,Copy,PartialEq,Eq)]
pub(crate) enum Window { AllyAttacked, AllyDefends }
pub(crate) fn window(card:CardId)->Option<Window>{
    match card.battle_rule(){
        Some(BattleRule::MoveAttackedAllyAdjacent)=>Some(Window::AllyAttacked),
        Some(BattleRule::BoostDefender{..})=>Some(Window::AllyDefends),
        _=>None
    }
}
use crate::effects::{EffectCtx, HookKind, TraceHit};
use crate::engine::{Action, CastSource, ResponseTarget};
use crate::grid::Loc;
use crate::casting::permanent::{artifact_caster, private_spells};
use crate::state::{GameState, PlayerId, Unit};

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) struct PaidResponse {
    pub(crate) card: CardId,
    pub(crate) owner: PlayerId,
    /// The copied effect shares the combat cursor and has no physical card to bury.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub(crate) copy_caster: Option<u16>,
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    caster: Option<u16>,
}

impl PaidResponse {
    pub(crate) fn finish(self, state: &mut GameState) {
        crate::unit_magic::FinalZone::resolved(self.card, self.owner, self.copy_caster.is_some())
            .by(self.copy_caster.or(self.caster))
            .transfer(state);
    }
}

fn unit_origin(state: &GameState, player: PlayerId, card: CardId, caster: &Unit) -> Option<Loc> {
    (state.can_cast_spells(player, caster) && state.permits_cast(caster, card)).then_some(Loc {
        sq: caster.sq,
        region: caster.region,
    })
}

fn cost(
    state: &GameState,
    player: PlayerId,
    card: CardId,
    origin: Loc,
    caster: Option<&Unit>,
) -> Option<u16> {
    let def = card.def();
    if !state.thresholds_of(player).meets(def.thresholds) {
        return None;
    }
    let cost = crate::courts::cast_price(state, player, def, origin, caster).fixed();
    (state.available_mana(player) >= cost).then_some(cost)
}

pub(crate) fn attack_responses(
    state: &GameState,
    player: PlayerId,
) -> impl Iterator<Item = Action> + '_ {
    response_choices(state, player, Window::AllyAttacked)
        .map(|(source, caster_id)| Action::CastResponse {
            source,
            caster_id,
            target: ResponseTarget::AttackedAlly,
        })
}

pub(crate) fn response_choices<'a>(
    state: &'a GameState,
    player: PlayerId,
    required: Window,
) -> impl Iterator<Item = (CastSource, u16)> + 'a {
    let hand = state.players[player as usize]
        .hand
        .iter()
        .copied()
        .enumerate()
        .map(|(slot, card)| (CastSource::Hand(slot), card, None));
    let stolen = state
        .pith_spells
        .iter()
        .enumerate()
        .map(|(slot, spell)| (CastSource::Stolen(slot), spell.card, Some(spell.imp)));
    let ordinary = hand
        .chain(stolen)
        .filter(move |(_, card, _)| window(*card) == Some(required))
        .flat_map(move |(source, card, imp)| {
            state
                .units
                .iter()
                .filter(move |caster| {
                    imp.is_none_or(|id| id == caster.id)
                        && unit_origin(state, player, card, caster)
                            .and_then(|origin| cost(state, player, card, origin, Some(caster)))
                            .is_some()
                })
                .map(move |caster| (source, caster.id))
        });
    let private = state
        .private_spells
        .iter()
        .enumerate()
        .filter_map(move |(index, spell)| {
            if window(spell.card) != Some(required) {
                return None;
            }
            let caster_id = spell.caster;
            let card = PaidResponse {
                card: spell.card,
                owner: spell.owner,
                copy_caster: None,
                caster: None,
            };
            prepare(state, player, CastSource::Private(index), caster_id, card).ok()?;
            let slot = state.private_spells[..index]
                .iter()
                .filter(|held| held.caster == caster_id)
                .count();
            Some((CastSource::Private(slot), caster_id))
        });
    let top=state.units.iter().filter_map(move |caster| {
        let card=*state.players[player as usize].spellbook.last()?;
        if window(card)!=Some(required) || !crate::casting::permanent::top_reader(state,player,caster) {return None}
        let source=CastSource::SpellbookTop(TopCast::Card(card));
        plan_response(state,player,source,caster.id,required).ok()?;
        Some((source,caster.id))
    });
    ordinary.chain(private).chain(top)
}

pub(crate) struct CastPlan {
    spell: PaidResponse,
    player: PlayerId,
    source: CastSource,
    caster: Option<usize>,
    cost: u16,
    origin: Loc,
    caster_id: u16,
}

/// Resolve the same source, controller and window as a submitted response.
/// In particular, a guessed private slot must never identify a spell.
pub(crate) fn offered_response(
    state: &GameState, player: PlayerId, source: CastSource, caster_id: u16, target: ResponseTarget,
) -> Option<CardId> {
    let window = match target {
        ResponseTarget::AttackedAlly => Window::AllyAttacked,
        ResponseTarget::Defender(_) => Window::AllyDefends,
    };
    plan_response(state, player, source, caster_id, window).ok().map(|plan| plan.spell.card)
}

pub(crate) fn plan_response(
    state: &GameState,
    player: PlayerId,
    source: CastSource,
    caster_id: u16,
    required: Window,
) -> Result<CastPlan, &'static str> {
    let plan = || {
        let (source, spell) = match source {
            CastSource::Hand(index) => {
                let &card = state.players[usize::from(player)]
                    .hand
                    .get(index)
                    .ok_or("missing response spell")?;
                (
                    source,
                    PaidResponse {
                        card,
                        owner: player,
                        copy_caster: None,
                        caster: None,
                    },
                )
            }
            CastSource::Stolen(index) => {
                let spell = state
                    .pith_spells
                    .get(index)
                    .filter(|spell| spell.imp == caster_id)
                    .ok_or("missing stolen response spell")?;
                (
                    source,
                    PaidResponse {
                        card: spell.card,
                        owner: spell.owner,
                        copy_caster: None,
                        caster: None,
                    },
                )
            }
            CastSource::Private(slot) => {
                let (index, spell) = private_spells(state, caster_id)
                    .nth(slot)
                    .ok_or("missing private response spell")?;
                (
                    CastSource::Private(index),
                    PaidResponse {
                        card: spell.card,
                        owner: spell.owner,
                        copy_caster: None,
                        caster: None,
                    },
                )
            }
            CastSource::SpellbookTop(TopCast::Card(card)) if state.players[player as usize].spellbook.last()==Some(&card)
                && state.unit_index(caster_id).is_some_and(|i|crate::casting::permanent::top_reader(state,player,&state.units[i])) =>
                (source,PaidResponse{card,owner:player,copy_caster:None,caster:None}),
            _ => return Err("invalid combat spell source"),
        };
        if window(spell.card) != Some(required) {
            return Err("wrong spell for this combat response");
        }
        prepare(state, player, source, caster_id, spell)
    };
    plan().map_err(|error| {
        if matches!(source, CastSource::Private(_) | CastSource::Stolen(_)) {
            // Refusals cannot distinguish private slots from absent ones.
            "cannot cast the held combat spell"
        } else {
            error
        }
    })
}

fn prepare(
    state: &GameState,
    player: PlayerId,
    source: CastSource,
    caster_id: u16,
    spell: PaidResponse,
) -> Result<CastPlan, &'static str> {
    let caster = state.unit_index(caster_id);
    let unit = caster.map(|index| &state.units[index]);
    let origin = if let Some(unit) = unit {
        unit_origin(state, player, spell.card, unit)
    } else if matches!(source, CastSource::Private(_)) {
        artifact_caster(state, player, caster_id, spell.card).map(|artifact| Loc {
            sq: artifact.sq,
            region: artifact.region,
        })
    } else {
        None
    }
    .ok_or("illegal combat spellcaster")?;
    let cost =
        cost(state, player, spell.card, origin, unit).ok_or("cannot pay for the combat spell")?;
    Ok(CastPlan {
        spell,
        source,
        caster,
        player,
        cost,
        origin,
        caster_id,
    })
}

impl CastPlan {
    pub(crate) fn origin(&self) -> (EffectCtx, Option<u16>) {
        let source_unit = self.caster.map(|_| self.caster_id);
        (
            EffectCtx {
                source_card: self.spell.card,
                source_unit,
                controller: self.player,
                sq: self.origin.sq,
                region: self.origin.region,
                target_unit: None,
                target_sq: None,
            },
            source_unit.is_none().then_some(self.caster_id),
        )
    }

    pub(crate) fn commit<const TRACE: bool>(
        self,
        state: &mut GameState,
        trace: &mut Vec<TraceHit>,
    ) -> PaidResponse {
        match self.source {
            CastSource::Hand(slot) => {
                state.players[self.player as usize].remove_hand_card(slot);
            }
            CastSource::Stolen(slot) => {
                state.pith_spells.remove(slot);
            }
            CastSource::Private(slot) => {
                state.private_spells.remove(slot);
            }
            CastSource::SpellbookTop(TopCast::Card(_)) => {
                state.players[self.player as usize].take_spellbook_top().expect("validated top spell");
            }
            _ => unreachable!("validated combat spell source"),
        }
        state.record_mana_spent(self.player, self.cost);
        crate::courts::record_spell_cast(state, self.player, self.spell.card, self.caster);
        if TRACE {
            trace.push(TraceHit {
                card: self.spell.card,
                controller: self.player,
                hook_kind: HookKind::Cast,
            });
        }
        PaidResponse { caster: self.caster.map(|_| self.caster_id), ..self.spell }
    }
}
