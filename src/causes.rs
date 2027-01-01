//! Nothing changes without the event that explains it.
//!
//! Cards wait for a unit to arrive, take damage or die, and for a player to lose life or draw.
//! Each of these has one path that tells them. An effect that changes the realm by hand skips that
//! path, and it only shows in the rare game where a card was waiting.
//!
//! So debug builds keep what the cards were told next to what is so. After every action the two
//! must agree, whether or not anybody waits. `quietly` marks the few changes that are no event:
//! - A site moves with everyone on it, or a unit no longer fits across the realm's edges.
//! - A card gains or loses the minion type, or turns into another one.
//! - Life is set and not lost (Twist of Fate, Deathwish, Divine Intervention).
//! - Kairos puts the realm back (`put_back`).
//!
//! A unit that burrows where it stands, a healed unit and gained life need no event either.
use crate::cards::CardId;
use crate::grid::Loc;
use crate::state::PlayerId;

#[cfg(debug_assertions)]
pub(crate) use ledger::{Ledger, begin, end, put_back, quietly, tell};

/// Something cards wait to see change, and how it stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Fact {
    /// Where a unit is.
    At(u16, Loc),
    Damage(u16, i16),
    /// A unit is in the realm.
    #[cfg(debug_assertions)]
    Here(u16, CardId),
    /// It has died, even if its card still waits for the Deathrites.
    Dead(u16, CardId),
    /// It left the realm in another way.
    Gone(u16, CardId),
    Life(PlayerId, i16),
    /// How many cards a player has drawn this turn.
    Drawn(PlayerId, u16),
}

#[cfg(not(debug_assertions))]
pub(crate) fn tell(_: &mut crate::state::GameState, _: Fact) {}

#[cfg(not(debug_assertions))]
pub(crate) fn quietly<S, T>(state: &mut S, change: impl FnOnce(&mut S) -> T) -> T {
    change(state)
}

#[cfg(not(debug_assertions))]
pub(crate) use quietly as put_back;

#[cfg(debug_assertions)]
mod ledger {
    use super::Fact;
    use crate::engine::Action;
    use crate::grid::{Loc, Region, TerrainMasks};
    use crate::state::{GameState, Phase, PlayerId};

    impl Fact {
        fn subject(self) -> (u8, u16) {
            match self {
                Self::At(unit, _) => (0, unit),
                Self::Damage(unit, _) => (1, unit),
                Self::Here(unit, _) | Self::Dead(unit, _) | Self::Gone(unit, _) => (2, unit),
                Self::Life(player, _) => (3, player.into()),
                Self::Drawn(player, _) => (4, player.into()),
            }
        }
    }

    /// What the cards know. It isn't part of the game, so it prints nothing.
    #[derive(Clone, Default)]
    pub(crate) struct Ledger {
        /// An action can resolve another one. Only the outer one is checked.
        depth: u8,
        /// How things stood when the action began. An action that waits for a reply isn't over.
        began: Option<Start>,
        /// How things stood when it last stopped for a reply.
        paused: Vec<Fact>,
        /// The last that was told about each subject since the action began.
        told: Vec<Fact>,
    }

    #[derive(Clone)]
    struct Start {
        facts: Vec<Fact>,
        terrain: TerrainMasks,
    }

    impl Ledger {
        pub(crate) const EMPTY: Self = Self { depth: 0, began: None, paused: Vec::new(), told: Vec::new() };
    }

