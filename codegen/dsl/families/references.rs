use crate::dsl::book;
use crate::dsl::cards;
use crate::dsl::printed::*;

// Keep checking unique attribution after a rule migrates to typed dispatch.
pub const CHECKED_EFFECT_SOURCES: &[(&str, &str, &str, &str)] = &[
    (
        "CITY_OF_SOULS",
        "Site",
        "City of Souls",
        book::CityOfSouls::TEXT,
    ),
    (
        "ORPHEUS_CROSSING",
        "Site",
        "Orpheus' Crossing",
        book::OrpheusCrossing::TEXT,
    ),
    (
        "STINGING_KELP",
        "Site",
        "Stinging Kelp",
        book::StingingKelp::TEXT,
    ),
    (
        "ESTRANGED_LONER",
        "Minion",
        "Estranged Loner",
        book::EstrangedLoner::TEXT,
    ),
    (
        "CONSECRATED_GROUND",
        "Site",
        "Consecrated Ground",
        book::ConsecratedGround::TEXT,
    ),
    (
        "DESECRATED_GROUND",
        "Site",
        "Desecrated Ground",
        book::DesecratedGround::TEXT,
    ),
    (
        "DRUMS_OF_DOOM",
        "Artifact",
        "Drums of Doom",
        book::DrumsOfDoom::TEXT,
    ),
    (
        "HORN_OF_CAERLEON",
        "Artifact",
        "Horn of Caerleon",
        book::HornOfCaerleon::TEXT,
    ),
    (
        "RAISE_NEARBY_DAMAGE",
        "Artifact",
        "Panpipes of Pnom",
        book::PanpipesOfPnom::TEXT,
    ),
    (
        "KNIGHT_CAST_SITE",
        "Site",
        "Tournament Grounds",
        book::TournamentGrounds::TEXT,
    ),
    (
        "JUST_A_ROCK",
        "Artifact",
        "Just a Rock",
        book::JustARock::TEXT,
    ),
    (
        "COMMON_SENSE",
        "Magic",
        "Common Sense",
        book::CommonSense::TEXT,
    ),
    (
        "HEMOGOLEM",
        "Artifact",
        "Hemogolem",
        book::Hemogolem::TEXT,
    ),
    (
        "UNDEAD_ROW_PRIVILEGES",
        "Artifact",
        "Arcade of Bones",
        book::ArcadeOfBones::TEXT,
    ),
    (
        "BLOCK_ENEMY_GROUND_MOVEMENT",
        "Artifact",
        "Bailey",
        book::Bailey::TEXT,
    ),
    (
        "DISABLE_FAERIES_HERE",
        "Artifact",
        "Cold Iron Rod",
        book::ColdIronRod::TEXT,
    ),
    (
        "END_TURN_SHOT",
        "Minion",
        "Colicky Dragonettes",
        book::ColickyDragonettes::TEXT,
    ),
    (
        "GRANT_SITE_SPELLCASTER",
        "Site",
        "Standing Stones",
        book::StandingStones::TEXT,
    ),
    (
        "PREVENT_SITE_AND_MINION_ATTACKS",
        "Site",
        "Dome of Osiros",
        book::DomeOfOsiros::TEXT,
    ),
    (
        "DISABLE_SURFACE_PERMANENTS",
        "Aura",
        "Man-made Ice Age",
        book::ManMadeIceAge::TEXT,
    ),
    (
        "PREVENT_ARTIFACT_DROP",
        "Aura",
        "Cursed Iron",
        book::CursedIron::TEXT,
    ),
    (
        "RESTRICT_AVATARS",
        "Aura",
        "Sphere of Animosity",
        book::SphereOfAnimosity::TEXT,
    ),
    (
        "DAMION_GHOULS",
        "Minion",
        "Young Master Damion",
        book::YoungMasterDamion::TEXT,
    ),
    (
        "SLIMY_TRANSFORM",
        "Minion",
        "Slimy Mutants",
        book::SlimyMutants::LINE_2,
    ),
    (
        "SINTERFEE_SILENCE",
        "Minion",
        "Sinterfee",
        book::Sinterfee::TEXT,
    ),
    (
        "TUSSLIN_TROLLS",
        "Minion",
        "Tusslin' Trolls",
        book::TusslinTrolls::TEXT,
    ),
    (
        "XERAPHINE_KONRUL",
        "Minion",
        "Xeraphine Konrul",
        book::XeraphineKonrul::LINE_2,
    ),
    (
        "SIR_GARETH",
        "Minion",
        "Sir Gareth",
        book::SirGareth::TEXT,
    ),
    (
        "MOVER_OF_MOUNTAINS",
        "Minion",
        "Mover of Mountains",
        book::MoverOfMountains::LINE_2,
    ),
    (
        "LOCUSTS_OF_ILLYRIA",
        "Minion",
        "Locusts of Illyria",
        book::LocustsOfIllyria::LINE_2,
    ),
    (
        "BLOCK_EVIL_ENTRY",
        "Artifact",
        "Crucifix",
        book::Crucifix::LINE_2,
    ),
    (
        "BLOCK_AIRBORNE_ENTRY",
        "Artifact",
        "Scarecrow",
        book::Scarecrow::LINE_2,
    ),
    (
        "DISCOUNT_FIRST_KNIGHT",
        "Avatar",
        "Templar",
        book::Templar::LINE_2,
    ),
    (
        "STRIKE_FIRST_ATTACKING",
        "Minion",
        "Albespine Pikemen",
        book::AlbespinePikemen::TEXT,
    ),
    (
        "ALLIED_SITE_ATTACK_BONUS",
        "Minion",
        "Boudicca",
        book::Boudicca::TEXT,
    ),
    (
        "PROJECTILES_FLY_OVER",
        "Minion",
        "Crawler",
        book::Crawler::TEXT,
    ),
    (
        "PROJECTILES_FLY_OVER_ADJACENT_ALLIES",
        "Minion",
        "Crawling Congregation",
        book::CrawlingCongregation::TEXT,
    ),
    (
        "NO_DEFENSIVE_STRIKE",
        "Minion",
        "Escyllion Cyclops",
        book::EscyllionCyclops::TEXT,
    ),
    (
        "HEAL_ON_DAMAGE",
        "Minion",
        "Flagellant",
        book::Flagellant::TEXT,
    ),
    (
        "SUPPRESS_SITE_THRESHOLD",
        "Minion",
        "Granary Rats",
        book::GranaryRats::TEXT,
    ),
    (
        "LETHAL_TO_EVIL",
        "Minion",
        "Intrepid Hero",
        book::IntrepidHero::TEXT,
    ),
    (
        "FORBID_SOLO_DEFENSE",
        "Minion",
        "Lord of Fear",
        book::LordOfFear::TEXT,
    ),
    (
        "BODY_OF_WATER_POWER",
        "Minion",
        "Lord of Unland",
        book::LordOfUnland::LINE_2,
    ),
    (
        "SUMMON_SKELETON_ON_KILL",
        "Minion",
        "Stygian Archers",
        book::StygianArchers::LINE_2,
    ),
    (
        "UNTAP_ON_ATTACK_KILL",
        "Minion",
        "Tvinnax Berserker",
        book::TvinnaxBerserker::LINE_2,
    ),
    (
        "TAP_NEARBY_SUMMON",
        "Minion",
        "Winter Nymph",
        book::WinterNymph::LINE_2,
    ),
    (
        "PREVENT_DAMAGE_ATTACKING",
        "Minion",
        "Dust Devil",
        book::DustDevil::LINE_2,
    ),
    (
        "COMPEL_ENEMY_ATTACK",
        "Minion",
        "The Green Knight",
        book::TheGreenKnight::LINE_1,
    ),
    (
        "MUST_ATTACK_UNIT",
        "Minion",
        "Tvinnax Berserker",
        book::TvinnaxBerserker::LINE_1,
    ),
    (
        "SENTINEL_TRAP",
        "Artifact",
        "Sentinel Trap",
        book::SentinelTrap::TEXT,
    ),
    (
        "HIGHLAND_PRINCESS",
        "Minion",
        "Highland Princess",
        book::HighlandPrincess::TEXT,
    ),
    (
        "HAYSTACK",
        "Site",
        "Haystack",
        book::Haystack::TEXT,
    ),
];

