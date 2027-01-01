use crate::access_fee::Fee;
use crate::cards::{CardId, CardType, Rarity};
use crate::effects::{EffectCtx, HookKind, ScriptRegistry, TraceHit};
use crate::engine::{Action, PromptReply, check_state_based_with};
use crate::generated_cards::CARDS;
use crate::ongoing::{minions, tribes::{Beast, Mortal}};
use crate::state::{GameState, PlayerId, PlayerState};
use crate::summon::{Arrival, EntryBatch};
use crate::unit_magic::FinalZone;

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) enum Filter {
    Ordinary,
    ExceptionalMortal,
    CheapArtifact,
    AssortedAnimals { remaining: u16 },
    /// A spell of at most this rarity rank, where 0 accepts nothing and 1 is Ordinary.
    AtMostRarity(u8),
}

impl Filter {
    fn accepts(self, card: CardId) -> bool {
        let Some(def) = CARDS.get(usize::from(card.0)) else {
            return false;
        };
        match self {
            Self::Ordinary => def.rarity == Rarity::Ordinary,
            Self::ExceptionalMortal => {
                def.rarity == Rarity::Exceptional
                    && minions().matching(Mortal).accepts_printed(card)
            }
            Self::CheapArtifact => {
                def.card_type == CardType::Artifact && def.cost.is_some_and(|cost| cost <= 1)
            }
            Self::AssortedAnimals { remaining } => {
                minions().matching(Beast).accepts_printed(card)
                    && u16::from(def.cost.unwrap_or(0)) <= remaining
            }
            // Every card in a spellbook is a spell, and Magician's can hold sites.
            Self::AtMostRarity(rank) => crate::catalog::cast_costs::rarity_rank(def.rarity) <= rank,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SearchRule {
    DistinctBeastsUpToCostX,
    ExceptionalMortal,
    CheapArtifact,
    LimitOpponentSearchTop { count: usize },
}

pub(crate) fn has_genesis(card: CardId) -> bool {
    card.search_rule() == Some(SearchRule::CheapArtifact)
}

/// The cards of `player`'s own spellbook that `player` may search.
pub(crate) fn searchable(state: &GameState, player: PlayerId) -> &[CardId] {
    searchable_of(state, player, player)
}

/// The cards of `owner`'s spellbook that `searcher` may search. Every search routes through here:
/// an opponent of an active Haystack's controller sees only the top cards of any deck.
pub(crate) fn searchable_of(state: &GameState, searcher: PlayerId, owner: PlayerId) -> &[CardId] {
    let spellbook = &state.players[usize::from(owner)].spellbook;
    if let Some(limit) = state
        .sites
        .iter()
        .flatten()
        .filter(|site| {
            site.controller != searcher
                && !site.is_rubble
                && !state.site_is_silenced(site.sq)
                && !state.acid_rain_at(site.sq)
        })
        .filter_map(|site| match site.card.search_rule() {
            Some(SearchRule::LimitOpponentSearchTop { count }) => Some(count),
            _ => None,
        })
        .min()
    {
        &spellbook[spellbook.len().saturating_sub(limit)..]
    } else {
        spellbook
    }
}

/// How many of the top `n` spellbook cards of `owner` `searcher` may search.
pub(crate) fn searchable_top(state: &GameState, searcher: PlayerId, owner: PlayerId, n: usize) -> usize {
    searchable_of(state, searcher, owner).len().min(n)
}

/// Complete a top-to-bottom transfer when all orders are equivalent. Until
/// then, the caller offers the next selection within the shrinking window.
pub(crate) fn bottom_if_unambiguous(seat: &mut PlayerState, count: u8) -> bool {
    seat.forget_spellbook_order();
    let count = usize::from(count);
    let start = seat.spellbook.len() - count;
    if seat.spellbook[start..].windows(2).any(|pair| pair[0] != pair[1]) {
        return false;
    }
    seat.spellbook.rotate_right(count);
    true
}

#[cfg(test)]
fn choices(spellbook: &[CardId]) -> impl Iterator<Item = Option<CardId>> + '_ {
    eligible(spellbook, Filter::Ordinary)
}

fn eligible(spellbook: &[CardId], filter: Filter) -> impl Iterator<Item = Option<CardId>> + '_ {
    spellbook
        .iter()
        .enumerate()
        .filter_map(move |(index, &card)| {
            (filter.accepts(card) && !spellbook[..index].contains(&card)).then_some(Some(card))
        })
        .chain([None])
}

pub(crate) fn ordinary_choices(
    state: &GameState,
    player: PlayerId,
) -> impl Iterator<Item = Option<CardId>> + '_ {
    eligible(searchable(state, player), Filter::Ordinary)
}

