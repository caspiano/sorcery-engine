use crate::dsl::book;
use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub const MILL: &[GenesisMill] = &[cards::ShallowGrave!(mill)];

pub const DAMAGE_SITE: &[EndTurnSiteDamage] = &[
    cards::CorruptorFreak!(damage_site),
    cards::DesecratorKite!(damage_site),
    cards::GriefLarvae!(damage_site),
];

pub const END_TURN_AREA: &[EndTurnAreaDamage] = &[
    cards::InfernalLegion!(end_turn_area),
    cards::RedbreastRobin!(end_turn_area),
];

pub const GENESIS_COUNTED_DRAW: &[GenesisCountedDraw] = &[
    cards::LeylineHenge!(genesis_counted_draw),
    cards::PrimordialSpring!(genesis_counted_draw),
    cards::Stargazer!(genesis_counted_draw),
];

pub const FIRST_ATTACK_DISCARD: &str =
    book::WizardsDen::TEXT;

/// Wording checks only. Trigger and deck are derived from the clause.
pub const REVIEWED_DRAWS: &[(&str, &str)] = &[
    named("Apprentice Wizard").apply(book::ApprenticeWizard::TEXT),
    named("Wizard's Den").apply(FIRST_ATTACK_DISCARD),
    named("Kettletop Leprechaun").apply(book::KettletopLeprechaun::TEXT),
    named("Land Surveyor").apply(book::LandSurveyor::TEXT),
];

/// Mechanical flags consumed by the rule owners. Card identities live only here.
pub const AVATAR_RULES: &[(&str, &str, &str)] = &[
    cards::Duplicator!(avatar),
    cards::Pathfinder!(avatar),
];
