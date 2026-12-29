use crate::catalog::OutputCard;
use crate::dsl::cards;
use super::ops::{PullSite::Water as WaterSite, PullSubject::AbovegroundUnit};
use super::*;

#[derive(Clone, Copy)]
enum Terrain { Land, Water }
use Terrain::{Land, Water};

const fn link_contiguous(terrain: Terrain) -> ZonePlan {
    ZonePlan::LinkContiguousSites { water: matches!(terrain, Water) }
}

cards::register! {
    pub(crate) RULES: (&str, &str, ZonePlan) => zone_plan;
}
