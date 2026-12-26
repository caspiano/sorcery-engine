use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

// Aura behaviors match the entire printed effect, including expiry and follow-up.
pub const AURA_BEHAVIORS: &[(&str, &str, AuraBehaviorSpec)] = &[
    cards::Blizzard!(aura_behaviors),
    cards::Sandstorm!(aura_behaviors),
    aura("Minions occupying affected sites lose Airborne and are Immobile. Lasts {turns} of your turns.")
        .apply(AuraBehaviorSpec::EntangleTerrain),
    aura("Lasts {turns} of your turns. When the star falls, you may summon a minion from your hand atop an affected site. It strikes each other unit where it lands.")
        .apply(AuraBehaviorSpec::SummonThenStrikeOnExpiry),
    aura("At the end of your turn, summon a\nFoot Soldier token to each affected enemy site with no units. Lasts {turns} of your turns.")
        .apply(AuraBehaviorSpec::SummonFootSoldiers),
    aura("At the end of your turn, deal 3 damage to a random unit atop affected sites, then you may move Thunderstorm one step.\n\nLasts {turns} of your turns.")
        .apply(AuraBehaviorSpec::DamageRandomThenMayStep { damage: 3 }),
];

// End-of-turn site aura triggers: (kind, full text, timing, effect).
pub const SITE_AURA_END_TRIGGERS: &[(&str, &str, SiteAuraEndTiming, SiteAuraEndEffect)] = &[
    cards::TheBlackPlague!(site_aura_end_triggers),
    cards::TheGreatFamine!(site_aura_end_triggers),
    cards::NoneSurviveTheSun!(site_aura_end_triggers),
    cards::Wildfire!(site_aura_end_triggers),
];

// Single-site aura placement rules are independent of triggered abilities.
pub const SINGLE_SITE_PLACEMENTS: &[(&str, &str, &str)] = &[
    cards::CastlesAblaze!(single_site_placements),
    cards::HamletsAblaze!(single_site_placements),
    cards::RiteOfEruption!(single_site_placements),
    cards::SaltTheEarth!(single_site_placements),
    cards::SowTheEarth!(single_site_placements),
    cards::Wildfire!(single_site_placements),
];

// Start-of-turn destroying/flooding auras: (kind, full text, variant).
pub const START_DESTROY_AURAS: &[(&str, &str, &str)] = &[
    cards::CastlesAblaze!(start_destroy_auras),
    cards::HamletsAblaze!(start_destroy_auras),
    cards::YearOfTheBlaze!(start_destroy_auras),
    cards::TheGreatDrowningOfMen!(start_destroy_auras),
];

// Summon permission and ongoing effects can select different minions.
pub const AURA_SUMMON_RULES: &[(&str, &str, &str)] = &[
    cards::Crusade!(aura_summon),
    cards::Jihad!(aura_summon),
    cards::Eclipse!(aura_summon),
    cards::SummoningSphere!(aura_summon),
];

pub const AURA_FIELD_RULES: &[(&str, &str, &str)] = &[
    cards::Crusade!(aura_field),
    cards::Jihad!(aura_field),
    cards::Eclipse!(aura_field),
    cards::AMidsummerNightsDream!(aura_field),
];

// Static site rules: (kind, full text, variant).
pub const SITE_STATIC_RULES: &[(&str, &str, &str)] = &[
    cards::RiverOfBlood!(site_static),
    cards::Scoria!(site_static),
    cards::Tundra!(site_static),
    cards::ConsecratedGround!(site_static),
    cards::SeaOfAsh!(site_static),
    cards::DonnybrookInn!(site_static),
    cards::TournamentGrounds!(site_static),
];

// Simple site Genesis rules: (kind, full text, variant).
pub const SITE_GENESIS_RULES: &[(&str, &str, &str)] = &[
    cards::HolyGround!(site_genesis),
    cards::PillarOfZeiros!(site_genesis),
    cards::PlaguePits!(site_genesis),
];

// Water/dryness aura rules: (kind, full text, variant).
pub const WATER_AURA_RULES: &[(&str, &str, &str)] = &[
    cards::AtlanteanFate!(water_aura),
    cards::Drought!(water_aura),
    cards::Flood!(water_aura),
];

