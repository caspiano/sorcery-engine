use crate::dsl::cards;
use super::*;

cards::register! {
    pub(crate) RULES: (&str, &str, EntryConstraint) => entry_constraint;
}
