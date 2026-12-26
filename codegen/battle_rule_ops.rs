#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BattleRule {
    AttackUnits { limit: usize },
    MoveAttackedAllyAdjacent,
    BoostDefender { power: i8 },
    TeleportWhenAttackedNearby,
    ForbidAttackAndDefense,
    DrawOnAvatarStrikeUnlessPaid { life: i16 },
}