// Board-level site rules: (kind, full text, variant).
pub const SITE_BOARD_RULES: &[(&str, &str, &str)] = &[
    cards::SmokestacksOfGnaak!(site_board),
    cards::FieldsOfPhyxis!(site_board),
    cards::Floodplain!(site_board),
    cards::VindictiveNation!(site_board),
    cards::CursedLand!(site_board),
    cards::BoulevardOfBones!(site_board),
];

// Parameterised activated site abilities: (kind, full text, SiteActivation literal).
pub const SITE_ACTIVATION_RULES: &[(&str, &str, SiteActivationSpec)] = &[
    cards::AnnualFair!(site_activation),
    cards::Vesuvius!(site_activation),
    cards::TempleOfMoloch!(site_activation),
    cards::TheManorAtDaperyllHill!(site_activation),
    cards::BabaYagasHut!(site_activation),
];

pub const SITE_MODIFIER_RULES: &[(&str, &str, SiteModifierSpec)] = &[
    cards::CityOfGlass!(site_modifier),
    cards::CityOfSouls!(site_modifier),
    cards::CityOfTraitors!(site_modifier),
    cards::PristineParadise!(site_modifier),
    cards::Rubble!(site_modifier),
    cards::WeddingHall!(site_modifier),
    cards::Hellmouth!(site_modifier),
    cards::Iceberg!(site_modifier),
    cards::RootsOfYggdrasil!(site_modifier),
    cards::DarkAlley!(site_modifier),
    cards::OldMortimersDen!(site_modifier),
];

pub const SITE_MODIFIER_GENESIS_RULES: &[(&str, &str, SiteModifierGenesisSpec)] = &[
    cards::Bog!(site_modifier_genesis),
    cards::GhostTown!(site_modifier_genesis),
    cards::DarkTower!(site_modifier_genesis),
    cards::GothicTower!(site_modifier_genesis),
    cards::LoneTower!(site_modifier_genesis),
    cards::Beacon!(site_modifier_genesis),
    cards::TadpolePool!(site_modifier_genesis),
    cards::BabblingBrook!(site_modifier_genesis),
    cards::SilentHills!(site_modifier_genesis),
    cards::Leadworks!(site_modifier_genesis),
    cards::Quagmire!(site_modifier_genesis),
    cards::SmolderingHollow!(site_modifier_genesis),
    cards::SporeSpouts!(site_modifier_genesis),
    cards::OrpheusCrossing!(site_modifier_genesis),
];

pub const SITE_TRIGGER_RULES: &[(&str, &str, SiteTriggerSpec)] = &[
    cards::InnsmouthDock!(site_trigger),
    cards::RiverRapids!(site_trigger),
    cards::WutheringHeights!(site_trigger),
    cards::AstralAlcazar!(site_trigger),
    cards::MismanagedMortuary!(site_trigger),
    cards::WormelowTump!(site_trigger),
    cards::DreadThicket!(site_trigger),
    cards::EndlessFence!(site_trigger),
    cards::GreatWall!(site_trigger),
    cards::ImpenetrableCopse!(site_trigger),
    cards::KorCrematory!(site_trigger),
    cards::MountainPass!(site_trigger),
    cards::MountUssarSanctuary!(site_trigger),
    cards::WateryGrave!(site_trigger),
    cards::Permafrost!(site_trigger),
    cards::PilgrimsShrine!(site_trigger),
    cards::SecretTunnel!(site_trigger),
    cards::UpdraftRidge!(site_trigger),
    cards::Mudflow!(site_trigger),
    cards::FaeCity!(site_trigger),
    cards::ShrikeOrchard!(site_trigger),
    cards::SoldOutCemetery!(site_trigger),
    cards::TrollBridge!(site_trigger),
];

pub const SITE_TRIGGER_GENESIS_RULES: &[(&str, &str, SiteTriggerGenesisSpec)] = &[
    cards::Bonfire!(site_trigger_genesis),
    cards::FieldsOfCamlann!(site_trigger_genesis),
    cards::ForgottenTomb!(site_trigger_genesis),
    cards::FuneralPyre!(site_trigger_genesis),
    cards::HillsideChapel!(site_trigger_genesis),
    cards::Lookout!(site_trigger_genesis),
    cards::Mudslide!(site_trigger_genesis),
    cards::RoadToPerdition!(site_trigger_genesis),
    cards::SphinxSarcophagus!(site_trigger_genesis),
    cards::StingingKelp!(site_trigger_genesis),
    cards::Undertow!(site_trigger_genesis),
];
