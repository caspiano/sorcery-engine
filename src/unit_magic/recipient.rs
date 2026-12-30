//! Codex, Casting Magics. "An ally" is chosen as the effect resolves.
//! A quiet cast may combine payment and the choice in one action.

use super::{PreparedMagic, Resolution};
use crate::cards::CardId;
use crate::ecs::access::{AccessPayload, AccessPrompt};
use crate::ecs::geometry;
use crate::effects::{ScriptRegistry, TargetSpec, TraceHit};
use crate::engine::{Action, PromptReply, check_state_based_with, resolve_magic};
use crate::generated_cards::UNDEAD_MINION_TYPE;
use crate::generated_rule_permissions::{SpellPlan, targeted::Rule};
use crate::grid::{Loc, nearby_mask};
use crate::resolution::declared_draw::{self, Completion};
use crate::state::{GameState, PlayerId, Unit};

fn draws_first(card: CardId) -> bool {
    matches!(card.targeted(), Some((_, Rule::MovementAndDraw { .. })))
}

/// "Its site" takes one occupied square. A power or keyword change
/// affects the unit once, regardless of how many squares it occupies.
fn chooses_site(card: CardId) -> bool {
    use crate::generated_rule_permissions::immediate::ImmediateMagicRule::*;
    matches!(
        card.targeted(),
        Some((_, Rule::DestroyOccupiedSiteAndArtifacts))
    ) || matches!(
        card.immediate_magic_rule(),
        Some(
            WardAndTransformSite { .. }
                | StrikeAndTransformSite { .. }
                | StrikeSiteAndDamageNearby { .. }
        )
    )
}

impl TargetSpec {
    pub(crate) fn chooses_ally(self) -> bool {
        matches!(
            self,
            Self::AllyUnit | Self::AllyMinion | Self::EvilAllyUnit | Self::NearbyAlliedUndead
        )
    }

    pub(crate) fn offer_allied_cast(
        self,
        state: &GameState,
        caster: &Unit,
        card: CardId,
        mut add: impl FnMut(Option<u8>, Option<u16>),
    ) {
        let mut offered = false;
        if !draws_first(card) && !crate::casting::reactions::interrupts_choice(state, caster, card)
        {
            let origin = Loc {
                sq: caster.sq,
                region: caster.region,
            };
            self.allies(state, caster.controller, origin, card, |unit, at| {
                offered = true;
                let sq = at
                    .map(|at| at.sq)
                    .or_else(|| (self == Self::AllyUnit).then_some(unit.sq));
                add(sq, Some(unit.id));
            });
        }
        // The absence of an ally never prevents casting a non-targeted spell.
        if !offered {
            add(None, None);
        }
    }

