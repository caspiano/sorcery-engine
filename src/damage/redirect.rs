//! Damage replacement, before per-source damage prevention.
//!
//! For each hit, the active player applies all of their redirections and amount
//! modifiers in an order they choose, then the other player does the same.

use crate::cards::CardId;
use crate::damage::modify::{self, DamageModifier, Modifiers, Origin};
use crate::effects::{ScriptRegistry, TraceHit};
use crate::engine::{Action, PromptReply, PreparedStrike};
use crate::state::{GameState, PlayerId, Unit};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub enum DamageRedirect {
    Printed { unit_id: u16 },
    /// One use of a redirect granted by this caster. Each caster's
    /// available grants are consumed independently for each recipient.
    Granted { unit_id: u16, caster: PlayerId },
}

impl DamageRedirect {
    fn unit_id(self) -> u16 {
        match self {
            Self::Printed { unit_id } | Self::Granted { unit_id, .. } => unit_id,
        }
    }
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) struct Hit {
    pub(crate) recipient: u16,
    /// The unit originally hit, before any redirection.
    pub(crate) struck: u16,
    pub(crate) amount: i16,
    /// Every amount modifier has been applied.
    pub(crate) settled: bool,
    pub(crate) redirected: bool,
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "std::ops::Not::not")
    )]
    pub(crate) draw_on_death: bool,
}

impl Hit {
    pub(crate) fn direct(recipient: u16, amount: i16) -> Self {
        Self {
            recipient,
            struck: recipient,
            amount,
            settled: false,
            redirected: false,
            draw_on_death: false,
        }
    }
}

#[derive(Clone, Copy)]
enum Range { Anywhere, Adjacent, Nearby }

#[derive(Clone, Copy)]
enum Recipient { Avatar, Ally, AvatarOrRoyalty }

#[derive(Clone, Copy)]
struct Rule {
    recipient: Recipient,
    range: Range,
    optional: bool,
    draw_on_death: bool,
}

impl Rule {
    fn required(recipient: Recipient, range: Range) -> Self {
        Self { recipient, range, optional: false, draw_on_death: false }
    }

    fn optional(recipient: Recipient, range: Range) -> Self {
        Self { optional: true, ..Self::required(recipient, range) }
    }

    fn draw_on_death(self) -> Self {
        Self { draw_on_death: true, ..self }
    }
}

#[path = "../generated/damage_redirect.rs"]
mod printed;

fn rule(unit: &Unit) -> Option<Rule> {
    if unit.silenced || unit.is_disabled() || unit.marked_for_death {
        return None;
    }
    printed::printed_redirection(unit.card)
}

fn printed_redirect(state: &GameState, source: &Unit, victim: &Unit) -> Option<Rule> {
    use crate::ecs::geometry::in_proximity;

    let allied = source.controller == victim.controller;
    let rule = rule(source)?;
    let eligible = match rule.recipient {
        Recipient::Avatar => allied && victim.is_avatar,
        Recipient::Ally => allied,
        Recipient::AvatarOrRoyalty => victim.is_avatar || printed::royalty(victim.card),
    };
    (eligible && match rule.range {
        Range::Anywhere => true,
        Range::Adjacent => in_proximity(state, source, victim, false),
        Range::Nearby => in_proximity(state, source, victim, true),
    }).then_some(rule)
}

fn faith_applies(state: &GameState, source: &Unit, victim: &Unit) -> bool {
    state.redirect_counts(source.id).is_some()
        && source.controller == victim.controller
        && crate::ecs::geometry::in_proximity(state, source, victim, true)
}

/// Whether a hit could need a player's decision before prevention.
pub(crate) fn has_replacements(state: &GameState) -> bool {
    modify::may_need_order(state) || state.units.iter().any(|unit| {
        rule(unit).is_some()
            || (state.redirect_counts(unit.id).is_some() && !unit.is_disabled() && !unit.marked_for_death)
    })
}

