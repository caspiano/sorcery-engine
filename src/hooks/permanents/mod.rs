//! Permanent (Artifact, Avatar, and non-minion) scripts grouped by invoking event.
pub(crate) mod artifact_end_of_turn;
mod deathrite;
pub(crate) mod start_of_turn;

use crate::hooks::CardHooks;
use crate::cards::card_by_name;

pub(super) fn register(table: &mut [CardHooks]) {
    let index = |name: &str| {
        card_by_name(name)
            .unwrap_or_else(|| panic!("unknown permanent {name}"))
            .0 as usize
    };
    for &(name, hook) in deathrite::HOOKS {
        table[index(name)].deathrite = Some(hook);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated_cards::CARD_COUNT;

    #[test]
    fn registering_permanent_hooks_preserves_other_slots() {
        let mut table = vec![CardHooks::default(); CARD_COUNT];
        let id = card_by_name("Purge Juggernaut").unwrap().0 as usize;
        table[id].activate_0 = Some(|_, _| {});
        table[id].start_of_turn = Some(|_, _| {});
        register(&mut table);
        assert!(table[id].activate_0.is_some() && table[id].start_of_turn.is_some());
        assert!(matches!(crate::cards::CardId(id as u16).turn_event(),
            Some(crate::generated_rule_permissions::TurnEvent::StartMoveKillOtherMinions { .. })));
    }
}
