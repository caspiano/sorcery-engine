// Flat, immutable execution vocabulary shared with the standalone engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relation {
    AdjacentEnemy,
    AdjacentDisjointEnemy,
    WeakerMinion,
    NearbyEnemyAtSite,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Actor {
    AnyAlly,
    With(Relation),
    OrdinaryMortal,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ward {
    CheckWard,
    Untargeted,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrikeGuard {
    Always,
    Together,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Striker {
    AllyActor,
    DeclaredMover,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Opponent,
    Controller,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Audience {
    Allies,
    Enemies,
    Everyone,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandFilter {
    KnightSirDame,
    SubmersibleArtifact(u8),
    TradableArtifact,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Damage {
    PrintedPower,
    Fixed(i16),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Actors {
    One,
    Each,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strikes {
    NoStrikes,
    AlongPath(Audience),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    ChooseAlly(Actor),
    ChooseRelative(Relation, Ward),
    ChooseWalker(Actors),
    StartPath(Strikes),
    OfferStep(u8),
    TakeStep,
    RecordArrival(Strikes),
    FinishPath(Actors, Strikes),
    MayStep,
    StepActor,
    SelectPortion,
    BindPortion,
    StrikeHere(Audience),
    ChooseEquipment,
    BreakEquipment,
    Strike(StrikeGuard, Striker),
    GrantFlight,
    Approach,
    FlyStep,
    SwapSteps,
    FightIfBothArrived,
    ChooseCloser,
    StepTarget,
    CheckCastPair,
    ChooseContact,
    PushToContact,
    FreezeObjects(Audience),
    ChoosePush,
    PushOne,
    SelectAtTarget(Audience),
    CollectMore,
    CommonStep,
    MoveTogether,
    ChooseOrigin([u8; 2]),
    ChooseDestination([u8; 2]),
    SelectFits,
    TeleportTogether,
    FreezeBurrowed,
    ChooseAbove,
    Drag(Ward),
    ChooseArea,
    BindSites,
    ChooseCorpseSite,
    ChooseDeadMinion,
    HoldForSite,
    DamageSites(Damage, Audience),
    ChooseHand(HandFilter),
    SummonAtAlly,
    SubmergeHere,
    EqualRarity,
    Exchange,
    OfferAdjacent([Side; 2]),
    PlayAdjacent,
    ChooseSummonLocation(Token),
    SummonTokens(Token, u8),
}
