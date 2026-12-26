use crate::dsl::book;
use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub const MARKED_CAST: &str = book::Harbinger::LINE_2;

pub const INSTRUCTIONS: &[(&str, Instruction)] = &[
    cards::BlackCat!(instructions),
    cards::BlackCat!(instructions_line_2),
    cards::KytheraMechanism!(instructions),
];

pub const MINION_CAST: &[(&str, &[CastRule])] = {
    use CastRule::*;
    use Population::*;
    &[
        cards::Mephistopheles!(cast_line_1),
        cards::Mephistopheles!(cast_line_2),
        cards::DormantMonstrosity!(cast_line_2),
        cards::HearkeningKraken!(cast_line_2),
        cards::LugbogCat!(cast_text),
        cards::LoneWolf!(cast_line_2),
        cards::Forsaken!(cast_line_2),
        cards::TheNinthLegion!(cast_line_1),
        cards::SewerRats!(cast_line_1),
    ]
};

/// Explicit named guests in addition to the court titles.
pub const COURT_GUESTS: &[&str] = &["King Arthur"];

pub const UNIT_RULE_ABILITIES: &[(&str, &str, UnitRuleAbilitySpec)] = &[
    cards::AncientDragon!(unit_rule_abilities),
    cards::Vikings!(unit_rule_abilities),
    cards::MidlandArmy!(unit_rule_abilities),
    cards::DraconianBonekite!(unit_rule_abilities),
    cards::FieldLaborers!(unit_rule_abilities),
    cards::DiluvianKraken!(unit_rule_abilities),
    cards::DoctorDemetrius!(unit_rule_abilities),
    cards::CrankyOverseer!(unit_rule_abilities),
    cards::Golgor!(unit_rule_abilities),
    cards::SwealandLongship!(unit_rule_abilities),
];

pub const UNIT_RULE_DEATHRITES: &[(&str, &str, UnitRuleDeathriteSpec)] = &[
    cards::MidlandArmy!(unit_rule_deathrites),
    cards::NoisomeTwosome!(unit_rule_deathrites),
];