/// Whether a unit could take this damage instead, or an effect could change its amount.
pub(crate) fn may_replace(state: &GameState, recipient: u16, amount: i16) -> bool {
    amount > 0 && (modify::may_need_order(state) || state.unit_index(recipient).is_some_and(|index| {
        let victim = &state.units[index];
        state.units.iter().any(|unit| {
            unit.id != recipient && !unit.is_disabled() && !unit.marked_for_death
                && (printed_redirect(state, unit, victim).is_some() || faith_applies(state, unit, victim))
        })
    }))
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) enum After {
    Program(crate::ecs::program::ProgramFrame),
    Projectile {
        source: CardId,
        strike: Option<PreparedStrike>,
    },
    Combat(Box<crate::combat::PendingDamage>),
    Scripted {
        source: crate::damage::scripted::Source,
        after: crate::damage::scripted::Return,
    },
}

impl After {
    fn origin(&self, state: &GameState, hit: usize) -> Origin<'_> {
        use crate::damage::prevention::UnitSource;

        let effect = |source: Option<UnitSource>| Origin::effect(source.map(UnitSource::id));
        match self {
            Self::Program(frame) => effect(frame.damage_unit_source(state)),
            Self::Projectile { strike: Some(prepared), .. } => prepared.origin(),
            Self::Projectile { strike: None, .. } => effect(crate::combat::projectile::ability_source(state)),
            Self::Combat(combat) => combat.origin(hit),
            Self::Scripted { source, .. } => source.strike().map_or_else(|| effect(source.unit_source()), PreparedStrike::origin),
        }
    }
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) struct Redirect {
    after: After,
    hits: Vec<Hit>,
    cursor: usize,
    chooser: PlayerId,
    used: smallvec::SmallVec<[DamageRedirect; 4]>,
    applied: smallvec::SmallVec<[DamageModifier; 4]>,
    /// The chooser declined every remaining redirection of this hit.
    declined: bool,
}

/// What the chooser does next for the current hit.
enum Step {
    Ask,
    Redirect(Candidate),
    Settle(i16),
}

#[derive(Clone, Copy)]
struct Candidate {
    choice: DamageRedirect,
    optional: bool,
    draw_on_death: bool,
}

impl Redirect {
    pub(crate) fn scripted_return(&mut self) -> Option<&mut crate::damage::scripted::Return> {
        match &mut self.after {
            After::Scripted { after, .. } => Some(after),
            _ => None,
        }
    }

    pub(crate) fn start<const TRACE: bool, R: ScriptRegistry>(
        state: &mut GameState,
        hits: impl IntoIterator<Item = (u16, i16)>,
        after: After,
        registry: &R,
        trace: &mut Vec<TraceHit>,
    ) {
        let hits = hits
            .into_iter()
            .map(|(recipient, amount)| Hit::direct(recipient, amount))
            .collect();
        Self::new(state, after, hits).advance::<TRACE, R>(state, registry, trace);
    }

    fn new(state: &GameState, after: After, mut hits: Vec<Hit>) -> Self {
        // The active player's Avatar is asked about first, whoever sits where. Combat counts its hits by place.
        if !matches!(after, After::Combat(_)) {
            let own = |hit: &Hit| state.unit_index(hit.recipient).map(|slot| &state.units[slot])
                .filter(|unit| unit.is_avatar).map(|unit| unit.controller == state.active_player);
            let places: smallvec::SmallVec<[usize; 2]> = (0..hits.len()).filter(|&place| own(&hits[place]).is_some()).collect();
            let mut avatars: smallvec::SmallVec<[Hit; 2]> = places.iter().map(|&place| hits[place]).collect();
            avatars.sort_by_key(|hit| own(hit) != Some(true));
            for (place, hit) in places.into_iter().zip(avatars) { hits[place] = hit; }
        }
        Self {
            after,
            hits,
            cursor: 0,
            chooser: state.active_player,
            used: smallvec::SmallVec::new(),
            applied: smallvec::SmallVec::new(),
            declined: false,
        }
    }

