//! Work that waits while something newer resolves.
//!
//! "The new event temporarily interrupts any remaining events on the storyline. Once the new event
//! has been resolved, the story continues." (Codex, New Events Interrupt The Storyline)
//!
//! So whatever starts last finishes first. Anything that may have to wait notes its [`Place`] when
//! it starts. If something it set off is unfinished when its turn comes, it waits in that place,
//! below everything that started later, and goes on once nothing newer is left.
use crate::ecs::interrupt::Window;
use crate::effects::{ScriptRegistry, TraceHit};
use crate::sites::play::SiteFollowUp;
use crate::state::{GameState, Phase};
use crate::summon::{Arrival, EntryBatch};
use crate::unit_magic::FinalZone;

/// Flows that keep their own cursor and can pause without asking anyone.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Flow {
    Sequence,
    BuriedMagic,
    Pursuit,
    Trap,
    CastReactions,
    Chaoswish,
    SecondWind,
    PathShot,
    Terraform,
}

/// How many of each [`Flow`] are open. They nest, so a higher count means a newer one.
type Flows = [u8; 12];

fn flows(state: &GameState) -> Flows {
    let count = |open: usize| u8::try_from(open).unwrap_or(u8::MAX);
    // In the order of `Flow`, then those that never have to ask.
    [
        count(crate::catalog::spell_sequences::depth(state)),
        count(state.buried_magic.len()),
        state.pursuit.is_some().into(),
        state.trap_reactivation.is_some().into(),
        state.cast_reactions.is_some().into(),
        state.chaoswish.is_some().into(),
        state.second_wind.is_some().into(),
        state.path_shot.is_some().into(),
        state.terraform.is_some().into(),
        state.projectile.is_some().into(),
        state.blink.is_some().into(),
        state.site_genesis.is_some().into(),
    ]
}

/// Where something stands on the storyline, noted when it starts.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) struct Place {
    /// What already waited then. All of it is older.
    depth: usize,
    /// The choice that was already open, if this answers something else, such as an attack.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    during: Option<Window>,
    #[cfg_attr(feature = "serde", serde(skip))]
    wave: Option<crate::ecs::frame::FrameId>,
    flows: Flows,
}

impl Place {
    pub(crate) fn now(state: &GameState) -> Self {
        Self {
            depth: state.storyline.waiting.len(),
            during: Window::pending(state),
            wave: crate::resolution::death::executing_wave_id(state),
            flows: flows(state),
        }
    }

    /// Whether something that started later is unfinished.
    pub(crate) fn interrupted(&self, state: &GameState) -> bool {
        state.storyline.waiting.len() > self.depth || self.awaits_newer(state)
    }

    /// Whether the newest `flow` started after this.
    pub(crate) fn precedes(&self, state: &GameState, flow: Flow) -> bool {
        flows(state)[flow as usize] > self.flows[flow as usize]
    }

    fn awaits_newer(&self, state: &GameState) -> bool {
        let open = Window::pending(state);
        open.is_some() && open != self.during
            || state.death_flow.is_some()
            || crate::random::pending(state).is_some()
            || crate::resolution::death::executing_wave_id(state).is_some_and(|wave| Some(wave) != self.wave)
            || flows(state).iter().zip(&self.flows).any(|(now, then)| now > then)
    }
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) enum Waiting {
    /// The rest of an ability that played a site.
    Site(SiteFollowUp),
    /// The rest of an entry, after a Genesis.
    Entry(Box<(EntryBatch, Option<Arrival>)>),
    /// A Magic card that has taken effect. It goes away once it has resolved.
    Spell(FinalZone),
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
struct Item {
    place: Place,
    work: Waiting,
}

/// Everything that waits, oldest first.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) struct Storyline {
    waiting: Vec<Item>,
    /// What runs now is newer than the items below this one, so they wait for it.
    #[cfg_attr(feature = "serde", serde(skip))]
    running: usize,
}

impl Storyline {
    pub(crate) const EMPTY: Self = Self { waiting: Vec::new(), running: 0 };

    pub(crate) fn is_empty(&self) -> bool {
        self.waiting.is_empty()
    }

    /// Whether an ability or an entry has more to do. A spell only has to be put away.
    pub(crate) fn has_more_to_do(&self) -> bool {
        self.waiting.iter().any(|item| !matches!(item.work, Waiting::Spell(_)))
    }

    /// Let `work` wait below everything that started after it.
    pub(crate) fn wait(&mut self, place: Place, work: Waiting) {
        debug_assert!(place.depth <= self.waiting.len(), "something older has gone first");
        self.waiting.insert(place.depth.min(self.waiting.len()), Item { place, work });
    }

    /// The Avatar whose controller is choosing where to put Rubble.
    pub(crate) fn rubble_choice(&self) -> Option<u16> {
        match self.waiting.last()?.work {
            Waiting::Site(SiteFollowUp::ChooseRubble { avatar }) => Some(avatar),
            _ => None,
        }
    }

    pub(crate) fn finish_rubble_choice(&mut self) {
        if self.rubble_choice().is_some() {
            self.waiting.pop();
        }
    }
}

impl GameState {
    /// Something starts that has more to do after what it sets off.
    pub(crate) fn finish_later(&mut self, work: Waiting) {
        let place = Place::now(self);
        self.storyline.wait(place, work);
    }

    /// Whether the newest `flow` must wait, for a choice or for something that started after it.
    pub(crate) fn interrupts(&self, flow: Flow) -> bool {
        self.awaits_response() || self.waits_for_newer(flow)
    }

