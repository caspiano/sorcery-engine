//! Card and Avatar hooks indexed by CardId.

pub mod artifacts_avatars;
pub mod avatars;
pub(crate) mod minions;
pub(crate) mod permanents;
pub(crate) mod units_artifacts;
mod traps;
mod trap_effects;
pub(crate) mod movement;

use crate::cards::CardId;
use crate::effects::{ArtifactHookFn, HookFn, NativeCast, ScriptRegistry, SiteMovementDamage, SiteMovementHook, TrapAbility, UnitAbility};
use crate::generated_cards::CARD_COUNT;

#[derive(Clone, Copy, Default)]
pub struct CardHooks {
    pub genesis: Option<HookFn>,
    pub deathrite: Option<HookFn>,
    pub start_of_turn: Option<HookFn>,
    pub end_of_turn: Option<HookFn>,
    pub artifact_end_of_every_turn: Option<ArtifactHookFn>,
    pub activate_0: Option<HookFn>,
    pub unit_ability_0: Option<UnitAbility>,
    pub trap: Option<TrapAbility>,
    pub site_movement: Option<SiteMovementHook>,
    pub site_movement_damage: Option<SiteMovementDamage>,
}

pub struct StaticScriptRegistry {
    table: Vec<CardHooks>,
}

impl StaticScriptRegistry {
    pub fn build() -> Self {
        let mut table = vec![CardHooks::default(); CARD_COUNT];
        avatars::register(&mut table);
        minions::register(&mut table);
        artifacts_avatars::register(&mut table);
        permanents::register(&mut table);
        units_artifacts::register(&mut table);
        traps::register(&mut table);
        movement::register(&mut table);
        Self { table }
    }
}

impl ScriptRegistry for StaticScriptRegistry {
    fn site_movement(&self, card: CardId) -> Option<SiteMovementHook> {
        self.table.get(card.0 as usize)?.site_movement
    }
    fn site_movement_damage(&self, card: CardId) -> Option<SiteMovementDamage> {
        self.table.get(card.0 as usize)?.site_movement_damage
    }
    fn trap_ability(&self, card: CardId) -> Option<TrapAbility> {
        self.table.get(card.0 as usize)?.trap
    }
    #[inline(always)]
    fn unit_ability(&self, card: CardId, index: u8) -> Option<UnitAbility> {
        if index != 0 {
            return None;
        }
        if let Some(spec) = card.unit_activated() {
            return Some(UnitAbility::Explicit {
                resolve: minions::activated::run_resolve,
                choices: minions::activated::run_choices,
                once_per_turn: spec.once_per_turn,
            });
        }
        if let Some(spec) = card.unit_rule_ability() {
            return Some(UnitAbility::Catalog(crate::effects::CatalogAbility(spec)));
        }
        self.table.get(card.0 as usize)?.unit_ability_0
    }
    #[inline(always)]
    fn native_cast(&self, card: CardId) -> Option<NativeCast> {
        crate::generated_effects::native_group_cast(card)
    }
    #[inline(always)]
    fn genesis(&self, card: CardId) -> Option<HookFn> {
        self.table.get(card.0 as usize).and_then(|h| h.genesis)
    }
    #[inline(always)]
    fn native_deathrite(&self, card: CardId) -> Option<crate::effects::NativeDeathrite> {
        card.hook_deathrite().map(crate::effects::NativeDeathrite)
    }
    #[inline(always)]
    fn deathrite(&self, card: CardId) -> Option<HookFn> {
        if card.unit_rule_deathrite().is_some() {
            return Some(units_artifacts::run_deathrite);
        }
        if card.hook_deathrite().is_some() {
            return Some(minions::deathrite::run);
        }
        self.table.get(card.0 as usize).and_then(|h| h.deathrite)
    }
    #[inline(always)]
    fn start_of_turn(&self, card: CardId) -> Option<HookFn> {
        self.table.get(card.0 as usize).and_then(|h| h.start_of_turn)
    }
    #[inline(always)]
    fn native_end_of_turn(&self, card: CardId) -> Option<crate::effects::NativeEndOfTurn> {
        card.hook_end_of_turn().map(crate::effects::NativeEndOfTurn)
    }
    #[inline(always)]
    fn end_of_turn(&self, card: CardId) -> Option<HookFn> {
        if card.hook_end_of_turn().is_some() {
            return Some(minions::end_of_turn::run);
        }
        self.table.get(card.0 as usize).and_then(|h| h.end_of_turn)
    }
    fn artifact_end_of_every_turn(&self, card: CardId) -> Option<ArtifactHookFn> {
        self.table.get(card.0 as usize)?.artifact_end_of_every_turn
    }
    #[inline(always)]
    fn on_activate(&self, card: CardId, ability_idx: u8) -> Option<HookFn> {
        if ability_idx != 0 {
            return None;
        }
        self.table.get(card.0 as usize).and_then(|h| h.activate_0)
    }
}
