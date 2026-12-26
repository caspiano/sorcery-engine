use crate::dsl::book;
use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub const IMMEDIATE_MAGIC_RULES: &[(&str, Target, ImmediateMagicRuleSpec)] = &[
    cards::Consecrate!(immediate_magic),
    cards::CriticalStrike!(immediate_magic),
    cards::Desecrate!(immediate_magic),
    cards::FeignDeath!(immediate_magic),
    cards::FireHarpoons!(immediate_magic),
    cards::GiftOfTheRaven!(immediate_magic),
    cards::GroundSlam!(immediate_magic),
    cards::HowlFromBeyond!(immediate_magic),
    cards::Infiltrate!(immediate_magic),
    cards::IntoTheAbyss!(immediate_magic),
    cards::KissOfJudas!(immediate_magic),
    cards::Necronomiconcert!(immediate_magic),
    cards::Onslaught!(immediate_magic),
    cards::SearingTruth!(immediate_magic),
    cards::ShieldWall!(immediate_magic),
    cards::SpinAttack!(immediate_magic),
    cards::Telekinesis!(immediate_magic),
    cards::TrialByWater!(immediate_magic),
    cards::TwistOfFate!(immediate_magic),
];

// Site deck-look rules: (kind, full text, OrderRule variant).
pub const DECK_LOOK_RULES: &[(&str, &str, DeckLookSpec)] = &[
    cards::Observatory!(deck_look),
    cards::Crossroads!(deck_look),
    cards::KelpCavern!(deck_look),
];

pub const WATER_FLOOD_RULES: &[(&str, &str, WaterFloodRule)] = &[
    cards::AvatarOfWater!(water_flood),
    cards::Waveshaper!(water_flood),
];

// Artifact end-of-turn egg life rules: (kind, full text, Egg struct literal).
pub const EGG_RULES: &[(&str, &str, i16)] = &[
    cards::AngelsEgg!(egg),
    cards::DevilsEgg!(egg),
];

pub const DEATH_LIFE_RULES: &[(&str, &str, DeathLifeSpec)] = &[
    cards::AlabasterBox!(death_life),
    cards::BleedingSkull!(death_life),
];

// Ongoing unit transport checked before silence/disable: (kind, full text, UnitTransport variant).
pub const UNIT_TRANSPORT_ONGOING: &[(&str, &str, &str)] = &[
    cards::BrobdingnagBullfrog!(unit_transport_ongoing),
];

pub const UNIT_TRANSPORTS: &[(&str, &str, UnitTransportSpec)] = &[
    cards::HaastEagle!(unit_transports),
    cards::Hyperparasite!(unit_transports),
    cards::PhantomSteed!(unit_transports),
    cards::ZephyranneAirship!(unit_transports),
    cards::Stagecoach!(unit_transports),
];

pub const OMPHALOS_ELEMENTS: &[(&str, &str, OmphalosElements)] = &[
    cards::AlgorOmphalos!(omphalos_elements),
    cards::CharOmphalos!(omphalos_elements),
    cards::DankOmphalos!(omphalos_elements),
    cards::TorridOmphalos!(omphalos_elements),
];

pub const CRADLE_ARTIFACTS: &[(&str, &str, &str)] = &[
    cards::CradleOfEtherrum!(cradle_artifacts),
];

pub const DEATHSPEAKER_AVATARS: &[(&str, &str, &str)] = &[
    cards::Deathspeaker!(deathspeaker_avatars),
];

pub const EQUIPMENT_RANGED_RANGE: &[(&str, &str, u8)] = &[
    cards::FailNotBow!(equipment_ranged_range),
    cards::TruesightCrossbow!(equipment_ranged_range),
    cards::PeacemakerArbalest!(equipment_ranged_range),
];

pub const SURFACE_RANGE_SITES: &[(&str, &str, &str)] =
    &[cards::VantageHills!(surface_range_sites)];
