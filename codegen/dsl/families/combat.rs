use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub const STRIKE_RULES: &[(&str, StrikePolicy)] = &[
    cards::SirKay!(strike),
    cards::KiteArcher!(strike),
    cards::BloodRavens!(strike),
    cards::DaperyllVampire!(strike),
    cards::RenatusTrueblood!(strike),
    cards::SirGalahad!(strike),
    cards::VampireBats!(strike),
];
