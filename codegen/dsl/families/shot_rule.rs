use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub(crate) const RULES: &[(&str, &str, ShotRule)] = &[
    cards::ArcaneBarrage!(shot_rule),
    cards::Firebolts!(shot_rule),
    cards::IceShards!(shot_rule),
    cards::Ghostfire!(shot_rule),
    cards::Frostbolt!(shot_rule),
    cards::Fireball!(shot_rule),
    cards::HeatRay!(shot_rule),
    cards::IceLance!(shot_rule),
    cards::BallLightning!(shot_rule),
];