fn assorted_choices<'a>(
    spellbook: &'a [CardId],
    remaining: u16,
    chosen: &'a [CardId],
) -> impl Iterator<Item = Option<CardId>> + 'a {
    let filter = Filter::AssortedAnimals { remaining };
    spellbook
        .iter()
        .enumerate()
        .filter_map(move |(index, &card)| {
            (filter.accepts(card)
                && !chosen.contains(&card)
                && !spellbook[..index].contains(&card))
            .then_some(Some(card))
        })
        .chain([None])
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) struct Filtered {
    pub(crate) player: PlayerId,
    pub(crate) filter: Filter,
    source: CardId,
    pub(crate) spell: Option<FinalZone>,
    pub(crate) entry: Option<Box<(EntryBatch, Option<Arrival>)>>,
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Vec::is_empty"))]
    chosen: Vec<CardId>,
}

pub(crate) fn start_assorted_animals<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    ctx: EffectCtx,
    x: u16,
    spell: Option<FinalZone>,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    start::<TRACE, R>(state, ctx, Filter::AssortedAnimals { remaining: x }, spell, registry, trace);
}

pub(crate) fn start<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    ctx: EffectCtx,
    filter: Filter,
    spell: Option<FinalZone>,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    let cast = spell.is_some() || matches!(filter, Filter::AssortedAnimals { .. });
    TraceHit::record::<TRACE>(trace, ctx.source_card, ctx.controller, if cast { HookKind::Cast } else { HookKind::Genesis });
    let search = Filtered {
        player: ctx.controller,
        source: ctx.source_card,
        filter,
        spell,
        entry: None,
        chosen: Vec::new(),
    };
    let deck = searchable(state, search.player);
    let choices: Vec<_> = match filter {
        Filter::AssortedAnimals { remaining } => assorted_choices(deck, remaining, &search.chosen).collect(),
        _ => eligible(deck, filter).collect(),
    };
    if choices.first().is_some_and(Option::is_some) {
        state.pending_search = Some(Box::new(crate::ecs::program::SearchDecision::filtered(
            state, search, choices,
        )));
    } else {
        search.finish::<TRACE, R>(state, None, registry, trace);
    }
}

pub(crate) fn cancel(state: &mut GameState) {
    if let Some(zone) = state
        .pending_search
        .take()
        .and_then(|mut pending| pending.search()?.spell)
    {
        zone.transfer(state);
    }
}

