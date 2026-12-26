use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub(crate) const RULES: &[(&str, &str, ShotTrigger)] = &[
    cards::VolcanicEruption!(shot_trigger),
    cards::PudgeButcher!(shot_trigger),
    cards::NellyLongarms!(shot_trigger),
];
