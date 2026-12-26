#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Here,
    Adjacent,
    Nearby,
    Anywhere,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    AnyUnit,
    Minion,
    AlliedMinion,
    Rare,
    Demon,
    Giant,
    Undead,
    Evil,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Kill,
    Ward,
    Burrow,
    Disable,
    Strike,
    ReturnToHand,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptedGenesis {
    Select {
        reach: Reach,
        select: Selection<Subject>,
        optional: bool,
        outcome: Outcome,
    },
    AdjacentArea {
        damage: i16,
        disable: bool,
    },
    MayTeleportToLastKillerAndStrike,
    MoveWeakerHere {
        adjacent_site: bool,
        ignore_regions: bool,
        may_strike: bool,
    },
}
