#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tribe {
    Mortal,
    Undead,
    DemonOrUndead,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DamageArea {
    MinionsHere,
    SurfaceMinions,
    OthersAtTarget,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prelude {
    NoChange,
    DisableHere,
    DestroyBelow,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sites {
    NearAvatar,
    BorderingEnemy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MagicRule {
    Damage {
        area: DamageArea,
        amount: i16,
        before: Prelude,
    },
    Summon {
        token: MagicToken,
        sites: Sites,
    },
    DrawPerUniqueAlly,
    DrawPerAlliedMinionRarity,
    WardAlliesAtTargetSite,
    KillMinionsAtTargetWaterSite,
    RemoveAtLocation {
        tribe: Tribe,
        banish: bool,
        destroy_artifacts: bool,
    },
    BanishFireMinionsAndAurasAtTarget,
    DestroyAllAtTargetSite,
    BounceMinionsAndArtifactsAtTargetSite,
    KillAllMinionsByType {
        tribe: Tribe,
    },
    DestroyEverything,
    DestroyUniqueOrElite,
    BanishNearbyEvil,
    BanishNearbySpiritsAndAurasDrawEach,
    FreezeTargetMinion,
    FreezeNearbyEnemies,
    SleepTargetMinion,
    FullyHealBothAvatars,
    ReturnFromDeathsDoor {
        life: i16,
    },
    GainManaPerAlliedSpellcasterHere {
        mana_per_caster: usize,
    },
    HealAlliesByWaterBodySize,
    BuffEvilSpellcasterSpiritAllies {
        power_bonus: i8,
    },
    ShuffleTargetMinionIntoSpellbook,
}
