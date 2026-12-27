use crate::Card;
#[path = "terrain_rule_ops.rs"]
mod ops;
pub(crate) use ops::TerrainRule;
use ops::TerrainRule::*;

#[path = "dsl/families/terrain_rule.rs"]
mod terrain_rule_rules;
use terrain_rule_rules::RULES;

super::slot_policy!(TerrainRule, terrain_rule, terrain);
