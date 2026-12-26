use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

use DeathTrigger::{Deathrite, GenesisAndDeathrite};
use HookDeathriteSpec::*;

pub const HOOK_DEATHRITE_RULES: &[(&str, &str, DeathTrigger)] = &[
    cards::Bitten!(hook_deathrite),
    cards::CandlemasMonks!(hook_deathrite),
    cards::ClayGolem!(hook_deathrite),
    cards::CrownPrince!(hook_deathrite),
    cards::MartyrsOfTomorrow!(hook_deathrite),
    cards::SacredScarabs!(hook_deathrite),
    cards::SacredStag!(hook_deathrite),
    cards::SirLamorak!(hook_deathrite),
    cards::SirMordred!(hook_deathrite),
    cards::SirTomThumb!(hook_deathrite),
    cards::Hemogoblin!(hook_deathrite),
];

pub const HOOK_END_OF_TURN_RULES: &[(&str, &str, HookEndOfTurn)] = &[
    cards::Ignited!(hook_end_of_turn),
    cards::QuarrelsomeKobolds!(hook_end_of_turn),
    cards::QuestingBeast!(hook_end_of_turn),
    cards::SugarplumPixies!(hook_end_of_turn),
    cards::VatnDraconis!(hook_end_of_turn),
];

pub const COMBAT_RULES: &[(&str, &str, CombatRuleSpec)] = &[
    cards::AlbespinePikemen!(combat),
    cards::DustDevil!(combat),
    cards::EscyllionCyclops!(combat),
    cards::IntrepidHero!(combat),
    cards::Boudicca!(combat),
    cards::LordOfFear!(combat),
    cards::GranaryRats!(combat),
    cards::LordOfUnland!(combat),
    cards::Crawler!(combat),
    cards::CrawlingCongregation!(combat),
    cards::Flagellant!(combat),
];

pub const PERMANENT_STATIC_RULES: &[(&str, &str, PermanentStaticRuleSpec)] = &[
    cards::ArcadeOfBones!(permanent_static),
    cards::Bailey!(permanent_static),
    cards::ColdIronRod!(permanent_static),
    cards::Crucifix!(permanent_static),
    cards::Scarecrow!(permanent_static),
    cards::PanpipesOfPnom!(permanent_static),
    cards::Templar!(permanent_static),
];

pub const SITE_AURA_STATIC_RULES: &[(&str, &str, SiteAuraStaticRuleSpec)] = &[
    cards::ManMadeIceAge!(site_aura_static),
    cards::CursedIron!(site_aura_static),
    cards::SphereOfAnimosity!(site_aura_static),
    cards::StandingStones!(site_aura_static),
    cards::DomeOfOsiros!(site_aura_static),
];

pub const DAMAGE_TRAPS: &[(&str, &str, DamageTrap)] = &[
    cards::CombustingBusts!(damage_traps),
    cards::SpikeTrap!(damage_traps),
    cards::SulfurVents!(damage_traps),
    cards::Supervolcano!(damage_traps),
];

pub const SENTINEL_TRAP_RULES: &[(&str, &str, i16)] = &[
    cards::SentinelTrap!(sentinel_trap),
];

pub const MINION_ENTRY_RULES: &[(&str, &str, MinionEntryRuleSpec)] = &[
    cards::TusslinTrolls!(minion_entry),
    cards::SlimyMutants!(minion_entry),
    cards::Sinterfee!(minion_entry),
    cards::YoungMasterDamion!(minion_entry),
    cards::WinterNymph!(minion_entry),
    cards::TvinnaxBerserker!(minion_entry),
    cards::StygianArchers!(minion_entry),
    cards::Screamer!(minion_entry),
    cards::ShamelessSquire!(minion_entry),
    cards::SistersOfAvalon!(minion_entry),
    cards::Slobbermaw!(minion_entry),
    cards::TaxCollector!(minion_entry),
    cards::TownPriest!(minion_entry),
];
