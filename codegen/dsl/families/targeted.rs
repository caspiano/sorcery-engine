use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

cards::register! {
    pub(crate) RULES: (&str, Target, Caster, Rule) => targeted;
}
