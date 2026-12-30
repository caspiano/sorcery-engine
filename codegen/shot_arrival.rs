#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnArrival {
    #[cfg_attr(feature = "serde", serde(rename = "MayStrike"))]
    Strike,
    #[cfg_attr(feature = "serde", serde(rename = "MayFight"))]
    Fight,
    #[cfg_attr(feature = "serde", serde(rename = "MaySubmerge"))]
    Submerge,
}
