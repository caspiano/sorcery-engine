#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnArrival {
    #[cfg_attr(feature = "ecs-replay", serde(rename = "MayStrike"))]
    Strike,
    #[cfg_attr(feature = "ecs-replay", serde(rename = "MayFight"))]
    Fight,
    #[cfg_attr(feature = "ecs-replay", serde(rename = "MaySubmerge"))]
    Submerge,
}
