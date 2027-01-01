//! Allocate distinct artifacts to minions before resolving destruction.
//! Choices are ordered by active seat, independently of realm storage order.
use crate::cards::CardId;
use crate::ecs::{geometry, prompt::PromptFrame};
use crate::effects::{EffectCtx, ScriptRegistry, TraceHit};
use crate::engine::{Action, PromptReply, check_state_based_with};
use crate::grid::{Loc, Region};
use crate::state::{GameState, PlayerId, Unit};
use smallvec::SmallVec;

type Ids = SmallVec<[u16; 4]>;
type Choices = SmallVec<[Action; 4]>;

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) struct Allocation {
    spell: crate::unit_magic::Resolving,
    pub(crate) source: CardId,
    remaining: Ids,
    selected: Ids,
    choosing_for: Option<u16>,
    amount: i16,
    /// "Its site" for each minion atop several.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "SmallVec::is_empty"))]
    sites: SmallVec<[(u16, u8); 1]>,
    skip_untap: bool,
}

pub(crate) type Prompt = PromptFrame<Allocation, Action>;

impl Allocation {
    pub(crate) fn start<const TRACE: bool, R: ScriptRegistry>(
        state: &mut GameState,
        spell: crate::unit_magic::Resolving,
        source: CardId,
        amount: i16,
        skip_untap: bool,
        registry: &R,
        trace: &mut Vec<TraceHit>,
    ) {
        let mut remaining = Ids::new();
        for seat in [state.active_player, 1 - state.active_player] {
            let first = remaining.len();
            remaining.extend(
                state
                    .units
                    .iter()
                    .filter(|u| !u.is_avatar && u.controller == seat)
                    .map(|u| u.id),
            );
            remaining[first..].sort_unstable();
        }
        Self {
            spell,
            source,
            remaining,
            selected: Ids::new(),
            choosing_for: None,
            amount,
            sites: SmallVec::new(),
            skip_untap,
        }
        .damage_sites::<TRACE, R>(state, registry, trace);
    }

    /// The site that `minion` is atop, or the one that its controller picked for a larger minion.
    fn site_of(&self, state: &GameState, minion: &Unit) -> Option<u8> {
        self.sites.iter().find(|(id, _)| *id == minion.id).map(|&(_, sq)| sq)
            .or_else(|| geometry::squares(geometry::sites_atop(state, minion)).next())
    }

    fn damage_sites<const TRACE: bool, R: ScriptRegistry>(
        self, state: &mut GameState, registry: &R, trace: &mut Vec<TraceHit>,
    ) {
        for &id in self.remaining.iter().filter(|&&id| self.sites.iter().all(|(other, _)| *other != id)) {
            let Some(minion) = state.live_unit(id) else { continue };
            let atop = geometry::sites_atop(state, &minion);
            if atop.count_ones() > 1 {
                let choices = geometry::squares(atop)
                    .map(|sq| Action::ChooseEntityAt { entity_id: id, at: Loc { sq, region: Region::Surface } })
                    .collect();
                self.ask(state, minion.controller, choices);
                return;
            }
        }
        // Collect every source before the first damage packet. State-based
        // processing waits until the whole effect has finished.
        let mut dealers: SmallVec<[EffectCtx; 8]> = state.units.iter().filter(|u| !u.is_avatar)
            .filter_map(|u| self.site_of(state, u)
                .map(|sq| EffectCtx { sq, region: Region::Surface, ..EffectCtx::from_unit(u) }))
            .collect();
        dealers.sort_unstable_by_key(|dealer| dealer.source_unit);
        // Ward replaces the simultaneous batch, even when several
        // minions hit the same site. Other replacements see each packet.
        let mut protected = 0;
        for dealer in dealers {
            let sq = dealer.sq;
            let square = crate::grid::bit(sq);
            if protected & square != 0 {
                continue;
            }
            if state.sites[usize::from(sq)].is_some_and(|site| site.ward) {
                protected |= square;
            }
            crate::effects::damage_site(state, sq, self.amount, &dealer);
        }
        self.advance::<TRACE, R>(state, registry, trace);
    }