impl Filtered {
    pub(crate) fn finish<const TRACE: bool, R: ScriptRegistry>(
        mut self,
        state: &mut GameState,
        selection: Option<Selection>,
        registry: &R,
        trace: &mut Vec<TraceHit>,
    ) {
        if let Filter::AssortedAnimals { remaining } = self.filter {
            if let Some(Selection { index }) = selection {
                let card = state.players[usize::from(self.player)].spellbook[index];
                let cost = u16::from(card.def().cost.unwrap_or(0));
                let next_remaining = remaining.saturating_sub(cost);
                self.chosen.push(card);
                self.filter = Filter::AssortedAnimals {
                    remaining: next_remaining,
                };
                let choices: Vec<_> = assorted_choices(
                    searchable(state, self.player),
                    next_remaining,
                    &self.chosen,
                )
                .collect();
                if choices.first().is_some_and(Option::is_some) {
                    state.pending_search = Some(Box::new(
                        crate::ecs::program::SearchDecision::filtered(state, self, choices),
                    ));
                    return;
                }
            }
            for card in self.chosen {
                let candidates = searchable(state, self.player);
                if let Some(pos) = candidates.iter().position(|&c| c == card) {
                    let offset = state.players[usize::from(self.player)].spellbook.len()
                        - candidates.len();
                    let card = state.players[usize::from(self.player)]
                        .spellbook
                        .remove(pos + offset);
                    state.players[usize::from(self.player)].reveal_into_hand(card);
                    if TRACE {
                        trace.push(TraceHit {
                            card,
                            controller: self.player,
                            hook_kind: HookKind::SearchReveal {
                                source: self.source,
                            },
                        });
                    }
                }
            }
            shuffle(state, self.player);
        } else {
            commit_source::<TRACE>(state, self.player, self.source, selection, trace);
        }
        if let Some(zone) = self.spell {
            zone.transfer(state);
        }
        if let Some(entry) = self.entry {
            let (batch, arrival) = *entry;
            batch.after_genesis::<TRACE, R>(arrival, state, registry, trace);
        } else if self.spell.is_some() {
            check_state_based_with::<TRACE, R>(state, registry, trace);
        }
    }
}

pub(crate) fn actions(state: &GameState, player: PlayerId, out: &mut Vec<Action>) {
    if let Some(prompt) = &state.pending_search {
        out.extend(prompt.choices(player).iter().map(|&card| Action::ChooseCard { card }));
    }
}

pub(crate) fn respond<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    PromptReply { player, action, registry, trace }: PromptReply<'_, TRACE, R>,
) -> Result<(), &'static str> {
    let prompt = state.pending_search.as_ref().expect("pending search");
    if prompt.chooser() != player {
        return Err("waiting for the searching player");
    }
    let Action::ChooseCard { card } = action else {
        return Err("choose a matching spellbook card or fail to find");
    };
    let selection = if let Some(card) = card {
        if !prompt.filter().accepts(card) {
            return Err("card does not match search");
        }
        let candidates = searchable(state, player);
        let index = candidates
            .iter()
            .position(|&candidate| candidate == card)
            .ok_or("card not in spellbook")?;
        let offset = state.players[usize::from(player)].spellbook.len() - candidates.len();
        Some(Selection { index: index + offset })
    } else {
        None
    };
    prompt.validate(player, card)?;
    state
        .pending_search
        .take()
        .expect("validated search")
        .resume::<TRACE, R>(state, selection, registry, trace);
    Ok(())
}

// Replies identify a printing. Only the copy in the pile supplies marks and archive identity.
pub(crate) struct Selection {
    index: usize,
}

pub(crate) fn commit_source<const TRACE: bool>(
    state: &mut GameState,
    player: PlayerId,
    source: CardId,
    selection: Option<Selection>,
    trace: &mut Vec<TraceHit>,
) {
    if let Some(Selection { index }) = selection {
        let card = state.players[usize::from(player)].spellbook.remove(index);
        state.players[usize::from(player)].reveal_into_hand(card);
        if TRACE {
            trace.push(TraceHit {
                card,
                controller: player,
                hook_kind: HookKind::SearchReveal { source },
            });
        }
    }
    shuffle(state, player);
}