    fn uncredited(state: &GameState, source: crate::damage::scripted::Source, hits: Vec<Hit>) -> Self {
        Self::new(state, After::Scripted { source, after: crate::damage::scripted::Return::Caller }, hits)
    }

    /// A non-unit source can continue its own sequence until a player must decide.
    pub(super) fn card_hits(
        state: &mut GameState, source: crate::damage::scripted::Source, hits: Vec<Hit>,
    ) -> Option<Vec<Hit>> {
        let mut pending = Self::uncredited(state, source, hits);
        if pending.run(state) {
            Some(pending.hits)
        } else {
            state.damage_redirect = Some(Box::new(pending));
            None
        }
    }

    /// Redirect and modify hits for a caller that cannot wait for a choice. What
    /// must happen does. Optional redirections are declined, and where several
    /// could apply the first in entry order does.
    pub(crate) fn immediately(
        state: &GameState, source: crate::damage::scripted::Source, hits: Vec<Hit>,
    ) -> Vec<Hit> {
        let mut pending = Self::uncredited(state, source, hits);
        while !pending.run(state) {
            let forced = pending.candidates(state)
                .filter(|candidate| !candidate.optional)
                .min_by_key(|candidate| candidate.choice.unit_id());
            if let Some(candidate) = forced {
                pending.select(candidate);
            } else if pending.candidates(state).next().is_some() {
                pending.declined = true;
            } else {
                // Only the order of the amount modifiers is open.
                let hit = &pending.hits[pending.cursor];
                let (low, high) = modify::bounds(hit.amount, &pending.modifiers(state));
                let own = state.unit_index(hit.recipient)
                    .is_some_and(|index| state.units[index].controller == pending.chooser);
                pending.hits[pending.cursor].amount = if own { low } else { high };
                pending.next_hit();
            }
        }
        pending.hits
    }

    pub(crate) fn player(&self) -> PlayerId {
        self.chooser
    }

    pub(crate) fn card(&self) -> Option<CardId> {
        match &self.after {
            After::Program(frame) => Some(frame.damage_source()),
            After::Projectile { source, .. } => Some(*source),
            After::Combat(_) => None,
            After::Scripted { source, after } => crate::damage::scripted::card(*source, after),
        }
    }

    fn candidates<'a>(&'a self, state: &'a GameState) -> impl Iterator<Item = Candidate> + 'a {
        let hit = self.hits[self.cursor];
        let victim = state
            .unit_index(hit.recipient)
            .map(|index| &state.units[index]);
        state.units.iter().flat_map(move |unit| {
            let Some(victim) = victim.filter(|victim| {
                hit.amount > 0
                    && !self.declined
                    && unit.id != victim.id
                    && unit.controller == self.chooser
                    && !unit.is_disabled()
                    && !unit.marked_for_death
            }) else {
                return [None; 3].into_iter().flatten();
            };
            let printed = DamageRedirect::Printed { unit_id: unit.id };
            let mut choices = [None; 3];
            if !self.used.contains(&printed)
                && let Some(rule) = printed_redirect(state, unit, victim)
            {
                choices[0] = Some(Candidate {
                    choice: printed,
                    optional: rule.optional,
                    draw_on_death: rule.draw_on_death,
                });
            }
            if faith_applies(state, unit, victim) {
                for (caster, grants) in state
                    .redirect_counts(unit.id)
                    .unwrap_or_default()
                    .into_iter()
                    .enumerate()
                {
                    let choice = DamageRedirect::Granted {
                        unit_id: unit.id,
                        caster: caster as PlayerId,
                    };
                    let used = self.used.iter().filter(|&&prior| prior == choice).count();
                    if used < usize::from(grants) {
                        choices[1 + caster] = Some(Candidate {
                            choice,
                            optional: false,
                            draw_on_death: false,
                        });
                    }
                }
            }
            choices.into_iter().flatten()
        })
    }

