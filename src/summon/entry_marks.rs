//! Stealth, Ward and Lance arrive as triggers, with the timing of a Genesis.
//! A minion's controller orders them with their other triggers on the same entry.

use crate::cards::Keywords;
use crate::state::GameState;

/// The marks that a minion gains from its own keywords as it enters.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) struct Marks {
    pub(crate) unit: u16,
    stealth: bool,
    ward: bool,
    lance: bool,
}

impl Marks {
    /// What `id` has just gained. Entering gives the marks at once, and that stands unless
    /// another trigger has to be ordered with them.
    pub(crate) fn gained(state: &GameState, id: u16) -> Option<Self> {
        let unit = &state.units[state.unit_index(id)?];
        if unit.is_avatar || unit.silenced {
            return None;
        }
        let printed = crate::catalog::borrowed_abilities::printed_keywords(state, unit.card);
        let marks = Self {
            unit: id,
            stealth: unit.stealth && printed.entry_marks().stealth,
            ward: unit.ward && printed.entry_marks().ward,
            lance: printed.has(Keywords::LANCE) && crate::catalog::lance::carries(state, id),
        };
        (marks.stealth || marks.ward || marks.lance).then_some(marks)
    }

    /// Take the marks back until their trigger resolves.
    pub(super) fn hold(self, state: &mut GameState) {
        let Some(index) = state.unit_index(self.unit) else { return };
        // A site that has minions cast there with Stealth gives it as they enter, not as a trigger.
        if state.site_modifiers.stealthed_cast != Some(self.unit) {
            state.units[index].stealth &= !self.stealth;
        }
        state.units[index].ward &= !self.ward;
        if self.lance {
            crate::catalog::lance::take_back(state, self.unit);
        }
        state.refresh_ongoing_effects();
    }

    /// A minion that has left the realm, or been silenced or disabled, gains nothing.
    pub(crate) fn grant(self, state: &mut GameState) {
        let Some(index) = state.unit_index(self.unit) else { return };
        if state.units[index].silenced || state.units[index].is_disabled() {
            return;
        }
        state.units[index].stealth |= self.stealth;
        if self.ward {
            state.grant_ward_at(index);
        }
        if self.lance {
            crate::catalog::lance::on_entry(state, state.units[index]);
        }
        state.refresh_ongoing_effects();
    }
}

