use crate::dsl::cards;
use super::*;

use CombatRuleSpec::*;
use DeathTrigger::{Deathrite, GenesisAndDeathrite};
use HookDeathriteSpec::*;
use MinionEntryRuleSpec::*;
use PermanentStaticRuleSpec::*;
use SiteAuraStaticRuleSpec::*;

cards::register! {
    pub HOOK_DEATHRITE_RULES: (&str, &str, DeathTrigger) => hook_deathrite;
    pub HOOK_END_OF_TURN_RULES: (&str, &str, HookEndOfTurn) => hook_end_of_turn;
    pub COMBAT_RULES: (&str, &str, CombatRuleSpec) => combat;
    pub PERMANENT_STATIC_RULES: (&str, &str, PermanentStaticRuleSpec) => permanent_static;
    pub SITE_AURA_STATIC_RULES: (&str, &str, SiteAuraStaticRuleSpec) => site_aura_static;
    pub DAMAGE_TRAPS: (&str, &str, DamageTrap) => damage_traps;
    pub SENTINEL_TRAP_RULES: (&str, &str, i16) => sentinel_trap;
    pub MINION_ENTRY_RULES: (&str, &str, MinionEntryRuleSpec) => minion_entry;
}
