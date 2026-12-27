use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

cards::register! {
    pub STRIKE_RULES: (&str, StrikePolicy) => strike;
}
