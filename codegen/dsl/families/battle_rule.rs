use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub(crate) const RULES: &[(&str, &str, BattleRule)] = &[
    cards::KarkemishChimera!(battle_rule),
    cards::DodgeRoll!(battle_rule),
    cards::Valor!(battle_rule),
    cards::WillsOTheWisp!(battle_rule),
    cards::Hellstar!(battle_rule),
    cards::Interrogator!(battle_rule),
];
