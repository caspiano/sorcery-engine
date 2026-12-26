#[derive(Clone, Copy, Debug)]
pub(crate) enum StaticPowerRule {
    UncontestedNearbyAllies,
    NearbyOrdinaryAlliesOfOrdinaryBearer,
    EvilHere,
}
#[derive(Clone, Copy, Debug)]
pub(crate) enum ChargeRule {
    NearbyMinions,
    NearbyAlliedGiants,
    OtherNearbySpiritsAndFaeries,
    SuppressOnNearbySites,
}
#[derive(Clone, Copy, Debug)]
pub(crate) enum PositionPower {
    AtopTower(i16),
    BackRowWithoutRoyalty(i16),
    FurthestForward(i16),
}
#[derive(Clone, Copy, Debug)]
pub(crate) enum TerrainPower {
    VoidInRow,
    BodyOfWater,
    SpanOfLand,
    AdjacentSites,
    NearbyEarthSites,
}
#[derive(Clone, Copy, Debug)]
pub(crate) enum WardBenefit {
    RealmPower(i16),
    AirborneAndPower(i16),
}
#[derive(Clone, Copy, Debug)]
pub(crate) enum MarkLoss {
    NearbyEnemyStealth,
    RealmEnemyStealth,
    EnemyStealthAtopNearbySites,
    NearbyWard,
}
#[derive(Clone, Copy, Debug)]
pub(crate) enum BearerPower {
    Fixed(i16),
    AfterKill(i16),
    ElementCount,
}
