//! Official FAQs for Witherwing Hero.
use crate::support::*;

/// FAQ, Witherwing Hero, on returning an attacked ally to hand: "Attack triggers are still satisfied (e.g. Captain
/// Baldassare), but the attack otherwise ends, assuming there aren't any units left to fight. The attacker will not strike."
#[test]
fn the_attack_trigger_still_happens_but_the_attacker_does_not_strike() {
    for saved in [true, false] {
        let mut state = realm();
        let hero = put(&mut state, "Witherwing Hero", 1, at(7, Surface));
        let ally = put(&mut state, "Ogre Goons", 1, at(7, Surface));
        let captain = put(&mut state, "Captain Baldassare", 0, at(7, Surface));
        state.players[1].hand.clear();
        state.players[1].spellbook = ["Blink", "Zap!", "Browse", "Shrink"].map(card).to_vec().into();
        act(&mut state, 0, Action::AttackUnit { attacker_id: captain, target_id: ally });
        act(&mut state, 1, if saved { Action::ChooseEntity { entity_id: Some(hero) } } else { Action::PassAttackResponses });
        // The top of the spellbook is its end.
        let mut lost = state.players[1].cemetery.to_vec();
        lost.sort_unstable_by_key(|card| card.def().name);
        assert_eq!((lost, state.players[1].spellbook.len()), (["Browse", "Shrink", "Zap!"].map(card).to_vec(), 1));
        act(&mut state, 1, Action::Defend { units: Picks::NONE });
        assert!(!state.has_pending_response());

        assert_eq!(state.players[1].hand.contains(&card("Ogre Goons")), saved);
        assert!(!alive(&state, ally) && unit(&state, hero).damage == 0);
        // Ogre Goons and the Captain each have 3 power, so a fight kills both.
        assert_eq!(alive(&state, captain).then(|| (unit(&state, captain).damage, unit(&state, captain).tapped)), saved.then_some((0, true)));
    }
}
