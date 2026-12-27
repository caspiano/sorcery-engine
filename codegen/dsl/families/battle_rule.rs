use crate::dsl::cards;
use super::*;

cards::register! {
    pub(crate) RULES: (&str, &str, BattleRule) => battle_rule;
}
