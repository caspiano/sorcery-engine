use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub(crate) const RULES: &[(&str, &str, PermanentRule)] = &[
    cards::BuriedTreasure!(permanent_rule),
    cards::SunkenTreasure!(permanent_rule),
    cards::Sindbad!(permanent_rule),
    cards::KoscheisEgg!(permanent_rule),
    cards::PendulumOfPeril!(permanent_rule),
    cards::UndertakerEngine!(permanent_rule),
    cards::Battlefield!(permanent_rule),
    cards::LootGoblin!(permanent_rule),
    cards::Pirates!(permanent_rule),
    cards::AltarOfMalachai!(permanent_rule),
    cards::DwarvenForge!(permanent_rule),
    cards::YogSothoth!(permanent_rule),
    cards::FalseIdol!(permanent_rule),
];
