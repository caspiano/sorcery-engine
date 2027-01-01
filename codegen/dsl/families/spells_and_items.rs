use crate::dsl::book;
use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;
use crate::dsl::selection::Selection;
use DeckLookSpec::*;
use ImmediateMagicRuleSpec::*;
use UnitTransportSpec::*;

cards::register! {
    pub IMMEDIATE_MAGIC_RULES: (&str, Option<Selection<Target>>, ImmediateMagicRuleSpec) => immediate_magic;
    // Site deck-look rules: (kind, full text, OrderRule variant).
    pub DECK_LOOK_RULES: (&str, &str, DeckLookSpec) => deck_look;
    pub WATER_FLOOD_RULES: (&str, &str, WaterFloodRule) => water_flood;
    // Artifact end-of-turn egg life rules: (kind, full text, Egg struct literal).
    pub EGG_RULES: (&str, &str, i16) => egg;
    pub DEATH_LIFE_RULES: (&str, &str, DeathLifeSpec) => death_life;
    // Ongoing unit transport checked before silence/disable: (kind, full text, UnitTransport variant).
    pub UNIT_TRANSPORT_ONGOING: (&str, &str, OngoingTransport) => unit_transport_ongoing;
    pub UNIT_TRANSPORTS: (&str, &str, UnitTransportSpec) => unit_transports;
    pub OMPHALOS_ELEMENTS: (&str, &str, OmphalosElements) => omphalos_elements;
    pub CRADLE_ARTIFACTS: (&str, &str, bool) => cradle_artifacts;
    pub DEATHSPEAKER_AVATARS: (&str, &str, bool) => deathspeaker_avatars;
    pub EQUIPMENT_RANGED_RANGE: (&str, &str, u8) => equipment_ranged_range;
    pub SURFACE_RANGE_SITES: (&str, &str, bool) => surface_range_sites;
}