    /// The same legal domain is used for the shortcut and the live choice.
    /// A spell acting at an ally's site can specify an occupied portion.
    fn allies(
        self,
        state: &GameState,
        player: PlayerId,
        origin: Loc,
        card: CardId,
        mut offer: impl FnMut(&Unit, Option<Loc>),
    ) {
        let regions = geometry::regions_at(state, origin);
        let site = chooses_site(card);
        for unit in &state.units {
            if unit.controller != player || state.unit_protected_from_non_unit(unit) {
                continue;
            }
            match self {
                Self::AllyUnit | Self::EvilAllyUnit => {
                    if self == Self::EvilAllyUnit && !state.treats_as_evil(unit, player) {
                        continue;
                    }
                    if site && unit.footprint.is_some() {
                        for at in geometry::locations(state, unit) {
                            if regions & geometry::regions_at(state, at) != 0 {
                                offer(unit, Some(at));
                            }
                        }
                    } else if geometry::shares_region(state, origin, unit) {
                        offer(unit, None);
                    }
                }
                Self::NearbyAlliedUndead
                    if !unit.is_avatar
                        && state.effective_minion_types(unit) & UNDEAD_MINION_TYPE != 0
                        && geometry::overlaps_area(
                            state,
                            unit,
                            origin,
                            nearby_mask(origin.sq, state.edges_connected()),
                        ) =>
                {
                    offer(unit, None)
                }
                Self::AllyMinion if !unit.is_avatar => offer(unit, None),
                // Overpower's native plan chooses any ally.
                Self::None => offer(unit, None),
                _ => {}
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) struct Recipient {
    magic: PreparedMagic,
    owner: PlayerId,
}

impl AccessPayload for Recipient {
    fn player(self) -> PlayerId {
        self.magic.ctx.controller
    }

    fn source(self, _state: &GameState) -> Option<CardId> {
        Some(self.magic.ctx.source_card)
    }

    fn actions(self, state: &GameState, player: PlayerId, mut offer: impl FnMut(Action)) {
        let ctx = self.magic.ctx;
        let origin = Loc {
            sq: ctx.sq,
            region: ctx.region,
        };
        let spec = crate::catalog::magic::target_spec(ctx.source_card);
        spec.allies(state, player, origin, ctx.source_card, |unit, portion| {
            if let Some(at) = portion {
                offer(Action::ChooseEntityAt {
                    entity_id: unit.id,
                    at,
                });
            } else {
                offer(Action::ChooseUnit { unit_id: unit.id });
            }
        });
    }
}

impl Recipient {
    pub(super) fn start<const TRACE: bool, R: ScriptRegistry>(
        magic: PreparedMagic,
        owner: PlayerId,
        state: &mut GameState,
        registry: &R,
        trace: &mut Vec<TraceHit>,
    ) {
        let recipient = Self { magic, owner };
        if draws_first(magic.ctx.source_card) {
            declared_draw::start(
                state,
                recipient.player(),
                magic.ctx.source_card,
                1,
                Completion::ChooseRecipient(Box::new(recipient)),
            );
            declared_draw::resume::<TRACE, R>(state, registry, trace);
        } else {
            recipient.choose::<TRACE, R>(state, registry, trace);
        }
    }

    pub(crate) fn choose<const TRACE: bool, R: ScriptRegistry>(
        self,
        state: &mut GameState,
        registry: &R,
        trace: &mut Vec<TraceHit>,
    ) {
        if let Some(prompt) = AccessPrompt::new_if(state, self, |choices| !choices.is_empty()) {
            state.spell_prompts.recipient = Some(prompt);
        } else {
            // Carry out independent instructions, e.g. "Draw a spell".
            self.resolve::<TRACE, R>(state, registry, trace);
        }
    }

    pub(crate) fn cancel(self, state: &mut GameState) {
        self.magic.cancel(state, self.owner);
    }

    pub(crate) fn respond<const TRACE: bool, R: ScriptRegistry>(
        state: &mut GameState,
        PromptReply {
            player,
            action,
            registry,
            trace,
        }: PromptReply<'_, TRACE, R>,
    ) -> Result<(), &'static str> {
        let (id, square) = match action {
            Action::ChooseUnit { unit_id } => (unit_id, None),
            Action::ChooseEntityAt { entity_id, at } => (entity_id, Some(at.sq)),
            _ => return Err("choose an ally"),
        };
        let mut choice = AccessPrompt::take_reply(
            &mut state.spell_prompts.recipient,
            player,
            action,
            "missing spell",
            "illegal ally choice",
        )?;
        choice.magic.ctx.target_unit = Some(id);
        choice.magic.ctx.target_sq = square;
        choice
            .magic
            .blessings
            .ward_chosen::<TRACE>(state, player, id, trace);
        choice.resolve::<TRACE, R>(state, registry, trace);
        Ok(())
    }

    fn resolve<const TRACE: bool, R: ScriptRegistry>(
        self,
        state: &mut GameState,
        registry: &R,
        trace: &mut Vec<TraceHit>,
    ) {
        match self.magic.resolution {
            Resolution::Spell { x } => {
                resolve_magic::<TRACE, R>(state, self.magic, self.owner, x, registry, trace)
            }
            Resolution::Overpower => {
                let ctx = self.magic.ctx;
                let Some(SpellPlan::AllyPowerThisTurn { power }) = ctx.source_card.spell_plan()
                else {
                    unreachable!("generated ally power plan");
                };
                if let Some(index) = ctx.target_unit.and_then(|id| state.unit_index(id))
                    && !state.unit_cannot_be_modified(&state.units[index])
                {
                    let unit = &mut state.units[index];
                    unit.temp_power = unit.temp_power.saturating_add(power);
                }
                check_state_based_with::<TRACE, R>(state, registry, trace);
                self.magic.final_zone(self.owner).after_deaths(state);
            }
            _ => unreachable!("no recipient choice for this plan"),
        }
    }
}
