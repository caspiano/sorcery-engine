//! Cast programs and their target domains. Identical printings share a plan.
use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub const CASTS: &[(&str, &str, Cast)] = &[
    cards::ArcLightning!(casts),
    cards::Zap!(casts),
    cards::Immolation!(casts),
    cards::DivineHealing!(casts),
    cards::Disenchant!(casts),
    cards::CommonSense!(casts),
    cards::Mesmerism!(casts),
    cards::Shrink!(casts),
    cards::Pollimorph!(casts),
];

pub const TARGET_OVERRIDES: &[(&str, &str, Target)] = &[
    cards::Begone!(target_overrides),
    cards::Disintegrate!(target_overrides),
];

pub const SPECIAL_CASTS: &[(&str, &str, &Operand)] = &[
    cards::WrathOfTheSea!(special_casts),
];

pub const GENESIS_RULES: &[(&str, &str, &Operand)] = &[
    cards::GreatOldOne!(genesis),
    cards::VandalImp!(genesis),
];

pub const SITE_DRAIN: &[(&str, &str, &[Operand])] = &[cards::OrmInfestor!(site_drain)];

pub const DEPTH_CASTS: &[(&str, &str, (Target, &Operand))] = &[
    cards::StormySeas!(depth_casts),
    cards::CaveIn!(depth_casts),
    cards::Bury!(depth_casts),
    cards::Drown!(depth_casts),
];
