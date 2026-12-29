use crate::dsl::{book, cards};
use super::*;
use crate::dsl::printed::*;

cards::register! {
    pub(crate) RULES: (&str, &str, Rule) => layers | rules + [
        artifact("Bearer has +1 power.").apply(Bearer(Fixed(1))),
    ];
}
