#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) enum EndTurnScope {
    Here,
    Nearby,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) enum HookEndOfTurn {
    KillSelf,
    UntapOtherAlly { scope: EndTurnScope },
    MaySubmerge { scope: EndTurnScope },
    StrikeSelfOrAdjacent,
    MayStep,
}