    fn available(&self, state: &GameState, id: u16) -> Ids {
        let Some(index) = state.unit_index(id) else {
            return Ids::new();
        };
        let minion = &state.units[index];
        let picked = self.sites.iter().find(|(id, _)| *id == minion.id).map(|&(_, sq)| sq);
        let there = |at: Loc| geometry::occupies(state, minion, at)
            && picked.is_none_or(|sq| at == Loc { sq, region: Region::Surface });
        state
            .artifacts
            .iter()
            .filter(|a| !self.selected.contains(&a.id) && there(Loc { sq: a.sq, region: a.region }))
            .map(|a| a.id)
            .chain(crate::catalog::zone_choices::artifact_units_where(state, there)
                .into_iter().filter(|id| !self.selected.contains(id)))
            .collect()
    }

    fn assign(&mut self, id: u16, artifact: u16) {
        self.remaining.retain(|other| *other != id);
        self.selected.push(artifact);
        self.choosing_for = None;
    }

    fn ask(self, state: &mut GameState, seat: PlayerId, choices: Choices) {
        state.spell_prompts.artifact_allocation =
            Some(Box::new(PromptFrame::open(state, seat, self, choices)));
    }

    fn advance<const TRACE: bool, R: ScriptRegistry>(
        mut self,
        state: &mut GameState,
        registry: &R,
        trace: &mut Vec<TraceHit>,
    ) {
        // A minion can die while another choice is open.
        self.remaining.retain(|id| state.unit_index(*id).is_some());
        self.choosing_for = self.choosing_for.filter(|id| self.remaining.contains(id));
        while let Some(id) = self
            .choosing_for
            .or_else(|| self.remaining.first().copied())
        {
            let candidates = self.available(state, id);
            // With no distinct artifact left, choosing an already marked
            // object again cannot change the simultaneous destruction set.
            if candidates.is_empty() {
                self.remaining.retain(|other| *other != id);
                self.choosing_for = None;
                continue;
            }
            let seat = state.units[state.unit_index(id).unwrap()].controller;
            if self.choosing_for.is_none() {
                // Order matters only for minions with overlapping but
                // different domains, e.g. a minion occupying several sites.
                let mut sources = Choices::new();
                for &other in &self.remaining {
                    if state.units[state.unit_index(other).unwrap()].controller != seat {
                        break;
                    }
                    let other_choices = self.available(state, other);
                    if other_choices != candidates
                        && other_choices.iter().any(|art| candidates.contains(art))
                    {
                        sources.push(Action::ChooseUnit { unit_id: other });
                    }
                }
                if !sources.is_empty() {
                    sources.insert(0, Action::ChooseUnit { unit_id: id });
                    self.ask(state, seat, sources);
                    return;
                }
            }
            if candidates.len() == 1 {
                self.assign(id, candidates[0]);
                continue;
            }
            self.choosing_for = Some(id);
            let choices = candidates
                .into_iter()
                .map(|artifact_id| Action::ChooseArtifact {
                    artifact_id: Some(artifact_id),
                })
                .collect();
            self.ask(state, seat, choices);
            return;
        }
        crate::ecs::lifecycle::destroy_artifacts(state, &self.selected);
        for &id in &self.selected {
            crate::effects::kill_unit_id(state, id);
        }
        for i in 0..state.units.len() {
            if !state.units[i].is_avatar {
                state.units[i].tapped = true;
                if self.skip_untap && !state.unit_cannot_be_modified(&state.units[i]) {
                    state.units[i].skip_untap = true;
                }
            }
        }
        state.refresh_ongoing_effects();
        check_state_based_with::<TRACE, R>(state, registry, trace);
        self.spell.end(state);
    }

    pub(crate) fn respond<const TRACE: bool, R: ScriptRegistry>(
        state: &mut GameState,
        PromptReply { player: seat, action, registry, trace }: PromptReply<'_, TRACE, R>,
    ) -> Result<(), &'static str> {
        let slot = &mut state.spell_prompts.artifact_allocation;
        slot.as_mut()
            .ok_or("no artifact allocation pending")?
            .accept(seat, &action)
            .map_err(|_| "choose an available artifact for this minion")?;
        let mut selection = slot.take().unwrap().finish();
        match action {
            Action::ChooseUnit { unit_id } => selection.choosing_for = Some(unit_id),
            Action::ChooseArtifact {
                artifact_id: Some(id),
            } => selection.assign(selection.choosing_for.unwrap(), id),
            Action::ChooseEntityAt { entity_id, at } => {
                selection.sites.push((entity_id, at.sq));
                selection.damage_sites::<TRACE, R>(state, registry, trace);
                return Ok(());
            }
            _ => unreachable!("accepted reply must belong to the active artifact selection"),
        }
        selection.advance::<TRACE, R>(state, registry, trace);
        Ok(())
    }
}
