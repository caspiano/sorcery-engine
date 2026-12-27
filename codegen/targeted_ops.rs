#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Caster {
    Normal,
    AnyAlly,
    SpiritOrUndead,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Below {
    Underwater,
    Underground,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeywordEffect {
    GrantCharge,
    GrantLethal,
    NoKeyword,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SummonAt {
    Square,
    Unit,
    Caster,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Victims {
    Demons,
    Mortals,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    DamageUnit {
        amount: i16,
        untap: bool,
    },
    DamageSurface {
        base: i16,
        per_site: i16,
    },
    Stealth {
        draw_on_enemy_site: bool,
    },
    FloodAndDraw {
        airborne: bool,
    },
    MovementAndDraw {
        steps: i8,
    },
    SacrificeSite {
        draw_sites: usize,
    },
    DisarmEnemies {
        strike_first: bool,
    },
    ControlThisTurn {
        untap: bool,
    },
    MinionsDamageSites {
        amount: i16,
        skip_untap: bool,
    },
    WardTarget,
    BurrowTarget,
    DivideMaxLife {
        divisor: i16,
    },
    Transform {
        form: Token,
    },
    Banish {
        include_carried: bool,
    },
    SurfaceAll {
        from: Below,
        token: Token,
        count: u8,
    },
    KillTarget,
    Boost {
        keyword: KeywordEffect,
        power: i8,
        heal: i16,
        draw: usize,
    },
    Summon {
        at: SummonAt,
        token: Token,
        count: u8,
        draw: usize,
    },
    SilenceThisTurn {
        tap: bool,
        draw: usize,
    },
    SummonCollectionPair {
        first: Token,
        second: Token,
    },
    AirborneUntilStart {
        draw: usize,
    },
    SacrificeMinions {
        power_each: i8,
    },
    DestroyOccupiedSiteAndArtifacts,
    RecoverDeadMinion,
    KillTribeAndTarget {
        tribe: Victims,
    },
    DestroyArtifactOrDisabledMinion,
    TapAlliesToRevealAndCast,
    RandomLanding {
        include_self: bool,
    },
    TeleportToSurface,
    SummonAdjacent {
        token: Token,
        count: u8,
    },
}
