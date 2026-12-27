use crate::Card;
#[path = "battle_rule_ops.rs"]
pub(crate) mod ops;
use ops::{BattleRule, BattleRule::*};

#[path = "dsl/families/battle_rule.rs"]
mod battle_rule_rules;
use battle_rule_rules::RULES;

super::slot_policy!(BattleRule, battle_rule, battle_rule);
