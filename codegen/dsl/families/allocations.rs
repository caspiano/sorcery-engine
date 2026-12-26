use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub(crate) const PLANS: &[(&str, Plan)] = &[
    cards::AbyssalAssault!(allocations),
    cards::Carrionette!(allocations),
    cards::ChorusOfCondemnation!(allocations),
    cards::DayOfJudgment!(allocations),
    cards::DivineLance!(allocations),
    cards::MajorExplosion!(allocations),
    cards::Recall!(allocations),
    cards::ReturnToNature!(allocations),
    cards::Snowball!(allocations),
    cards::StarSeedsOfUhr!(allocations),
    cards::WreathedInRighteousness!(allocations),
    cards::PolarShift!(allocations),
    cards::Slide!(allocations),
    cards::WhenThePeaksFell!(allocations),
];

pub(crate) const DIRECTIONS: &[(&str, Pattern)] = &[
    cards::ConeOfFlame!(directions),
    cards::FlameStrike!(directions),
    cards::Firebreathing!(directions),
    cards::FrostBreath!(directions),
    cards::BurningHands!(directions),
    cards::LavaFlow!(directions),
    cards::FlameWave!(directions),
];
