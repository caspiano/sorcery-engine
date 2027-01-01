use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

cards::register! {
    pub(crate) RULES: (&str, Option<Selection<Target>>, Caster, Rule) => targeted;
}
