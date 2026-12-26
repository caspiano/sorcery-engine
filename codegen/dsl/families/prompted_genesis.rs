use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub(crate) const RULES: &[(&str, &str, PromptedGenesis)] = &[
    cards::AngryMob!(prompted_genesis),
    cards::BaneWidow!(prompted_genesis),
    cards::DemonHunter!(prompted_genesis),
    cards::GiantKiller!(prompted_genesis),
    cards::Gravedigger!(prompted_genesis),
    cards::Bitten!(prompted_genesis),
    cards::FeyChangeling!(prompted_genesis),
    cards::FrostElemental!(prompted_genesis),
    cards::BitterDeparted!(prompted_genesis),
    cards::Hailstriker!(prompted_genesis),
    cards::ClamorOfHarpies!(prompted_genesis),
    cards::LacunaEntity!(prompted_genesis),
    cards::VirginInPrayer!(prompted_genesis),
];
