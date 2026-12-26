use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub const ARTIFACT_RULES: &[(&str, &str, ArtifactAbilitySpec)] = &[
    cards::Lance!(artifact),
    cards::IronManTalus!(artifact),
    cards::FlamingSword!(artifact),
    cards::GrimGuisarme!(artifact),
    cards::WickerManikin!(artifact),
    cards::JustARock!(artifact),
    cards::_13TreasuresOfBritain!(artifact),
    cards::Hemogolem!(artifact),
    cards::TombstoneWardens!(artifact),
];
