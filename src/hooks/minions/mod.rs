//! Minion scripts grouped by the event that invokes them.
pub(crate) mod activated;
pub(crate) mod deathrite;
pub(crate) mod end_of_turn;

use crate::hooks::CardHooks;
use crate::cards::card_by_name;

pub(super) fn register(table: &mut [CardHooks]) {
    let index = |name: &str| {
        card_by_name(name)
            .unwrap_or_else(|| panic!("unknown minion {name}"))
            .0 as usize
    };
    for &(name, hook) in deathrite::HOOKS {
        table[index(name)].deathrite = Some(hook);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::ScriptRegistry;
    use crate::generated_cards::CARD_COUNT;
    use crate::hooks::StaticScriptRegistry;

    #[test]
    fn registering_a_deathrite_preserves_another_hook() {
        let mut table = vec![CardHooks::default(); CARD_COUNT];
        let card = card_by_name("Sacred Scarabs").unwrap();
        let id = card.0 as usize;
        assert!(card.hook_deathrite().is_some());
        table[id].activate_0 = Some(|_, _| {});
        register(&mut table);
        assert!(table[id].activate_0.is_some());
        let registry = StaticScriptRegistry::build();
        assert!(registry.deathrite(card).is_some());
        assert!(registry.deathrite(card_by_name("Foot Soldier").unwrap()).is_none());
    }

    #[test]
    fn documents_follow_the_artifact_subtype() {
        assert!(card_by_name("Treasure Map").unwrap().is_document());
        assert!(!card_by_name("Spire").unwrap().is_document());
        assert!(!card_by_name("Ring of Morrigan").unwrap().is_document());
    }
}
