//! Cast programs and their target domains. Identical printings share a plan.
use crate::dsl::cards;
use super::*;

cards::register! {
    pub CASTS: (&str, &str, Cast) => casts;
    pub TARGET_OVERRIDES: (&str, &str, Target) => target_overrides;
    pub SPECIAL_CASTS: (&str, &str, &Operand) => special_casts;
    pub GENESIS_RULES: (&str, &str, &Operand) => genesis_operand;
    pub SITE_DRAIN: (&str, &str, &[Operand]) => site_drain;
    pub DEPTH_CASTS: (&str, &str, (Target, &Operand)) => depth_casts;
}
