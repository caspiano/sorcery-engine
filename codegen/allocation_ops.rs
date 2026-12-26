// Grid offsets are (lateral, forward, damage). A centre can be specified by
// the cast or chosen during resolution with a rotation that fits the board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Aim {
    WithinTwo,
    Location,
    PlaceAndRotate,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Origin {
    Projectile,
    AlliedSites,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tribe {
    Monster,
    Undead,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Amount {
    Fixed(i16),
    ArrivalCount,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Plan {
    Directional,
    Grid {
        aim: Aim,
        cells: &'static [(i8, i8, i16)],
        banish_evil: bool,
        ward_centre: bool,
        minions_only: bool,
    },
    DividePower {
        allied: Tribe,
        per_point: i16,
    },
    SummonNearby {
        dead: Tribe,
    },
    TeleportAllies {
        include_avatar: bool,
    },
    FillVoids {
        limit: u8,
    },
    SlideToLimit {
        draw: u8,
    },
    WrapColumns {
        draw: u8,
    },
    Carry {
        from: Origin,
        damage: Amount,
        disable: bool,
    },
    BreakWards {
        initial: i16,
        per_ward: i16,
    },
    EachDiscards {
        caster_first: bool,
    },
    BottomFromOneCemetery {
        limit: u8,
        draw: u8,
    },
}

impl Plan {
    pub(crate) fn draw(self) -> usize {
        match self {
            Self::BottomFromOneCemetery { draw, .. }
            | Self::WrapColumns { draw }
            | Self::SlideToLimit { draw } => usize::from(draw),
            _ => 0,
        }
    }
}
