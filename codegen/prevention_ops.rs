#[derive(Clone, Copy, Debug)]
pub(super) enum PrintedPrevention {
    Reduce(i16),
    ImmuneToDeserts,
    ImmuneToFireMagic,
    ImmuneToFireDamage,
    NearbyImmuneToMagic,
    ImmuneToUnits(UnitDamageFilter),
    NearbyAlliesImmuneToUnits {
        source: UnitDamageFilter,
        faeries_only: bool,
    },
    ReduceNearbyAllied(i16),
    PreventFirstDamageEachTurn,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum UnitDamageFilter {
    Tribes,
    PowerAtLeast(i16),
    RangedStrike,
}
