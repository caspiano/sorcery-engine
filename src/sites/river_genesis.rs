use smallvec::{SmallVec, smallvec};

use crate::cards::CardId;
use crate::ecs::prompt::PromptFrame;
use crate::effects::{EffectCtx, HookKind, ScriptRegistry, TraceHit};
use crate::engine::{Action, PromptReply, DeckChoice, SlotOrder, check_state_based_with};
use crate::state::{GameState, KnownDeckEnds, PlayerId, PlayerState};

#[derive(Clone, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) struct Look {
    player: PlayerId,
    card: CardId,
    source: CardId,
    resume_site_play: bool,
    prompt: PromptFrame<(), Action>,
    #[cfg_attr(feature = "ecs-replay", serde(skip_serializing_if = "Option::is_none"))]
    order: Option<DeckLook>,
}

impl Look {
    pub(crate) fn player(&self) -> PlayerId {
        self.player
    }

    pub(crate) fn actions(&self, player: PlayerId, out: &mut Vec<Action>) {
        out.extend_from_slice(self.prompt.choices(player));
    }

    pub(crate) fn source_for(&self, seat: PlayerId, reply: Action) -> Option<CardId> {
        self.prompt.choices(seat).contains(&reply).then_some(self.source)
    }

    pub(crate) fn seen(&self, player: PlayerId) -> Option<crate::ecs::observation::LookedDeck> {
        let order = self.order.as_ref().filter(|_| self.player == player)?;
        Some(crate::ecs::observation::LookedDeck {
            source: self.source,
            deck: order.rule.deck(),
            bottom_first: order.rule == OrderRule::RaiseBottomSpell,
            cards: order.cards.to_vec(),
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) enum OrderRule {
    OrderTopSpells,
    KeepTopSite,
    RaiseBottomSpell,
}

impl OrderRule {
    fn deck(self) -> DeckChoice {
        if self == Self::KeepTopSite {
            DeckChoice::Atlas
        } else {
            DeckChoice::Spellbook
        }
    }

    fn pool(self, seat: &PlayerState) -> SmallVec<[CardId; 4]> {
        match self {
            Self::OrderTopSpells => seat.spellbook.iter().rev().take(3).copied().collect(),
            Self::KeepTopSite => seat.atlas.iter().rev().take(4).copied().collect(),
            Self::RaiseBottomSpell => seat.spellbook.iter().take(3).copied().collect(),
        }
    }

    fn choices(self, count: u8) -> SmallVec<[Action; 4]> {
        if self != Self::OrderTopSpells {
            return (0..count)
                .map(|slot| Action::ChooseLookedDeckCard { slot })
                .collect();
        }
        SlotOrder::all(usize::from(count))
            .iter()
            .map(|&order| Action::ChooseDeckOrder { order })
            .collect()
    }
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
struct DeckLook {
    rule: OrderRule,
    cards: SmallVec<[CardId; 4]>,
}

impl DeckLook {
    fn resolve(self, seat: &mut PlayerState, action: Action) {
        let deck = self.rule.deck();
        let known_bottom = seat.known_deck_ends(deck).and_then(|ends| ends.bottom);
        let bottom = match (self.rule, action) {
            (OrderRule::OrderTopSpells, Action::ChooseDeckOrder { order }) => {
                let unchanged = seat.spellbook.len() - self.cards.len();
                for (destination, &source) in
                    seat.spellbook[unchanged..].iter_mut().rev().zip(order.as_slice())
                {
                    *destination = self.cards[usize::from(source)];
                }
                if unchanged == 0 {
                    seat.spellbook.first().copied()
                } else {
                    known_bottom
                }
            }
            (OrderRule::KeepTopSite, Action::ChooseLookedDeckCard { slot }) => {
                let keep = usize::from(slot);
                seat.atlas.truncate(seat.atlas.len() - self.cards.len());
                let bottomed = self
                    .cards
                    .iter()
                    .enumerate()
                    .rev()
                    .filter_map(|(i, &card)| (i != keep).then_some(card));
                seat.atlas.insert_many(0, bottomed);
                seat.atlas.push(self.cards[keep]);
                seat.atlas.first().copied()
            }
            (OrderRule::RaiseBottomSpell, Action::ChooseLookedDeckCard { slot }) => {
                let card = seat.spellbook.remove(usize::from(slot));
                seat.spellbook.push(card);
                seat.spellbook.first().copied()
            }
            _ => unreachable!("validated deck look"),
        };
        seat.note_private_deck_order(
            deck,
            KnownDeckEnds {
                top: seat.deck_top(deck),
                bottom,
            },
        );
    }
}

pub(crate) fn seasonal(card: CardId) -> bool {
    card.is_seasonal_river()
}

pub(crate) fn start<const TRACE: bool>(
    state: &mut GameState,
    ctx: &EffectCtx,
    resume_site_play: bool,
    trace: &mut Vec<TraceHit>,
) -> bool {
    let rule = ctx.source_card.deck_look_rule();
    if rule.is_none() && !seasonal(ctx.source_card) {
        return false;
    }
    let player = ctx.controller;
    if TRACE {
        trace.push(TraceHit {
            card: ctx.source_card,
            controller: player,
            hook_kind: HookKind::Genesis,
        });
    }
    if let Some(rule) = rule {
        let seat = &mut state.players[usize::from(player)];
        let cards = rule.pool(seat);
        match cards.as_slice() {
            [] => {}
            [_] => {
                seat.peek_deck_top(rule.deck());
            }
            [card, ..] => {
                let prompt = PromptFrame::open(state, player, (), rule.choices(cards.len() as u8));
                state.river_look = Some(Box::new(Look {
                    player,
                    card: *card,
                    source: ctx.source_card,
                    resume_site_play,
                    prompt,
                    order: Some(DeckLook {
                        rule,
                        cards,
                    }),
                }));
            }
        }
    } else {
        offer_bottom(state, player, ctx.source_card, resume_site_play);
    }
    true
}

pub(crate) fn offer_bottom(state: &mut GameState, player: PlayerId, source: CardId, resume_site_play: bool) {
    if let Some(card) = state.players[usize::from(player)].peek_deck_top(DeckChoice::Spellbook) {
        let prompt = PromptFrame::open(
            state,
            player,
            (),
            smallvec![
                Action::ChooseBottom { bottom: false },
                Action::ChooseBottom { bottom: true },
            ],
        );
        state.river_look = Some(Box::new(Look {
            player,
            card,
            source,
            resume_site_play,
            prompt,
            order: None,
        }));
    }
}

pub(crate) fn respond<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    PromptReply { player, action, registry, trace }: PromptReply<'_, TRACE, R>,
) -> Result<(), &'static str> {
    let pending = state.river_look.as_mut().expect("pending River choice");
    if pending.order.is_none() && !matches!(action, Action::ChooseBottom { .. }) {
        return Err("choose whether to keep the next spell");
    }
    let deck = &state.players[usize::from(pending.player)];
    let current = pending.order.as_ref().map_or_else(
        || deck.deck_top(DeckChoice::Spellbook) == Some(pending.card),
        |order| order.rule.pool(deck) == order.cards,
    );
    if player != pending.player() || !current || pending.prompt.accept(player, &action).is_err() {
        return Err(if pending.order.is_none() {
            "illegal top card choice"
        } else {
            "illegal deck look choice"
        });
    }
    let pending = state.river_look.take().unwrap();
    pending.prompt.finish();
    if let Some(order) = pending.order {
        order.resolve(&mut state.players[usize::from(player)], action);
    } else if let Action::ChooseBottom { bottom: true } = action {
        state.players[usize::from(player)].put_deck_top_on_bottom(DeckChoice::Spellbook);
    }
    if pending.resume_site_play {
        check_state_based_with::<TRACE, R>(state, registry, trace);
        crate::sites::play::finish_site_play::<TRACE, R>(state, registry, trace);
    }
    Ok(())
}
