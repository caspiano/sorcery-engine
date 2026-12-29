//! Cast programs and their target domains. Identical printings share a plan.
use crate::dsl::{book, cards};
use crate::operand::Recipient;
use super::*;

const fn burrow_target() -> (Target, &'static Operand) {
    (Target::MinionOrArtifact, &Operand::DepthTarget(Region::Underground))
}
const fn burrow_site() -> (Target, &'static Operand) {
    (Target::LandSite, &Operand::DepthSite(Region::Underground))
}
const fn submerge_target() -> (Target, &'static Operand) {
    (Target::MinionOrArtifact, &Operand::DepthTarget(Region::Underwater))
}
const fn submerge_site() -> (Target, &'static Operand) {
    (Target::WaterSite, &Operand::DepthSite(Region::Underwater))
}

cards::register! {
    pub CASTS: (&str, &str, Cast) => casts;
    pub TARGET_OVERRIDES: (&str, &str, Target) => target_overrides;
    pub SPECIAL_CASTS: (&str, &str, &Operand) => special_casts;
    pub GENESIS_RULES: (&str, &str, &Operand) => genesis_operand;
    pub SITE_DRAIN: (&str, &str, &[Operand]) => site_drain;
    pub DEPTH_CASTS: (&str, &str, (Target, &Operand)) => depth_casts;
}
