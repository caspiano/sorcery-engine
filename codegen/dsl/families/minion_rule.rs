use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub(crate) const RULES: &[(&str, &str, MinionRule)] = &[
    cards::Blunderbore!(minion_rule),
    cards::DoomsdayProphet!(minion_rule),
    cards::EarlOfTheIvoryTowers!(minion_rule),
    cards::Finwife!(minion_rule),
    cards::HighgateGuide!(minion_rule),
    cards::JussiPuffins!(minion_rule),
    cards::KingArthur!(minion_rule),
    cards::AccursedAlbatross!(minion_rule),
    cards::GnarledLaborers!(minion_rule),
    cards::MenOfLeng!(minion_rule),
    cards::OminousOwl!(minion_rule),
    cards::PolarBears!(minion_rule),
    cards::PolarExplorers!(minion_rule),
    cards::PutridPresence!(minion_rule),
    cards::SissiMarksmen!(minion_rule),
    cards::SisterStefánia!(minion_rule),
    cards::Undesirables!(minion_rule),
    cards::WhiteHart!(minion_rule),
    cards::SlagSlug!(minion_rule),
    cards::SquirmingMass!(minion_rule),
];
