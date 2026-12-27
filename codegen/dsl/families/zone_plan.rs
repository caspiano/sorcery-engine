use crate::declarations::Target::WaterSite;
use crate::dsl::{cards, movement::{target, Subject::AbovegroundUnit}};
use super::*;

cards::register! {
    pub(crate) RULES: (&str, &str, ZonePlan) => zone_plan;
}
