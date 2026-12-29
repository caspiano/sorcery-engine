use Population::*;
use TargetRangeSpec::*;
use UnitRuleAbilityEffectSpec::*;
use UnitRuleDeathriteSpec::*;
use crate::catalog::OutputCard;
use crate::domain::{Role::Ally, Scope::Nearby};
use crate::dsl::book;
use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub const MARKED_CAST: &str = closing(book::Harbinger::TEXT);

cards::register! {
    pub INSTRUCTIONS: (&str, Instruction) => instructions | random_instruction;
    pub MINION_CAST: (&str, CastRules) => cast_rules | summon_rules;
    pub UNIT_RULE_ABILITIES: (&str, &str, UnitRuleAbilitySpec) => unit_rule_abilities;
    pub UNIT_RULE_DEATHRITES: (&str, &str, UnitRuleDeathriteSpec) => unit_rule_deathrites;
}

/// Explicit named guests in addition to the court titles.
pub const COURT_GUESTS: &[&str] = &["King Arthur"];