pub(crate) fn shuffle(state: &mut GameState, player: PlayerId) {
    state.players[usize::from(player)].forget_spellbook_order();
    let mut spellbook = std::mem::take(&mut state.players[usize::from(player)].spellbook);
    state.shuffle(&mut spellbook);
    state.players[usize::from(player)].spellbook = spellbook;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::card_by_name;
    use crate::engine::{DeckSpec, create_game_with_first};
    use proptest::prelude::*;
    use std::collections::HashSet;

    proptest! {
        #[test]
        fn ordinary_search_preserves_first_occurrence_order_and_card_counts(
            pile in prop::collection::vec(0usize..5, 0..=24),
            picked in prop::option::of(0usize..3),
        ) {
            let cards = ["Bone Spear", "Bosk Troll", "Field Laborers", "Yog-Sothoth", "The Apex of Babel"]
                .map(|name| card_by_name(name).unwrap());
            let eligible = &cards[..3];
            let spellbook: Vec<_> = pile.iter().map(|&index| cards[index]).collect();
            let mut seen = HashSet::new();
            let expected: Vec<_> = spellbook.iter().copied()
                .filter(|card| eligible.contains(card) && seen.insert(*card))
                .map(Some)
                .chain([None])
                .collect();
            prop_assert_eq!(choices(&spellbook).collect::<Vec<_>>(), expected);

            let chosen = picked.and_then(|index| eligible.get(index).copied())
                .filter(|card| spellbook.contains(card));
            let selection = chosen.map(|card| Selection {
                index: spellbook.iter().position(|candidate| *candidate == card).unwrap(),
            });
            let deck = || DeckSpec {
                collection: Vec::new(),
                avatar: card_by_name("Avatar of Earth").unwrap(),
                spellbook: Vec::new(),
                atlas: Vec::new(),
            };
            let mut state = create_game_with_first([deck(), deck()], 1, 0);
            state.players[0].spellbook.extend_from_slice(&spellbook);
            commit_source::<false>(
                &mut state, 0, card_by_name("Common Sense").unwrap(), selection, &mut Vec::new(),
            );
            prop_assert_eq!(state.players[0].hand.as_slice(), chosen.as_slice());
            for card in cards {
                let before = spellbook.iter().filter(|&&id| id == card).count();
                let after = state.players[0].spellbook.iter().filter(|&&id| id == card).count();
                prop_assert_eq!(after, before - usize::from(chosen == Some(card)));
            }
        }
    }
}

pub(crate) fn spell_names() -> impl Iterator<Item = Action> {
    CARDS.iter().filter(|def| !def.is_token && matches!(def.card_type,
        CardType::Minion | CardType::Magic | CardType::Artifact | CardType::Aura))
        .map(|def| Action::ChooseCard { card: Some(CardId(def.id)) })
}

pub(crate) fn banish_named(state: &mut GameState, searcher: PlayerId, owner: PlayerId, named: CardId, cemetery: Option<Fee>) {
    let seat = &mut state.players[usize::from(owner)];
    while let Some(index) = seat.hand.iter().position(|&card| card == named) {
        let card = seat.remove_hand_card(index);
        seat.banished.push(card);
    }
    let pile = state.effective_cemetery_owner(owner);
    if let Some(fee) = cemetery
        && !crate::catalog::site_triggers::cemetery_protected_from_opponent(state, pile, searcher)
    {
        state.players[usize::from(pile)].banish_cemetery_where(fee, |card| card == named);
    }
    // Only the cards the caster may search are found: Haystack limits an opponent to the top three.
    let searched = crate::search::searchable_of(state, searcher, owner).len();
    crate::revelation::searched(state,searcher,owner);
    let seat = &mut state.players[usize::from(owner)];
    let before = seat.spellbook.len();
    let mut index = 0;
    seat.spellbook.retain(|card| {
        index += 1;
        if index > before - searched && *card == named {
            seat.banished.push(*card);
            false
        } else {
            true
        }
    });
    crate::search::shuffle(state, owner);
}

#[test]
fn printed_search_preserves_all_catalogue_candidates_and_cost_boundaries() {
    use crate::generated_cards::{MINION_TYPES, MORTAL_MINION_TYPE, BEAST_MINION_TYPE};
    for (id, def) in CARDS.iter().enumerate() {
        let card = CardId(id as u16);
        let types = MINION_TYPES[id];
        assert_eq!(Filter::ExceptionalMortal.accepts(card),
            def.rarity == Rarity::Exceptional && types & MORTAL_MINION_TYPE != 0, "{}", def.name);
        let cost = u16::from(def.cost.unwrap_or(0));
        for remaining in [0, cost.saturating_sub(1), cost, u16::MAX] {
            assert_eq!(Filter::AssortedAnimals { remaining }.accepts(card),
                types & BEAST_MINION_TYPE != 0 && cost <= remaining, "{}", def.name);
        }
    }
}
