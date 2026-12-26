use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub(crate) const RULES: &[(&str, &str, TerrainRule)] = &[
    cards::MarinersCurse!(terrain_rule),
    cards::EvilPresence!(terrain_rule),
    cards::MortalSoil!(terrain_rule),
    cards::RestInPeace!(terrain_rule),
    cards::SaltTheEarth!(terrain_rule),
    cards::SowTheEarth!(terrain_rule),
    cards::BowerOfBliss!(terrain_rule),
    cards::GardenOfEden!(terrain_rule),
    cards::Homecoming!(terrain_rule),
    cards::PlanarGate!(terrain_rule),
    cards::VarmintWarrens!(terrain_rule),
];
