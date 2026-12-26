use crate::engine::HandChoice;
use crate::cards::{CardId, CardType};
use crate::ecs::prompt::PromptFrame;
use crate::effects::{HookKind, ScriptRegistry, TraceHit, discard_at};
use crate::engine::{Action, check_state_based_with};
use crate::state::{GameState, PlayerId};
use crate::turn::order::TriggerOrder;
use smallvec::SmallVec;

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
enum Trigger {
    Discard { sq: u8, card: CardId },
    Dispel { aura_id: u16 },
}

impl Trigger {
    fn action(self) -> Action {
        match self {
            Self::Discard { sq, .. } => Action::OrderAttackedSite { sq },
            Self::Dispel { aura_id } => Action::OrderAttackedSiteAura { aura_id },
        }
    }
}

type AttackOrder = TriggerOrder<Trigger, 2>;

#[derive(Clone, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) struct Resolution {
    active: PlayerId,
    orders: [AttackOrder; 2],
    prompt: Option<PromptFrame<Option<CardId>, Action>>,
}

pub(crate) fn resolve<const TRACE: bool>(
    state: &mut GameState,
    sq: u8,
    trace: &mut Vec<TraceHit>,
) -> bool {
    let Some(site) = state.sites[usize::from(sq)].as_mut() else {
        return false;
    };
    let first_attack = !site.successfully_attacked;
    site.successfully_attacked = true;
    let site = *site;
    let mut orders = [AttackOrder::default(), AttackOrder::default()];
    if let Some(crate::generated_rule_permissions::SiteEngagement::DiscardSpellOnSuccess { first_only }) = site.card.site_engagement()
        && (!first_only || first_attack) && !state.site_is_silenced(sq) {
        orders[usize::from(site.controller)].push(Trigger::Discard {
            sq,
            card: site.card,
        });
    }
    for (aura_id, player) in crate::catalog::sylvan_splendor::attacked_site_sources(state, sq) {
        orders[usize::from(player)].push(Trigger::Dispel { aura_id });
    }
    Resolution {
        active: state.active_player,
        orders,
        prompt: None,
    }
    .advance::<TRACE>(state, trace)
}

impl Resolution {
    pub(crate) fn prompt(&self) -> &PromptFrame<Option<CardId>, Action> {
        self.prompt.as_ref().expect("successful attack prompt")
    }

    fn wait(
        mut self,
        state: &mut GameState,
        player: PlayerId,
        source: Option<CardId>,
        actions: SmallVec<[Action; 4]>,
    ) -> bool {
        self.prompt = Some(PromptFrame::open(state, player, source, actions));
        state.site_attack = Some(Box::new(self));
        true
    }

    fn advance<const TRACE: bool>(
        mut self,
        state: &mut GameState,
        trace: &mut Vec<TraceHit>,
    ) -> bool {
        for player in [self.active, 1 - self.active] {
            let order = &mut self.orders[usize::from(player)];
            if !order.complete_if_forced() {
                let actions = order
                    .remaining()
                    .iter()
                    .map(|trigger| trigger.action())
                    .collect();
                return self.wait(state, player, None, actions);
            }
        }
        for player in [1 - self.active, self.active] {
            while let Some(trigger) = self.orders[usize::from(player)].next_declared() {
                match trigger {
                    Trigger::Dispel { aura_id } => {
                        crate::catalog::sylvan_splendor::successfully_attacked::<TRACE>(
                            state, aura_id, player, trace,
                        );
                    }
                    Trigger::Discard { sq, card } => {
                        if TRACE {
                            trace.push(TraceHit {
                                card,
                                controller: player,
                                hook_kind: HookKind::SiteAttackTrigger { sq },
                            });
                        }
                        #[cfg(feature = "ecs-replay")]
                        crate::ecs::snapshot::clause_route(
                            card,
                            "Trigger",
                            "Native",
                            "site_attack::discard_spell",
                        );
                        let actions: SmallVec<[Action; 4]> = state.players[usize::from(player)]
                            .hand
                            .iter()
                            .enumerate()
                            .filter(|&(_, &card)| is_spell(card))
                            .map(|(slot, _)| Action::discard(slot))
                            .collect();
                        match actions.as_slice() {
                            [] => state.players[usize::from(player)].reveal_site_only_hand(),
                            [Action::ChooseHandCard { choice: HandChoice::Discard { hand_idx } }] => {
                                discard_spell::<TRACE>(state, player, *hand_idx, trace);
                            }
                            _ => return self.wait(state, player, Some(card), actions),
                        }
                    }
                }
            }
        }
        false
    }

    pub(crate) fn respond<const TRACE: bool, R: ScriptRegistry>(
        state: &mut GameState,
        player: PlayerId,
        action: Action,
        registry: &R,
        trace: &mut Vec<TraceHit>,
    ) -> Result<(), &'static str> {
        if let Action::ChooseHandCard { choice: HandChoice::Discard { hand_idx } } = action
            && !state
                .players
                .get(usize::from(player))
                .and_then(|seat| seat.hand.get(hand_idx))
                .is_some_and(|&card| is_spell(card))
        {
            return Err("choose a spell to discard");
        }
        let attack = state
            .site_attack
            .as_mut()
            .expect("successful attack resolution");
        attack
            .prompt
            .as_mut()
            .expect("successful attack prompt")
            .accept(player, &action)
            .map_err(|_| "illegal successful attack choice")?;
        let mut attack = *state
            .site_attack
            .take()
            .expect("successful attack resolution");
        attack
            .prompt
            .take()
            .expect("accepted successful attack prompt")
            .finish();
        match action {
            Action::ChooseHandCard { choice: HandChoice::Discard { hand_idx } } => {
                discard_spell::<TRACE>(state, player, hand_idx, trace);
            }
            _ => {
                attack.orders[usize::from(player)]
                    .choose(|trigger| trigger.action() == action)
                    .expect("declared successful attack trigger");
            }
        }
        if !attack.advance::<TRACE>(state, trace) {
            check_state_based_with::<TRACE, R>(state, registry, trace);
        }
        Ok(())
    }
}

fn is_spell(card: CardId) -> bool {
    !matches!(card.def().card_type, CardType::Site | CardType::Avatar)
}

fn discard_spell<const TRACE: bool>(
    state: &mut GameState,
    player: PlayerId,
    hand_idx: usize,
    trace: &mut Vec<TraceHit>,
) {
    let card = discard_at(state, player, hand_idx);
    if TRACE {
        trace.push(TraceHit {
            card,
            controller: player,
            hook_kind: HookKind::CardDiscard,
        });
    }
}