    /// Unused amount modifiers the chooser controls, if the hit went to `recipient`.
    fn modifiers_at(&self, state: &GameState, recipient: u16) -> Modifiers {
        // City of Souls transfers an existing site strike. Its damage has
        // already been modified at the site. Further redirections still apply.
        if matches!(self.after, After::Scripted { after: crate::damage::scripted::Return::SiteStrike { .. }, .. }) {
            return Modifiers::new();
        }
        let hit = Hit { recipient, ..self.hits[self.cursor] };
        let mut found = modify::collect(state, &hit, self.after.origin(state, self.cursor), self.chooser);
        for source in &self.applied {
            if let Some(index) = found.iter().position(|modifier| modifier.source == *source) {
                found.remove(index);
            }
        }
        found
    }

    fn modifiers(&self, state: &GameState) -> Modifiers {
        self.modifiers_at(state, self.hits[self.cursor].recipient)
    }

    /// Modifiers whose order matters. A redirection makes it matter when the
    /// new recipient would not take exactly the same modifiers.
    fn ordered_modifiers(&self, state: &GameState) -> Modifiers {
        let modifiers = self.modifiers(state);
        let mut candidates = self.candidates(state).peekable();
        let matters = if candidates.peek().is_none() {
            let (low, high) = modify::bounds(self.hits[self.cursor].amount, &modifiers);
            low != high
        } else {
            !modifiers.is_empty()
                && candidates.any(|candidate| self.modifiers_at(state, candidate.choice.unit_id()) != modifiers)
        };
        if matters { modifiers } else { Modifiers::new() }
    }

    fn step(&self, state: &GameState) -> Step {
        if !self.ordered_modifiers(state).is_empty() {
            return Step::Ask;
        }
        let mut candidates = self.candidates(state);
        match (candidates.next(), candidates.next()) {
            (None, _) => Step::Settle(
                modify::bounds(self.hits[self.cursor].amount, &self.modifiers(state)).0,
            ),
            (Some(candidate), None) if !candidate.optional => Step::Redirect(candidate),
            _ => Step::Ask,
        }
    }

    pub(crate) fn incoming(&self) -> (u16, i16) {
        let hit = self.hits[self.cursor];
        (hit.recipient, hit.amount)
    }

    pub(crate) fn actions(&self, state: &GameState, player: PlayerId, out: &mut Vec<Action>) {
        if player != self.chooser {
            return;
        }
        let (from, _) = self.incoming();
        let modifiers = self.ordered_modifiers(state);
        let mut mandatory = !modifiers.is_empty();
        for candidate in self.candidates(state) {
            mandatory |= !candidate.optional;
            out.push(Action::ChooseDamageRedirect {
                from,
                choice: Some(candidate.choice),
            });
        }
        for modifier in modifiers {
            out.push(Action::ChooseDamageModifier { unit_id: from, modifier: modifier.source });
        }
        if !mandatory {
            out.push(Action::ChooseDamageRedirect { from, choice: None });
        }
    }

    fn select(&mut self, candidate: Candidate) {
        self.used.push(candidate.choice);
        let hit = &mut self.hits[self.cursor];
        hit.recipient = candidate.choice.unit_id();
        hit.redirected = true;
        hit.draw_on_death = candidate.draw_on_death;
    }

    fn next_hit(&mut self) {
        self.used.clear();
        self.applied.clear();
        self.declined = false;
        self.cursor += 1;
    }

