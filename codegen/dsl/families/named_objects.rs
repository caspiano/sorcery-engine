use crate::catalog::equipment_rule::{Weapon, WeaponCost, WeaponTarget};
use crate::dsl::book;
use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub const UNLIMITED_SPELLS: &[(&str, &str)] = &[
    cards::GreyWolves!(unlimited_spells),
    cards::RelentlessCrowd!(unlimited_spells),
];

// The catalogue has Beast and Mortal, but no Bear subtype. Bearserker
// counts in the cemetery and qualifies in play through its effective Mortal type.
pub const BEARS: &[&str] = &["Brown Bears", "Polar Bears", "Bruin"];

pub const SITE_PLACEMENTS: &[(&str, &str, SitePlacementSpec)] = &[
    cards::Mirage!(site_placements),
    cards::Cornerstone!(site_placements),
    cards::EdgeOfTheWorld!(site_placements),
    cards::HeirloomLost!(site_placements),
    cards::MirrorRealm!(site_placements),
    cards::RiftValley!(site_placements),
];

pub const WALL_RULES: &[(&str, &str, WallRuleSpec)] = &[
    cards::WallOfAir!(wall),
    cards::WallOfIce!(wall),
    cards::WallOfBrambles!(wall),
    cards::WallOfFire!(wall),
];

// Alpha cost and symmetric power where the current face differs.
pub const ALPHA_BEAST_PRINTINGS: &[(&str, u8, u8)] = &[("Polar Bears", 2, 2)];

pub const ARTIFACT_ACTIVATIONS: &[(&str, &str, ArtifactActivationSpec)] = &[
    cards::FerrymansCoin!(artifact_activations),
    cards::BatteringRam!(artifact_activations),
    cards::BullWhip!(artifact_activations),
    cards::PnakoticManuscript!(artifact_activations),
    cards::SiegeBallista!(artifact_activations),
    cards::WiccanTools!(artifact_activations),
    cards::PileOfSkulls!(artifact_activations),
    cards::Hemogoblet!(artifact_activations),
    cards::HolyWater!(artifact_activations),
    cards::Rhongomyniad!(artifact_activations),
    cards::SpearOfDestiny!(artifact_activations),
    cards::LovePotion!(artifact_activations),
    cards::CorpseCatapult!(artifact_activations),
    cards::PayloadTrebuchet!(artifact_activations),
    cards::SilverBullet!(artifact_activations),
    cards::Toolbox!(artifact_activations),
];

/// Named targets outside the Collection Genesis table. Each resolves once at build time.
pub const NAMED_TARGETS: &[(&str, &str)] = &[
    ("Artifact", "Lance"),
    ("Artifact", "Treasure"),
    ("Minion", "King Arthur"),
    ("Minion", "Queen Guinevere"),
    ("Minion", "Grand Old Boar"),
    ("Minion", "Pigs of the Sounder"),
    ("Minion", "Squeakers"),
    ("Magic", "Fireball"),
    ("Minion", "Bruin"),
    ("Minion", "Eltham Townsfolk"),
    ("Minion", "Foot Soldier"),
    ("Minion", "Frog"),
    ("Minion", "Serava Townsfolk"),
    ("Minion", "Shoggoth"),
    ("Minion", "Skeleton"),
    ("Minion", "Tawny"),
    ("Site", "Consecrated Ground"),
    ("Site", "Desecrated Ground"),
    ("Site", "Rubble"),
];

// Offer order is observable in seeded games. Townsfolk is a printed name group.
pub const COLLECTION_GENESIS: &[(&str, &[&str])] = &[
    cards::MoltenMaar!(collection_genesis),
    cards::ForlornKeep!(collection_genesis),
    cards::ForsakenCrypt!(collection_genesis),
    cards::PeculiarPort!(collection_genesis),
    cards::TroubledTown!(collection_genesis),
];

// These effects each have one printed source. Recheck attribution if a
// second source acquires the same clause.
pub const VERTICAL_WRAP_CLAUSE: &str = book::RulerOfThul::LINE_2;