// Eligibility conferred by other cards or setup, independent of the subject's own text.
pub const CARD_ROLES: &[(&str, &str, &str)] = &[
    ("replaceable_as_rubble", "Site", "Rubble"),
    ("eligible_for_skeleton_sacrifice", "Minion", "Skeleton"),
    ("eligible_for_damion_protection", "Minion", "Ghoul"),
];

pub(crate) const ERUPTION_TEXT: &str = book::RiteOfEruption::TEXT;

pub const PRINTED_RULES: &[(&str, &str, &str)] = &[
    cards::RiteOfEruption!(printed),
    cards::ThinIce!(printed),
    cards::DefilerSpire!(printed),
    cards::IAmColossus!(printed),
];

pub const RULE_PERMISSIONS: &[(&str, &str, &str)] = &[
    cards::Bedrock!(rule_permissions),
    cards::BluecapKnockers!(rule_permissions),
    cards::DeVermisMysteriis!(rule_permissions),
    cards::RiverOfFlame!(rule_permissions),
];

pub const NO_TRIBE: &[&str] = &["Azuridge Caravan"];

// A new Townsfolk expands the site choices but cannot expand this named pair.
pub const NAMED_SUMMONS: &[(&str, &str, &str)] = &[(
    "Magic",
    "Harvest Festival",
    book::HarvestFestival::TEXT,
)];
