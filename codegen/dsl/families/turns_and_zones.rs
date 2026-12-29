use crate::dsl::cards;
use super::*;
use EndTurnPolicySpec::*;
use GenesisZoneRuleSpec::*;
use KillTriggerPolicySpec::*;
use MinionTriggerRuleSpec::*;
use SearchRuleSpec::*;
use StartTurnPolicySpec::*;
use TurnChoiceRuleSpec::*;
use UnitProjectileRuleSpec::*;

cards::register! {
    pub MINION_TRIGGER_RULES: (&str, &str, MinionTriggerRuleSpec) => minion_trigger;
    pub UNIT_PROJECTILE_RULES: (&str, &str, UnitProjectileRuleSpec) => unit_projectile;
    pub TURN_CHOICE_RULES: (&str, &str, TurnChoiceRuleSpec) => turn_choice;
    pub GENESIS_ZONE_RULES: (&str, &str, GenesisZoneRuleSpec) => genesis_zone;
    pub SEARCH_RULES: (&str, &str, SearchRuleSpec) => search;
    pub END_TURN_POLICY_RULES: (&str, TurnText, EndTurnPolicySpec) => end_turn_policy;
    pub START_TURN_POLICY_RULES: (&str, TurnText, StartTurnPolicySpec) => start_turn_policy;
    pub CARRIED_BY_BEAST_RULES: (&str, &str) => carried_by_beast;
    pub KILL_TRIGGER_POLICY_RULES: (&str, &str, KillTriggerPolicySpec) => kill_trigger_policy;
}
