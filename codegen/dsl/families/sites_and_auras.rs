use crate::dsl::{cards, movement::{Here, Minion}};
use super::*;
use crate::dsl::printed::*;
use AuraBehaviorSpec::*;
use AuraFieldRule::*;
use SingleSitePlacement::*;
use SiteActivationEffectSpec::*;
use SiteBoardRule::*;
use SiteGenesisRule::*;
use SiteModifierGenesisSpec::*;
use SiteModifierSpec::*;
use SiteStaticRule::*;
use SiteTriggerGenesisSpec::*;
use SiteTriggerSpec::*;
use StartDestroyAura::*;
use WaterAuraRule::*;

cards::register! {
    // Aura behaviors match the entire printed effect, including expiry and follow-up.
    pub AURA_BEHAVIORS: (&str, &str, AuraBehaviorSpec) => aura_behaviors;
    // End-of-turn site aura triggers: (kind, full text, timing, effect).
    pub SITE_AURA_END_TRIGGERS: (&str, &str, SiteAuraEndTiming, SiteAuraEndEffect) => site_aura_end_triggers;
    // Single-site aura placement rules are independent of triggered abilities.
    pub SINGLE_SITE_PLACEMENTS: (&str, &str, SingleSitePlacement) => single_site_placements;
    // Start-of-turn destroying/flooding auras: (kind, full text, variant).
    pub START_DESTROY_AURAS: (&str, &str, StartDestroyAura) => start_destroy_auras;
    // Summon permission and ongoing effects can select different minions.
    pub AURA_SUMMON_RULES: (&str, &str, AuraFieldRule) => aura_summon;
    pub AURA_FIELD_RULES: (&str, &str, AuraFieldRule) => aura_field;
    // Static site rules: (kind, full text, variant).
    pub SITE_STATIC_RULES: (&str, &str, SiteStaticRule) => site_static;
    // Simple site Genesis rules: (kind, full text, variant).
    pub SITE_GENESIS_RULES: (&str, &str, SiteGenesisRule) => site_genesis;
    // Water/dryness aura rules: (kind, full text, variant).
    pub WATER_AURA_RULES: (&str, &str, WaterAuraRule) => water_aura;
    // Board-level site rules: (kind, full text, variant).
    pub SITE_BOARD_RULES: (&str, &str, SiteBoardRule) => site_board;
    // Parameterised activated site abilities: (kind, full text, SiteActivation literal).
    pub SITE_ACTIVATION_RULES: (&str, &str, SiteActivationSpec) => site_activation;
    pub SITE_MODIFIER_RULES: (&str, &str, SiteModifierSpec) => site_modifier;
    pub SITE_MODIFIER_GENESIS_RULES: (&str, &str, SiteModifierGenesisSpec) => site_modifier_genesis;
    pub SITE_TRIGGER_RULES: (&str, &str, SiteTriggerSpec) => site_trigger;
    pub SITE_TRIGGER_GENESIS_RULES: (&str, &str, SiteTriggerGenesisSpec) => site_trigger_genesis;
}
