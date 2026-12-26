use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub(crate) const RULES: &[(&str, &str, ZonePlan)] = &[
    cards::GilmanHouse!(zone_plan),
    cards::SinisterPond!(zone_plan),
    cards::ShackledDemon!(zone_plan),
    cards::BindEvil!(zone_plan),
    cards::BlackMass!(zone_plan),
    cards::MarineVoyage!(zone_plan),
    cards::MinecartMadness!(zone_plan),
    cards::Accusation!(zone_plan),
    cards::FeastForCrows!(zone_plan),
    cards::ScorchedEarth!(zone_plan),
    cards::Riptide!(zone_plan),
    cards::PendragonLegacy!(zone_plan),
    cards::WaypointPortal!(zone_plan),
    cards::Shapeshift!(zone_plan),
    cards::Monstermorphosis!(zone_plan),
    cards::SymmetricSuffering!(zone_plan),
];
