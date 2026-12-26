use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub(crate) const RULES: &[(&str, &str, EquipmentRule)] = &[
    cards::TheRoundTable!(equipment_rule),
    cards::GoldenHarp!(equipment_rule),
    cards::IronShackles!(equipment_rule),
    cards::KeyToTheCity!(equipment_rule),
    cards::MagneticMuzzle!(equipment_rule),
    cards::MakeshiftBarricade!(equipment_rule),
    cards::MaskOfMayhem!(equipment_rule),
    cards::MerlinsStaff!(equipment_rule),
    cards::TheImmortalThrone!(equipment_rule),
];
