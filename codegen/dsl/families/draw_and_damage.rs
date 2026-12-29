use crate::dsl::book;
use crate::dsl::cards;
use crate::operand::{Draw, Subject};
use super::*;
use crate::dsl::printed::*;
use DeckRule::*;

cards::register! {
    pub MILL: GenesisMill => mill;
    pub DAMAGE_SITE: EndTurnSiteDamage => damage_site;
    pub END_TURN_AREA: EndTurnAreaDamage => end_turn_area;
    pub GENESIS_COUNTED_DRAW: GenesisCountedDraw => genesis_counted_draw;
    // Mechanical flags consumed by the rule owners. Card identities live only here.
    pub AVATAR_RULES: (&str, &str, DeckRule) => avatar;
}

pub const FIRST_ATTACK_DISCARD: &str =
    book::WizardsDen::TEXT;

/// Wording checks only. Trigger and deck are derived from the clause.
pub const REVIEWED_DRAWS: &[(&str, &str)] = &[
    named("Apprentice Wizard").apply(book::ApprenticeWizard::TEXT),
    named("Wizard's Den").apply(FIRST_ATTACK_DISCARD),
    named("Kettletop Leprechaun").apply(book::KettletopLeprechaun::TEXT),
    named("Land Surveyor").apply(book::LandSurveyor::TEXT),
];
