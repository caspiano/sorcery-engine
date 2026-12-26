use crate::dsl::book;
use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub(crate) const RULES: &[Definition<Terms>] = &[
    cards::AramosMercenaries!(payments),
    cards::GnarledWendigo!(payments),
    cards::IAmColossus!(payments),
    cards::KrampusCrew!(payments),
    cards::VengefulHeir!(payments),
    cards::DemonicContract!(payments),
    cards::ChainLightning!(payments),
    cards::MeteorShower!(payments),
    cards::BloodMana!(payments),
];
