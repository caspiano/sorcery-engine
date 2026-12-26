use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub(crate) const RULES: &[(&str, &str, EntryConstraint)] = &[
    cards::AYetiSoShy!(entry_constraint),
    cards::ArcticFox!(entry_constraint),
];
