//! Minion scripts grouped by the event that invokes them.
pub(crate) mod activated;
pub(crate) mod deathrite;
pub(crate) mod end_of_turn;

#[cfg(test)]
mod tests {
    use crate::cards::card_by_name;
    use crate::effects::ScriptRegistry;
    use crate::hooks::StaticScriptRegistry;

    #[test]
    fn registry_dispatches_generated_deathrites() {
        let card = card_by_name("Sacred Scarabs").unwrap();
        assert!(card.hook_deathrite().is_some());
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