    impl std::fmt::Debug for Ledger {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("Ledger")
        }
    }

    fn facts(state: &GameState) -> Vec<Fact> {
        let units = state.units.iter().flat_map(|unit| {
            let at = Loc { sq: unit.sq, region: unit.region };
            let here = if unit.marked_for_death { Fact::Dead } else { Fact::Here };
            [here(unit.id, unit.card), Fact::At(unit.id, at), Fact::Damage(unit.id, unit.damage)]
        });
        let players = (0..2).flat_map(|player: PlayerId| {
            let life = state.avatar_of(player).map(|avatar| Fact::Life(player, avatar.life));
            life.into_iter().chain([Fact::Drawn(player, state.drawn_this_turn[usize::from(player)])])
        });
        units.chain(players).collect()
    }

    fn set(known: &mut Vec<Fact>, fact: Fact) {
        match known.iter_mut().find(|old| old.subject() == fact.subject()) {
            Some(old) => *old = fact,
            None => known.push(fact),
        }
    }

    /// The cards that wait for this have seen it.
    pub(crate) fn tell(state: &mut GameState, fact: Fact) {
        set(&mut state.forced_travel.ledger.told, fact);
    }

    fn tell_changes(state: &mut GameState, before: &[Fact]) {
        for &fact in before {
            if let Fact::Here(unit, card) = fact && state.unit_index(unit).is_none() {
                tell(state, Fact::Gone(unit, card));
            }
        }
        for fact in facts(state) {
            if !before.contains(&fact) {
                tell(state, fact);
            }
        }
    }

    /// Make a change that is no event, such as a site that moves with everyone on it.
    pub(crate) fn quietly<T>(state: &mut GameState, change: impl FnOnce(&mut GameState) -> T) -> T {
        let before = facts(state);
        let result = change(state);
        tell_changes(state, &before);
        result
    }

    /// Put the realm back as it was. What was told since then doesn't count any more.
    pub(crate) fn put_back<T>(state: &mut GameState, change: impl FnOnce(&mut GameState) -> T) -> T {
        let result = quietly(state, change);
        for fact in facts(state) {
            tell(state, fact);
        }
        result
    }

    pub(crate) fn begin(state: &mut GameState) {
        let ledger = &mut state.forced_travel.ledger;
        ledger.depth += 1;
        if ledger.depth > 1 {
            return;
        }
        if ledger.began.is_some() {
            // Only a test sets up the realm again between replies.
            let paused = std::mem::take(&mut ledger.paused);
            return tell_changes(state, &paused);
        }
        ledger.told.clear();
        let start = Start { facts: facts(state), terrain: state.terrain_masks() };
        state.forced_travel.ledger.began = Some(start);
    }

    /// Compare what the cards were told with how things stand.
    pub(crate) fn end(state: &mut GameState, action: Action, accepted: bool) {
        let waits = state.phase != Phase::Over && state.has_pending_response();
        let now = facts(state);
        let ledger = &mut state.forced_travel.ledger;
        ledger.depth -= 1;
        if ledger.depth > 0 {
            return;
        }
        if waits {
            ledger.paused = now;
            return;
        }
        let Some(Start { facts: mut known, terrain }) = ledger.began.take() else { return };
        if !accepted || state.phase == Phase::Over {
            return;
        }
        // A unit that became another card may have another shape, which is stored elsewhere.
        let transformed: Vec<u16> = now.iter().filter_map(|&fact| match fact {
            Fact::Here(unit, _) if !known.contains(&fact) => Some(unit),
            _ => None,
        }).collect();
        for &fact in &state.forced_travel.ledger.told {
            set(&mut known, fact);
        }
        let ground = (terrain, state.terrain_masks());
        for &fact in &known {
            let is = now.iter().copied().find(|is| is.subject() == fact.subject());
            let agrees = match (fact, is) {
                (Fact::Here(..), is) => is.is_some(),
                (Fact::Dead(..) | Fact::Gone(..), is) => matches!(is, None | Some(Fact::Dead(..))),
                (Fact::At(unit, last), Some(Fact::At(_, at))) => {
                    at == last || transformed.contains(&unit) || burrowed(last, at) || ground_changed(last, at, ground)
                }
                (Fact::Damage(_, told), Some(Fact::Damage(_, damage))) => damage <= told,
                (Fact::Life(_, told), Some(Fact::Life(_, life))) => life >= told,
                (Fact::Drawn(_, told), Some(Fact::Drawn(_, drawn))) => drawn <= told,
                _ => true,
            };
            let card = || known.iter().find_map(|other| match *other {
                Fact::Here(unit, card) | Fact::Dead(unit, card) | Fact::Gone(unit, card)
                    if matches!(fact.subject(), (0..=2, id) if id == unit) => Some(card.def().name),
                _ => None,
            });
            assert!(agrees, "{action:?} left the cards believing {fact:?}, but it is {is:?} ({:?})", card());
        }
        for fact in now {
            let known = known.iter().any(|old| old.subject() == fact.subject());
            assert!(known || !matches!(fact, Fact::Here(..) | Fact::Dead(..)), "{action:?} made {fact:?} without telling the cards");
        }
    }

    /// Nothing waits for a unit that burrows where it already stood.
    fn burrowed(from: Loc, to: Loc) -> bool {
        from.sq == to.sq && to.region == Region::Underground
    }

    /// The square's site appeared, left, flooded or dried, so its occupants are in another region.
    /// Only the site decides which of the two regions is below it.
    fn ground_changed(from: Loc, to: Loc, (was, now): (TerrainMasks, TerrainMasks)) -> bool {
        use Region::{Surface, Underground, Underwater, Void};
        let bit = crate::grid::bit(from.sq);
        from.sq == to.sq && match (from.region, to.region) {
            (Underground, Underwater) | (Underwater, Underground) => true,
            (Void, Surface) | (Surface | Underground | Underwater, Void) => ((was.land | was.water) ^ (now.land | now.water)) & bit != 0,
            _ => false,
        }
    }
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;
    use crate::cards::card_by_name;
    use crate::engine::{Action, DeckSpec, create_game};
    use crate::grid::Region;
    use crate::state::GameState;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    #[test]
    fn a_change_that_nobody_was_told_of_is_found() {
        let deck = || DeckSpec { avatar: card_by_name("Avatar of Earth").unwrap(), atlas: vec![], spellbook: vec![], collection: vec![] };
        let changes: [fn(&mut GameState); 6] = [
            |state| state.units[2].sq += 1,
            |state| state.units[2].damage += 1,
            |state| _ = state.units.swap_remove(2),
            |state| {
                let soldier = state.units[2];
                state.units.push(crate::state::Unit { id: 99, ..soldier });
            },
            |state| state.units[0].life -= 1,
            |state| state.drawn_this_turn[0] += 1,
        ];
        for (index, change) in changes.into_iter().enumerate() {
            let found = [false, true].map(|silent| {
                let mut state = create_game([deck(), deck()], 1);
                crate::effects::summon_token_at(&mut state, "Foot Soldier", 0, 6, Region::Surface).unwrap();
                catch_unwind(AssertUnwindSafe(|| {
                    begin(&mut state);
                    if silent { change(&mut state) } else { quietly(&mut state, change) }
                    end(&mut state, Action::EndTurn, true);
                })).is_err()
            });
            assert_eq!(found, [false, true], "change {index}");
        }
    }
}
