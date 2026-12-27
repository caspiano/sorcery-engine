#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lifetime {
    Mask,
    ThisTurn,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Borrow {
    SetAsideDragon {
        unique: bool,
        mana: u8,
        threshold: bool,
        until: Lifetime,
    },
    BanishAvatar {
        mana: u8,
        until: Lifetime,
    },
    FightOtherUnits {
        adjacent_only: bool,
    },
    BanishDeadMinion {
        grant_types: bool,
    },
    PrintedInRealm {
        avatars: bool,
        spellcasters: bool,
    },
    RepeatDeathrite {
        surface_only: bool,
    },
    DestroyStruckSite {
        immobilize: bool,
        digest: u8,
    },
    StepAfterFirstAttack {
        may_attack: bool,
    },
}
