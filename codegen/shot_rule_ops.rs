#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShotRule {
    Volley {
        count: Option<u16>,
        damage: i16,
        range: Option<u8>,
        redirect: bool,
        banish_recast: bool,
    },
    DisableAdjacent {
        damage: i16,
    },
    Explode {
        center: i16,
        adjacent: i16,
    },
    PierceAll {
        damage: i16,
    },
    PierceOptional {
        damage: [i16; 3],
    },
    Bounce {
        damage: [i16; 3],
    },
}
