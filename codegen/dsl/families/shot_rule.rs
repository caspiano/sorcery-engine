use crate::dsl::cards;
use super::*;

cards::register! {
    pub(crate) RULES: (&str, &str, ShotRule) => shot_rule;
}
