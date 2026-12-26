#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PermanentRule {
    OpponentBuries {
        water: bool,
        draw: u8,
    },
    TreasureOnResummon {
        count: u8,
        escape_on_death: bool,
    },
    HideSoul {
        turns: u8,
    },
    KillHereAndAdjacent,
    ToggleBurialHere,
    ConjureBrokenArms,
    OpponentStepsLeavingTreasure {
        steps: u8,
    },
    ConjureTreasureOnEnemySite,
    SacrificeAtSiteInsteadOfDeathOnce,
    OpenArmsMarket {
        discount: u16,
    },
    OccupyAll {
        minimum_voids: u32,
        ignore_sites: bool,
    },
    OpponentDrawsOnNearbyTap {
        spells: usize,
    },
}