/// Minions that arrive together may silence each other. Only then is it clear who is bound, and who gains a mark
/// (Codex, Lance: a minion that is silenced "immediately" as it enters doesn't).
pub(crate) fn settle(state: &mut GameState, entrants: &[u16]) {
    for &id in entrants {
        crate::catalog::zone_choices::settle_binding(state, id);
    }
    for &id in entrants {
        let Some(index) = state.unit_index(id).filter(|&index| !state.units[index].is_avatar) else { continue };
        let unit = &mut state.units[index];
        let keywords = unit.card.def().keywords;
        let printed = keywords.entry_marks();
        if unit.silenced || unit.is_disabled() {
            unit.stealth &= !printed.stealth;
            unit.ward &= !printed.ward;
            crate::catalog::lance::take_back(state, id);
            state.refresh_ongoing_effects();
        } else {
            let lance = keywords.has(Keywords::LANCE) && !crate::catalog::lance::carries(state, id);
            Marks { unit: id, stealth: printed.stealth, ward: printed.ward, lance }.grant(state);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Marks;
    use crate::cards::{CardId, card_by_name};
    use crate::effects::{NoopRegistry, summon_token_at};
    use crate::engine::{Action, DeckSpec, apply_action_without_hooks, create_game_with_first};
    use crate::grid::Region;
    use crate::resolution::arrival_order::{Orders, Trigger};
    use crate::state::{GameState, Phase, Site};
    use crate::summon::EntryBatch;

    fn card(name: &str) -> CardId {
        card_by_name(name).unwrap()
    }

    fn realm() -> GameState {
        let deck = || DeckSpec {
            avatar: card("Sorcerer"), spellbook: vec![card("Wild Boars"); 8], atlas: vec![], collection: vec![],
        };
        let mut state = create_game_with_first([deck(), deck()], 42, 0);
        state.phase = Phase::Main;
        state.turn = 5;
        for sq in [1, 2, 3, 6, 7, 8] {
            state.sites[sq] = Some(Site::played(card("Valley"), 0, sq as u8));
        }
        state
    }

    fn put(state: &mut GameState, name: &str, player: u8, sq: u8) -> u16 {
        summon_token_at(state, name, player, sq, Region::Surface).unwrap()
    }

    fn enter(state: &mut GameState, ids: &[u16]) {
        let mut batch = EntryBatch::default();
        ids.iter().for_each(|&id| batch.push(id));
        batch.resume::<false, _>(state, &NoopRegistry, &mut Vec::new());
    }

    fn offers(state: &GameState) -> Vec<Action> {
        crate::actions::expand_actions_without_hooks(state, state.action_seat())
    }

    fn reply(state: &mut GameState, action: Action) {
        apply_action_without_hooks(state, state.action_seat(), action).unwrap();
    }

    // Resolve the mark and the Genesis in both orders and compare. Only Michael, whose step leads
    // to a Troll Bridge here, ends differently. For the others, nobody is asked for the order.
    #[test]
    fn the_order_of_a_mark_that_nobody_chooses_makes_no_difference() {
        for name in [
            "Archangel Michael", "Archangel Gabriel", "Archangel Raphael", "Archangel Samael", "Kingswood Poachers",
            "Morgana le Fay", "Shameless Squire", "Sir Yvain",
        ] {
            let mut base = realm();
            for sq in [1, 3, 6, 7, 8] {
                base.sites[sq] = Some(Site::played(card("Troll Bridge"), 1, sq as u8));
            }
            base.players[0].hand.clear();
            for (name, player, sq) in [("Wild Boars", 0, 2), ("Vile Imp", 0, 1), ("Foot Soldier", 1, 7), ("Foot Soldier", 1, 3)] {
                put(&mut base, name, player, sq);
            }
            let bearer = base.units.iter().find(|unit| unit.sq == 7).unwrap().id;
            crate::effects::conjure_artifact_for(&mut base, "Cold Iron Rod", 1, 7, Region::Surface, Some(bearer));
            for player in 0..2 {
                let avatar = base.players[player].avatar_unit_id;
                let index = base.unit_index(avatar).unwrap();
                base.units[index].sq = 8;
            }
            let id = put(&mut base, name, 0, 2);
            let marks = Marks::gained(&base, id).unwrap();
            marks.hold(&mut base);
            assert!(Marks::gained(&base, id).is_none(), "{name}");
            let answers = std::cell::Cell::new(0);
            let ends = [true, false].map(|first| {
                let genesis = Trigger::Genesis { unit_id: id, card: card(name), binding: None };
                let mut orders = Orders::default();
                let order = if first { [Trigger::Marks(marks), genesis] } else { [genesis, Trigger::Marks(marks)] };
                for trigger in order {
                    orders[0].push(trigger);
                }
                orders[0].declare_remaining();
                let mut state = base.clone();
                EntryBatch { site_order: Some(Box::new(orders)), sites_captured: true, ..EntryBatch::default() }
                    .resume::<false, _>(&mut state, &NoopRegistry, &mut Vec::new());
                while state.has_pending_response() {
                    answers.set(answers.get() + 1);
                    let action = offers(&state)[0];
                    reply(&mut state, action);
                }
                format!("{:?} {:?} {:?} {:?}", state.units, state.artifacts, state.players, state.sites)
            });
            assert_eq!(ends[0] == ends[1], name != "Archangel Michael", "{name}: {ends:#?}");
            assert!(answers.get() > 0 || ["Archangel Samael", "Morgana le Fay"].contains(&name), "{name} chose nothing");
        }
    }

    // Codex, Simultaneous Triggers. The Genesis of one minion can come before the mark of another.
    #[test]
    fn a_mark_is_ordered_with_the_genesis_of_a_minion_that_enters_with_it() {
        for ward_first in [true, false] {
            let mut state = realm();
            let warrior = put(&mut state, "Holy Warrior", 0, 2);
            let servant = put(&mut state, "Static Servant", 0, 2);
            enter(&mut state, &[warrior, servant]);
            let ward = Action::OrderPassiveEntry { unit_id: warrior };
            let genesis = Action::OrderGenesis { unit_id: servant };
            assert_eq!(offers(&state), [ward, genesis]);
            reply(&mut state, if ward_first { ward } else { genesis });
            assert!(!state.has_pending_response());
            let warrior = state.units[state.unit_index(warrior).unwrap()];
            assert_eq!((warrior.ward, warrior.damage), (!ward_first, i16::from(!ward_first)));
        }
        // A spell drawn meanwhile changes nothing, and 2 marks can come in any order.
        let mut state = realm();
        let ids = ["Holy Warrior", "Apprentice Wizard", "Blue Knight"].map(|name| put(&mut state, name, 0, 2));
        enter(&mut state, &ids);
        assert!(!state.has_pending_response());
        assert!(Marks::gained(&state, ids[0]).is_some() && Marks::gained(&state, ids[2]).is_some());
    }

    // The minion's controller orders its triggers, even on the other player's turn.
    #[test]
    fn a_player_orders_the_mark_of_their_minion_on_the_other_players_turn() {
        for ward_first in [true, false] {
            let mut state = realm();
            state.sites[2] = Some(Site::played(card("Old Mortimer's Den"), 1, 2));
            let id = put(&mut state, "Holy Warrior", 1, 2);
            enter(&mut state, &[id]);
            assert_eq!(state.action_seat(), 1);
            let [ward, den] = offers(&state)[..] else { panic!("{:?}", offers(&state)) };
            assert_eq!(ward, Action::OrderPassiveEntry { unit_id: id });
            reply(&mut state, if ward_first { ward } else { den });
            assert_eq!(state.unit_index(id).is_some(), ward_first);
        }
    }
}
