use crate::resolution::declared_draw::{self, Completion, Continuation};
use crate::ecs::prompt::PromptFrame;
use crate::effects::{HookKind, TraceHit};
use crate::grid::Loc;
use crate::movement::ForcedMoves;
use crate::state::{GameState, PlayerId};
use smallvec::SmallVec;

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) struct VaultOrder {
    pub(crate) controller: PlayerId,
    source: crate::cards::CardId,
    players: [PlayerId; 2],
}

#[derive(Clone, Debug)]
pub(crate) struct VaultOrderPrompt {
    frame: PromptFrame<VaultOrder, PlayerId>,
    caller: Option<Continuation>,
}

/// Simultaneous arrivals must choose an order before the first draw exists.
pub(crate) fn suspend(state: &mut GameState, caller: Continuation) -> bool {
    if let Some(order) = &mut state.vault_order {
        if order.caller.is_some() { return false; }
        order.caller = Some(caller);
    } else if let Some(draw) = &mut state.declared_draw {
        if draw.caller().is_some() { return false; }
        draw.suspend(caller);
    } else {
        return false;
    }
    true
}

pub(crate) fn cancel(state: &mut GameState) {
    if let Some(order) = state.vault_order.take()
        && let Some(caller) = &order.caller
    {
        caller.finish_canceled(state);
    }
}

impl VaultOrderPrompt {
    pub(crate) fn controller(&self) -> PlayerId {
        self.frame.chooser()
    }

    pub(crate) fn source_for(&self, seat: PlayerId, reply: crate::engine::Action) -> Option<crate::cards::CardId> {
        let crate::engine::Action::ChoosePlayer { player } = reply else { return None };
        self.frame.choices(seat).contains(&player).then_some(self.frame.continuation().source)
    }

    pub(crate) fn actions(&self, player: PlayerId, out: &mut Vec<crate::engine::Action>) {
        out.extend(
            self.frame
                .choices(player)
                .iter()
                .map(|&player| crate::engine::Action::ChoosePlayer { player }),
        );
    }
}

#[cfg(feature = "ecs-replay")]
impl serde::Serialize for VaultOrderPrompt {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(serde::Serialize)]
        struct Snapshot<'a> {
            #[serde(flatten)]
            order: VaultOrder,
            #[serde(skip_serializing_if = "Option::is_none")]
            caller: Option<&'a Continuation>,
            #[serde(skip_serializing_if = "Option::is_none")]
            frame: Option<&'a PromptFrame<VaultOrder, PlayerId>>,
        }
        Snapshot {
            order: self.frame.continuation(),
            caller: self.caller.as_ref(),
            frame: self.frame.archived(),
        }
        .serialize(serializer)
    }
}

pub(crate) fn respond(
    state: &mut GameState,
    controller: PlayerId,
    action: crate::engine::Action,
) -> Result<(), &'static str> {
    let prompt = state.vault_order.as_mut().expect("Vaults order pending");
    let crate::engine::Action::ChoosePlayer { player } = action else {
        return Err("choose which Vaults effect resolves first");
    };
    prompt
        .frame
        .accept(controller, &player)
        .map_err(|_| "illegal Vaults order")?;
    let prompt = state.vault_order.take().expect("accepted Vaults order");
    let order = prompt.frame.finish();
    declared_draw::start(state, player, order.source, reward(order.source).expect("claimed site"), Completion::SkipTurn);
    if let Some(caller) = prompt.caller {
        state.declared_draw.as_mut().expect("first Vaults draw").suspend(caller);
    }
    let other = if order.players[0] == player {
        order.players[1]
    } else {
        order.players[0]
    };
    declared_draw::start(state, other, order.source, reward(order.source).expect("claimed site"), Completion::SkipTurn);
    Ok(())
}

fn reward(card: crate::cards::CardId)->Option<u8>{
    let crate::generated_rule_permissions::SiteEvent::FirstAvatarStopDrawAndSkip{draw}=card.site_event()? else{return None};
    Some(draw)
}

fn claim<const TRACE: bool>(
    state: &mut GameState,
    sq: u8,
    players: &[PlayerId],
    trace: &mut Vec<TraceHit>,
) {
    let Some(site) = state.sites[sq as usize] else {
        return;
    };
    if reward(site.card).is_none() || site.vault_claimed || state.site_is_silenced(sq) {
        return;
    }
    state.sites[sq as usize].as_mut().unwrap().vault_claimed = true;
    if let [first, second] = players {
        if TRACE {
            trace.push(TraceHit {
                card: site.card,
                controller: site.controller,
                hook_kind: HookKind::SiteMovement,
            });
        }
        let order = VaultOrder {
            controller: site.controller,
            source: site.card,
            players: [*first, *second],
        };
        let frame = PromptFrame::open(
            state,
            order.controller,
            order,
            SmallVec::from_slice(&order.players),
        );
        state.vault_order = Some(Box::new(VaultOrderPrompt { frame, caller: None }));
        return;
    }
    for &player in players {
        if TRACE {
            trace.push(TraceHit {
                card: site.card,
                controller: site.controller,
                hook_kind: HookKind::SiteMovement,
            });
        }
        declared_draw::start(state, player, site.card, reward(site.card).expect("claimed site"), Completion::SkipTurn);
    }
}

pub(crate) fn stopped<const TRACE: bool>(
    state: &mut GameState,
    id: u16,
    from: Loc,
    to: Loc,
    trace: &mut Vec<TraceHit>,
) {
    if from == to {
        return;
    }
    crate::catalog::collection_access::on_units_stopped::<TRACE>(state, &[(id, to)], trace);
    let Some(unit) = state.unit_index(id).map(|index| state.units[index]) else {
        return;
    };
    if !unit.is_avatar || (unit.sq, unit.region) != (to.sq, to.region) {
        return;
    }
    claim::<TRACE>(state, to.sq, &[unit.controller], trace);
}

pub(crate) fn stopped_together<const TRACE: bool>(
    state: &mut GameState,
    moved: &ForcedMoves,
    trace: &mut Vec<TraceHit>,
) {
    let stops: SmallVec<[(u16, Loc); 4]> = moved
        .iter()
        .filter(|(unit, to)| (unit.sq, unit.region) != (to.sq, to.region))
        .map(|&(unit, to)| (unit.id, to))
        .collect();
    crate::catalog::collection_access::on_units_stopped::<TRACE>(state, &stops, trace);
    for &(unit, to) in moved {
        if !unit.is_avatar
            || (unit.sq, unit.region) == (to.sq, to.region)
            || state.unit_index(unit.id).is_none_or(|index| {
                (state.units[index].sq, state.units[index].region) != (to.sq, to.region)
            })
        {
            continue;
        }
        let players: SmallVec<[PlayerId; 2]> = moved
            .iter()
            .filter_map(|(other, dest)| {
                (other.is_avatar
                    && (other.sq, other.region) != (to.sq, to.region)
                    && *dest == to
                    && state.unit_index(other.id).is_some_and(|index| {
                        (state.units[index].sq, state.units[index].region) == (to.sq, to.region)
                    }))
                .then_some(other.controller)
            })
            .collect();
        claim::<TRACE>(state, to.sq, &players, trace);
    }
}
