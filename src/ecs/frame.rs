//! Frame identity and one-shot child return slots.

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub struct FrameId(
    #[cfg_attr(
        feature = "ecs-replay",
        serde(with = "crate::ecs::snapshot::decimal_u64")
    )]
    pub(super) u64,
);

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub struct DecisionId(
    #[cfg_attr(
        feature = "ecs-replay",
        serde(with = "crate::ecs::snapshot::decimal_u64")
    )]
    pub(super) u64,
);

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
#[cfg_attr(feature = "ecs-replay", serde(tag = "variant", content = "fields"))]
pub(crate) enum ReturnSlot<R> {
    Empty,
    Waiting(FrameId),
    Ready(R),
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) struct Frame<P, R> {
    pub id: FrameId,
    pub parent: Option<FrameId>,
    pub payload: P,
    pub slot: ReturnSlot<R>,
}
