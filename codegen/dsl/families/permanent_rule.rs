use crate::dsl::cards;
use super::*;

cards::register! {
    pub(crate) RULES: (&str, &str, PermanentRule) => permanent_rule;
}
