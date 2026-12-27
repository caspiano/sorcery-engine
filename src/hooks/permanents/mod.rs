//! Permanent (Artifact, Avatar, and non-minion) scripts grouped by invoking event.
pub(crate) mod artifact_end_of_turn;
pub(crate) mod start_of_turn;

#[cfg(test)]
mod tests {
    use crate::cards::card_by_name;

    #[test]
    fn juggernaut_has_a_generated_start_event() {
        assert!(matches!(card_by_name("Purge Juggernaut").unwrap().turn_event(),
            Some(crate::generated_rule_permissions::TurnEvent::StartMoveKillOtherMinions { .. })));
    }
}
