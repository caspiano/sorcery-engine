use smallvec::SmallVec;

use crate::ecs::{interrupt::Window, prompt::PromptFrame, site_genesis::Occurrence};
use crate::effects::{EffectCtx, HookKind, ScriptRegistry, TraceHit, TrapAbility};
use crate::engine::{Action, PromptReply};
use crate::grid::{adjacent_area, bit};
use crate::sites::play::{finish_site_play, resolve_trap, trap_choices, trap_cost};
use crate::state::{GameState, Phase, PlayerId, Site};
use crate::storyline::Flow;

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) struct Reactivation {
    source: Occurrence,
    player: PlayerId,
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    choice: Option<PromptFrame<(), Action>>,
}

impl Reactivation {
    pub(crate) fn chooser(&self) -> Option<PlayerId> {
        self.choice.as_ref().map(|_| self.player)
    }

    pub(crate) fn actions(&self, player: PlayerId, out: &mut Vec<Action>) {
        if let Some(choice) = &self.choice {
            out.extend_from_slice(choice.choices(player));
        }
    }
}

fn activation(
    state: &GameState,
    player: PlayerId,
    adjacent: u32,
    source:crate::cards::CardId,
    mut site: Site,
    registry: &impl ScriptRegistry,
) -> Option<(Site, TrapAbility)> {
    if site.is_rubble || site.face_down.is_some() || adjacent & bit(site.sq) == 0 {
        return None;
    }
    let mut ability = crate::actions::enabled_trap(state, player, &site, site.card, registry)?;
    let crate::generated_rule_permissions::SiteEvent::ReactivateAdjacentTrap{discount}=source.site_event()? else{return None};
    ability.mana = ability.mana.saturating_sub(discount);
    if state.available_mana(player) < u16::from(ability.mana) {
        return None;
    }
    // Hooks query the choice-maker through this site description. Custody in the realm is unchanged.
    site.controller = player;
    Some((site, ability))
}

pub(crate) fn start<const TRACE: bool>(
    state: &mut GameState,
    ctx: &EffectCtx,
    registry: &impl ScriptRegistry,
    trace: &mut Vec<TraceHit>,
) -> bool {
    if !matches!(ctx.source_card.site_event(),Some(crate::generated_rule_permissions::SiteEvent::ReactivateAdjacentTrap{..})) {
        return false;
    }
    let Some(source) = state.sites[usize::from(ctx.sq)].filter(|site| site.card == ctx.source_card)
    else {
        return true;
    };
    let player = ctx.controller;
    if TRACE {
        trace.push(TraceHit {
            card: ctx.source_card,
            controller: player,
            hook_kind: HookKind::Genesis,
        });
    }
    let adjacent = adjacent_area(source.sq, state.edges_connected());
    let mut choices = SmallVec::<[Action; 4]>::new();
    for site in state.sites.iter().flatten().copied() {
        if let Some((site, ability)) = activation(state, player, adjacent, source.card, site, registry) {
            trap_choices(state, &site, ability, &mut |choice| choices.push(choice));
        }
    }
    if !choices.is_empty() {
        choices.push(Action::DeclineTrapReactivation);
        let choice = PromptFrame::open(state, player, (), choices);
        state.trap_reactivation = Some(Box::new(Reactivation {
            source: source.into(),
            player,
            choice: Some(choice),
        }));
    }
    true
}

pub(crate) fn respond<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    PromptReply { player, action, registry, trace }: PromptReply<'_, TRACE, R>,
) -> Result<(), &'static str> {
    let pending = state
        .trap_reactivation
        .as_ref()
        .expect("pending Trap reactivation");
    let choice = pending
        .choice
        .as_ref()
        .expect("pending reactivation choice");
    if !choice.choices(player).contains(&action) {
        return Err("illegal Trap reactivation choice");
    }
    let selected = match action {
        Action::DeclineTrapReactivation => None,
        Action::SpringTrap { sq, .. }
        | Action::SpringTrapAt { sq, .. }
        | Action::SpringDirectionalTrap { sq, .. }
        | Action::SpringTrapAlong { sq, .. } => {
            let src = pending.source.find(state).ok_or("Trapper's Rest is gone")?;
            let adjacent = adjacent_area(src.sq, state.edges_connected());
            let site = state
                .sites
                .get(usize::from(sq))
                .copied()
                .flatten()
                .ok_or("Trap is gone")?;
            let (site, ability) = activation(state, player, adjacent, src.card, site, registry)
                .ok_or("Trap cannot be reactivated")?;
            let mut valid = false;
            trap_choices(state, &site, ability, &mut |offered| {
                valid |= offered == action
            });
            if !valid {
                return Err("illegal Trap reactivation choice");
            }
            Some((site, ability))
        }
        _ => unreachable!("validated Trap reactivation choice"),
    };

    let pending = state
        .trap_reactivation
        .as_mut()
        .expect("validated Trap reactivation");
    let mut choice = pending
        .choice
        .take()
        .expect("validated reactivation choice");
    choice
        .accept(player, &action)
        .expect("validated reactivation reply");
    choice.finish();
    if let Some((site, ability)) = selected {
        state.record_mana_spent(player, trap_cost(state, &site, ability, action));
        resolve_trap(
            state,
            site.sq,
            site.card,
            ability.effect,
            PromptReply::<TRACE, R> {
                player,
                action,
                registry,
                trace,
            },
        );
    } else {
        crate::engine::check_state_based_with::<TRACE, R>(state, registry, trace);
    }
    Ok(())
}

/// Release the site-play continuation only after the selected Trap and its children settle.
pub(crate) fn resume<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    if state
        .trap_reactivation
        .as_ref()
        .is_none_or(|pending| pending.choice.is_some())
    {
        return;
    }
    if state.phase == Phase::Over
        || (state.death_flow.is_none() && Window::pending(state).is_none() && !state.waits_for_newer(Flow::Trap))
    {
        state.trap_reactivation = None;
        finish_site_play::<TRACE, R>(state, registry, trace);
    }
}
