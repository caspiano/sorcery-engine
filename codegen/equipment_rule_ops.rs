#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EquipmentRule {
    BackRowCourt { draw: u8 },
    CapNearbyStrikes { amount: i16 },
    DisableBearer { enemy_allowed: bool },
    BearerIgnoresSites,
    SilenceAndReattach,
    PreventAlliedDamage { break_at: i16 },
    NearbyStrikes { mandatory: bool, factor: i16 },
    Spellcaster { power_per_cast: i16 },
    LevelOnMatchingCost { draw: u8, win_at: u16 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WeaponCost {
    OnceOnYourTurn,
    TapBearerAndAlly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WeaponTarget {
    AdjacentMinion,
    UnitWithinTwoSteps,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Weapon {
    pub cost: WeaponCost,
    pub target: WeaponTarget,
    pub damage: i16,
}