    /// Whether something that started after the newest `flow` is unfinished.
    pub(crate) fn waits_for_newer(&self, flow: Flow) -> bool {
        let open = flows(self)[flow as usize];
        open != 0 && self.storyline.waiting.last().is_some_and(|item| item.place.flows[flow as usize] >= open)
    }

    /// Whether a spell, an entry or an ability still has something to finish. Nobody can take
    /// another action of their own before that, or end the turn.
    pub fn has_unfinished_work(&self) -> bool {
        self.has_pending_response()
            || !self.storyline.is_empty()
            || flows(self) != Flows::default()
            || crate::catalog::genesis_zones::holds_entry(self)
            || crate::catalog::minion_triggers::holds_entry(self)
            || crate::catalog::minion_turn_choices::holds_entry(self)
            || self.minion_flights.entry.is_some()
    }
}

/// Run something that started at `place`. What is older waits until it returns.
pub(crate) fn run<T>(state: &mut GameState, place: Place, work: impl FnOnce(&mut GameState) -> T) -> T {
    let outer = std::mem::replace(&mut state.storyline.running, place.depth);
    let result = work(state);
    state.storyline.running = outer;
    result
}

/// Go on with the newest work, as far as nothing interrupts it.
pub(crate) fn resume<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) {
    if state.phase == Phase::Over {
        return cancel(state);
    }
    while state.storyline.waiting.len() > state.storyline.running
        && state.storyline.rubble_choice().is_none()
        && !state.storyline.waiting.last().expect("waiting work").place.awaits_newer(state)
    {
        let Item { place, work } = state.storyline.waiting.pop().expect("waiting work");
        run(state, place, |state| match work {
            Waiting::Site(follow_up) => follow_up.resume::<TRACE, R>(state, registry, trace),
            Waiting::Entry(entry) => {
                let (batch, arrival) = *entry;
                batch.after_genesis::<TRACE, R>(arrival, state, registry, trace);
            }
            Waiting::Spell(zone) => zone.transfer(state),
        });
        if state.phase == Phase::Over {
            return cancel(state);
        }
    }
}

/// The game is over. Put every card away.
pub(crate) fn cancel(state: &mut GameState) {
    while let Some(item) = state.storyline.waiting.pop() {
        match item.work {
            Waiting::Site(_) => {}
            Waiting::Entry(entry) => entry.0.finish_canceled(state),
            Waiting::Spell(zone) => zone.transfer(state),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{CardId, card_by_name};
    use crate::effects::NoopRegistry;

    fn finish(state: &mut GameState) {
        resume::<false, _>(state, &NoopRegistry, &mut vec![]);
    }

    fn spells() -> [CardId; 3] {
        ["Blink", "Landmass", "Overflow"].map(|name| card_by_name(name).unwrap())
    }

    fn spell(card: CardId) -> Waiting {
        Waiting::Spell(FinalZone::resolved(card, 0, false))
    }

    #[test]
    fn what_starts_last_finishes_first_whenever_it_had_to_wait() {
        let [first, second, third] = spells();
        // Each starts before the last one has to wait. They stop from the inside out, or the other way round.
        for outside_in in [false, true] {
            let mut state = crate::hooks::test_realm(&[7]);
            let outer = Place::now(&state);
            if outside_in {
                state.storyline.wait(outer, spell(first));
                state.finish_later(spell(second));
                state.finish_later(spell(third));
            } else {
                for card in [third, second, first] {
                    state.storyline.wait(outer, spell(card));
                }
            }
            assert!(outer.interrupted(&state));
            finish(&mut state);
            assert_eq!(state.players[0].cemetery.as_slice(), [third, second, first]);
            assert!(!state.has_unfinished_work());
        }
    }

    #[test]
    fn work_that_runs_does_not_finish_what_it_interrupted() {
        let [older, newer, _] = spells();
        let mut state = crate::hooks::test_realm(&[7]);
        state.finish_later(spell(older));
        let place = Place::now(&state);
        run(&mut state, place, |state| {
            state.finish_later(spell(newer));
            finish(state);
            assert_eq!(state.players[0].cemetery.as_slice(), [newer]);
        });
        finish(&mut state);
        assert_eq!(state.players[0].cemetery.as_slice(), [newer, older]);
    }

    #[test]
    fn a_spell_waits_for_a_choice_that_came_after_it() {
        let [card, ..] = spells();
        let mut state = crate::hooks::test_realm(&[7]);
        state.finish_later(spell(card));
        state.finish_later(Waiting::Site(SiteFollowUp::ChooseRubble { avatar: 0 }));
        finish(&mut state);
        assert!(state.players[0].cemetery.is_empty(), "the newest work is still waiting for the player");
        state.storyline.finish_rubble_choice();
        finish(&mut state);
        assert_eq!(state.players[0].cemetery.as_slice(), [card]);
    }

    #[test]
    fn the_end_of_the_game_puts_every_spell_away() {
        let mut state = crate::hooks::test_realm(&[7]);
        for card in spells() {
            state.finish_later(spell(card));
        }
        state.finish_later(Waiting::Site(SiteFollowUp::ChooseRubble { avatar: 0 }));
        state.phase = Phase::Over;
        finish(&mut state);
        assert_eq!(state.players[0].cemetery.len(), 3);
        assert!(!state.has_unfinished_work());
    }
}