    /// Apply everything that needs no choice. False means a player must choose.
    fn run(&mut self, state: &GameState) -> bool {
        loop {
            if self.cursor == self.hits.len() {
                if self.chooser != state.active_player {
                    break;
                }
                self.chooser = 1 - self.chooser;
                self.cursor = 0;
            }
            if self.hits.is_empty() {
                break;
            }
            match self.step(state) {
                Step::Ask => return false,
                Step::Redirect(candidate) => self.select(candidate),
                Step::Settle(amount) => {
                    if self.hits[self.cursor].amount == 0 && amount > 0 {
                        // The new damage can now be redirected by this player.
                        let applied = self.modifiers(state);
                        self.applied.extend(applied.into_iter().map(|modifier| modifier.source));
                        self.hits[self.cursor].amount = amount;
                    } else {
                        self.hits[self.cursor].amount = amount;
                        self.next_hit();
                    }
                }
            }
        }
        for hit in &mut self.hits {
            hit.settled = true;
        }
        true
    }

    fn advance<const TRACE: bool, R: ScriptRegistry>(
        mut self,
        state: &mut GameState,
        registry: &R,
        trace: &mut Vec<TraceHit>,
    ) {
        if !self.run(state) {
            state.damage_redirect = Some(Box::new(self));
            return;
        }
        match self.after {
            After::Program(frame) => {
                frame.after_redirect::<TRACE, R>(state, &self.hits, registry, trace)
            }
            After::Projectile { source, strike } => crate::combat::projectile::after_redirect::<TRACE, R>(
                state, source, strike, &self.hits, registry, trace,
            ),
            After::Scripted { source, after } => crate::damage::scripted::resolve::<TRACE, R>(
                state, source, after, self.hits, registry, trace,
            ),
            After::Combat(combat) => {
                combat.after_redirect::<TRACE, R>(state, &self.hits, registry, trace)
            }
        }
    }

    pub(crate) fn cancel(self, state: &mut GameState) {
        match self.after {
            After::Program(frame) => frame.finish(state),
            After::Scripted { after, .. } => after.cancel(state),
            After::Projectile { .. } | After::Combat(_) => {}
        }
    }
}

enum Choice {
    Modify(modify::Modifier),
    Redirect(Candidate),
    Decline,
}

pub(crate) fn respond<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    PromptReply { player, action, registry, trace }: PromptReply<'_, TRACE, R>,
) -> Result<(), &'static str> {
    let pending = state
        .damage_redirect
        .as_ref()
        .expect("pending damage redirect");
    let (Action::ChooseDamageRedirect { from, .. } | Action::ChooseDamageModifier { unit_id: from, .. }) = action
    else {
        return Err("choose a damage modification effect");
    };
    if pending.chooser != player || pending.hits[pending.cursor].recipient != from {
        return Err("illegal damage redirect");
    }
    let modifiers = pending.ordered_modifiers(state);
    let choice = match action {
        Action::ChooseDamageModifier { modifier: source, .. } => Choice::Modify(
            modifiers
                .into_iter()
                .find(|modifier| modifier.source == source)
                .ok_or("illegal damage modifier")?,
        ),
        Action::ChooseDamageRedirect { choice: Some(choice), .. } => Choice::Redirect(
            pending
                .candidates(state)
                .find(|candidate| candidate.choice == choice)
                .ok_or("illegal damage redirect")?,
        ),
        _ if !modifiers.is_empty() => return Err("mandatory damage modifier"),
        _ if pending.candidates(state).any(|candidate| !candidate.optional) => {
            return Err("mandatory damage redirect");
        }
        _ => Choice::Decline,
    };
    let mut pending = state.damage_redirect.take().unwrap();
    let projectile = matches!(pending.after, After::Projectile { .. });
    match choice {
        Choice::Modify(modifier) => {
            pending.applied.push(modifier.source);
            let hit = &mut pending.hits[pending.cursor];
            hit.amount = modifier.apply(hit.amount);
        }
        Choice::Redirect(candidate) => pending.select(candidate),
        Choice::Decline => pending.declined = true,
    }
    pending.advance::<TRACE, R>(state, registry, trace);
    if projectile && state.damage_redirect.is_none() && state.death_flow.is_none() {
        crate::combat::projectile::resume::<TRACE, R>(state, registry, trace);
    }
    Ok(())
}
