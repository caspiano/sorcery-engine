use crate::dsl::cards::{self, grid};
use super::*;
use crate::dsl::printed::*;
use EntryCopySpec::*;
use MinionConditionSpec::*;
use MinionDeathriteSpec::*;
use MinionPassiveSpec::*;
use MovementRuleSpec::*;
use UnitActivatedEffectSpec::*;
use UnitGenesisSpec::*;

cards::register! {
    pub MINION_DEATHRITE_RULES: (&str, &str, MinionDeathriteSpec) => minion_deathrite;
    pub REDIRECTIONS: (&str,&str,Redirect) => redirections;
    pub CONDITIONAL_KEYWORDS: (&str, Condition, Keyword) => conditional_keywords;
    // Each movement clause contributes independently to the current form.
    pub MOVEMENT_RULES: (&str, &str, MovementRuleSpec) => movement;
    pub ENTRY_COPY_RULES: (&str, &str, EntryCopySpec) => entry_copy;
    pub ZERO_UNLESS_ADJACENT: (&str, Adjacent) => zero_unless_adjacent;
    pub MINION_PASSIVE_RULES: (&str, &str, MinionPassiveSpec) => minion_passive;
    pub MINION_CONDITION_RULES: (&str, &str, MinionConditionSpec) => minion_condition;
    pub UNIT_GENESIS_RULES: (&str, &str, UnitGenesisSpec) => unit_genesis;
    pub UNIT_ACTIVATED_RULES: (&str, &str, UnitActivatedSpec) => unit_activated;
}
