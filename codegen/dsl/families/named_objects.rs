use crate::catalog::equipment_rule::{Weapon, WeaponCost, WeaponTarget};
use crate::dsl::book;
use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;
use ArtifactActivationSpec::*;
use SitePlacementSpec::*;
use WallRuleSpec::*;

cards::register! {
    pub UNLIMITED_SPELLS: (&str, &str) => unlimited_spells;
    pub SITE_PLACEMENTS: (&str, &str, SitePlacementSpec) => site_placements;
    pub WALL_RULES: (&str, &str, WallRuleSpec) => wall;
    pub ARTIFACT_ACTIVATIONS: (&str, &str, ArtifactActivationSpec) => artifact_activations;
    // Offer order is observable in seeded games. Townsfolk is a printed name group.
    pub COLLECTION_GENESIS: (&str, &[&str]) => collection_genesis;
}

// The catalogue has Beast and Mortal, but no Bear subtype. Bearserker
// counts in the cemetery and qualifies in play through its effective Mortal type.
pub const BEARS: &[&str] = &[book::BrownBears::NAME, book::PolarBears::NAME, book::Bruin::NAME];

// Alpha cost and symmetric power where the current face differs.
pub const ALPHA_BEAST_PRINTINGS: &[(&str, u8, u8)] = &[(book::PolarBears::NAME, 2, 2)];

/// Named targets outside the Collection Genesis table. Each resolves once at build time.
pub const NAMED_TARGETS: &[(&str, &str)] = &[
    ("Artifact", book::Lance::NAME),
    ("Artifact", book::Treasure::NAME),
    ("Minion", book::KingArthur::NAME),
    ("Minion", book::QueenGuinevere::NAME),
    ("Minion", book::GrandOldBoar::NAME),
    ("Minion", book::PigsOfTheSounder::NAME),
    ("Minion", book::Squeakers::NAME),
    ("Magic", book::Fireball::NAME),
    ("Minion", book::Bruin::NAME),
    ("Minion", book::ElthamTownsfolk::NAME),
    ("Minion", book::FootSoldier::NAME),
    ("Minion", book::Frog::NAME),
    ("Minion", book::SeravaTownsfolk::NAME),
    ("Minion", book::Shoggoth::NAME),
    ("Minion", book::Skeleton::NAME),
    ("Minion", book::Tawny::NAME),
    ("Site", book::ConsecratedGround::NAME),
    ("Site", book::DesecratedGround::NAME),
    ("Site", book::Rubble::NAME),
];

// These effects each have one printed source. Recheck attribution if a
// second source acquires the same clause.
pub const VERTICAL_WRAP_CLAUSE: &str = closing(book::RulerOfThul::TEXT);
