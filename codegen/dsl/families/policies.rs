//! Each family keeps its declaration order. Cross-kind families stay together.
use super::*;
use crate::dsl::{cards::grid, traits::Element};
use AnimationRule::*;
use CollectionAccessRule::*;
use CompanionRule::*;
use CourtRule::*;
use EdgeRule::*;
use OpeningRule::*;
use PlunderRule::*;
use TrapRule::*;

#[derive(Clone, Copy)]
pub(super) enum Reach { Adjacent, Nearby }
impl Reach {
    const fn diagonal(self) -> bool { matches!(self, Self::Nearby) }
}
use Reach::{Adjacent, Nearby};

#[derive(Clone, Copy)]
pub(super) enum Terrain { Land, Water }
impl Terrain {
    const fn is_water(self) -> bool { matches!(self, Self::Water) }
}
use Terrain::{Land, Water};

#[derive(Clone, Copy)]
pub(super) enum Side { AnyUnit, EnemiesOnly }
impl Side {
    const fn enemies_only(self) -> bool { matches!(self, Self::EnemiesOnly) }
}
use Side::{AnyUnit, EnemiesOnly};

impl AtlasSpell {
    pub(super) const fn draw_then_may_play(draw: u8, terrain: Terrain) -> Self {
        Self::DrawThenMayPlay { draw, water: terrain.is_water() }
    }
}
impl SiteContact {
    pub(super) const fn crossing_damage(side: Side, amount: i16) -> Self {
        Self::CrossingDamage { enemies_only: side.enemies_only(), amount }
    }
}
impl WaterPursuit {
    pub(super) const fn fight_on_arrival(side: Side) -> Self {
        Self::FightOnArrival { enemies_only: side.enemies_only() }
    }
}
impl SiteEvent {
    pub(super) const fn pull_water_body_one_step() -> Self {
        Self::PullWaterBodyOneStep { minions_only: false }
    }
    pub(super) const fn minions_only(mut self) -> Self {
        if let Self::PullWaterBodyOneStep { minions_only } = &mut self { *minions_only = true; }
        self
    }
}
impl ArtifactCopy {
    pub(super) const fn conjure_carried_copy() -> Self {
        Self::ConjureCarriedCopy { allow_void: false, enter_tapped: false }
    }
    pub(super) const fn allow_void(mut self) -> Self {
        let Self::ConjureCarriedCopy { allow_void, .. } = &mut self;
        *allow_void = true;
        self
    }
}

impl SiteSacrifice {
    pub(super) const fn destroy_site(reach: Reach) -> Self { Self::DestroySite { diagonal: reach.diagonal() } }
}
impl SiteExchange {
    pub(super) const fn on_entry(reach: Reach) -> Self { Self::OnEntry { diagonal: reach.diagonal() } }
}
impl DiggingGrant {
    pub(super) const fn allied_on_sites(reach: Reach) -> Self { Self::AlliedOnSites { diagonal: reach.diagonal() } }
}
impl UnitAction {
    pub(super) const fn tap_throw_for_cost(reach: Reach) -> Self { Self::TapThrowForCost { diagonal: reach.diagonal() } }
}
impl CastReaction {
    pub(super) const fn may_repeat_river_genesis(reach: Reach) -> Self { Self::MayRepeatRiverGenesis { diagonal: reach.diagonal() } }
}
impl RevealGenesis {
    pub(super) const fn hide_carriable_under_site(reach: Reach) -> Self { Self::HideCarriableUnderSite { diagonal: reach.diagonal() } }
}
impl AnimationRule {
    pub(super) const fn tap_to_control_and_animate_at_cost(reach: Reach) -> Self { Self::TapToControlAndAnimateAtCost { diagonal: reach.diagonal() } }
}
impl EncounterGenesis {
    pub(super) const fn fight_two_enemy_minions(reach: Reach) -> Self { Self::FightTwoEnemyMinions { diagonal: reach.diagonal() } }
}
impl Unburrow {
    pub(super) const fn may_repeat_desert_genesis(reach: Reach) -> Self { Self::MayRepeatDesertGenesis { diagonal: reach.diagonal() } }
}
impl Mortality {
    pub(super) const fn return_other_ally_instead(reach: Reach) -> Self { Self::ReturnOtherAllyInstead { diagonal: reach.diagonal() } }
    pub(super) const fn heal_bearer_and_banish_self() -> Self { Self::HealBearerAndBanishSelf { minions_only: false } }
    pub(super) const fn minions_only(mut self) -> Self {
        if let Self::HealBearerAndBanishSelf { minions_only } = &mut self { *minions_only = true; }
        self
    }
}
impl SiteDefence {
    pub(super) const fn prevent_enemy_destruction(reach: Reach) -> Self { Self::PreventEnemyDestruction { diagonal: reach.diagonal() } }
}
impl SummonModifier {
    pub(super) const fn banish_unless_hand_cast(reach: Reach) -> Self { Self::BanishUnlessHandCast { diagonal: reach.diagonal() } }
}
impl ChangeControl {
    pub(super) const fn avatar_discard_to_control(reach: Reach) -> Self { Self::AvatarDiscardToControl { diagonal: reach.diagonal() } }
}
impl TurnEvent {
    pub(super) const fn end_attach_if_abandoned(reach: Reach) -> Self { Self::EndAttachIfAbandoned { diagonal: reach.diagonal() } }
}
impl RelocationSpell {
    pub(super) const fn step_to_water_then_submerge(reach: Reach) -> Self { Self::StepToWaterThenSubmerge { diagonal: reach.diagonal() } }
    pub(super) const fn teleport_ally_then_draw(reach: Reach, draw: u8) -> Self {
        Self::TeleportAllyThenDraw { diagonal: reach.diagonal(), draw }
    }
    pub(super) const fn flood_line_from_allied_water(side: Side) -> Self {
        Self::FloodLineFromAlliedWater { enemies_only: side.enemies_only() }
    }
}
impl Resurrection {
    pub(super) const fn may_return_here_on_site_play(element: Element) -> Self {
        let bit = match element { Element::Air => 1, Element::Earth => 2, Element::Fire => 4, Element::Water => 8 };
        Self::MayReturnHereOnSitePlay { element: bit }
    }
}
impl AttackKill {
    pub(super) const fn may_draw_spells(count: usize) -> Self { Self::DrawSpells { count, optional: true } }
}
impl DestinationPrice {
    pub(super) const fn discount(target: PriceRarity, reach: Reach, less: u8) -> Self {
        Self::Rarity { target, nearby: reach.diagonal(), less }
    }
}
impl SiteFlight {
    pub(super) const fn to_vacancy(air: u8, reach: Reach) -> Self {
        Self::ToVacancy { air, diagonal: reach.diagonal(), once_per_turn: false }
    }
    pub(super) const fn once_per_turn(mut self) -> Self {
        let Self::ToVacancy { once_per_turn, .. } = &mut self;
        *once_per_turn = true;
        self
    }
}
impl MovementTrap {
    pub(super) const fn fling_atop_unit(mana: u8, reach: Reach) -> Self {
        Self::FlingAtopUnit { mana, diagonal: reach.diagonal() }
    }
    pub(super) const fn exchange_sites(mana: u8, reach: Reach) -> Self {
        Self::ExchangeSites { mana, diagonal: reach.diagonal() }
    }
}
impl EntrySpell {
    pub(super) const fn tokens_at_borders(token: crate::catalog::OutputCard, reach: Reach) -> Self {
        Self::TokensAtBorders { token, diagonal: reach.diagonal() }
    }
}
impl CastResponse {
    pub(super) const fn copy_magic(reach: Reach) -> Self {
        Self::CopyNearbyMagic { once_per_turn: false, diagonal: reach.diagonal() }
    }
    pub(super) const fn once_per_turn(mut self) -> Self {
        if let Self::CopyNearbyMagic { once_per_turn, .. } = &mut self { *once_per_turn = true; }
        self
    }
}
impl TurnEvent {
    pub(super) const fn start_move_kill_other_minions(reach: Reach) -> Self {
        Self::StartMoveKillOtherMinions { tap: false, diagonal: reach.diagonal() }
    }
    pub(super) const fn tap(mut self) -> Self {
        if let Self::StartMoveKillOtherMinions { tap, .. } = &mut self { *tap = true; }
        self
    }
}
impl AvatarAction {
    pub(super) const fn fly_from_air_site(reach: Reach) -> Self {
        Self::FlyFromAirSite { once_per_turn: false, diagonal: reach.diagonal() }
    }
    pub(super) const fn once_per_turn(mut self) -> Self {
        if let Self::FlyFromAirSite { once_per_turn, .. } = &mut self { *once_per_turn = true; }
        self
    }
    pub(super) const fn tap_random_damage_by_air_cast(reach: Reach) -> Self {
        Self::TapRandomDamageByAirCast { exclude_self: false, diagonal: reach.diagonal() }
    }
    pub(super) const fn exclude_self(mut self) -> Self {
        if let Self::TapRandomDamageByAirCast { exclude_self, .. } = &mut self { *exclude_self = true; }
        self
    }
}
impl EncounterGenesis {
    pub(super) const fn banish(reach: Reach) -> Self {
        Self::Banish { demons: false, spirits: false, auras: false, diagonal: reach.diagonal() }
    }
    pub(super) const fn demons(mut self) -> Self {
        if let Self::Banish { demons, .. } = &mut self { *demons = true; }
        self
    }
    pub(super) const fn spirits(mut self) -> Self {
        if let Self::Banish { spirits, .. } = &mut self { *spirits = true; }
        self
    }
    pub(super) const fn auras(mut self) -> Self {
        if let Self::Banish { auras, .. } = &mut self { *auras = true; }
        self
    }
}
impl SpecialAction {
    pub(super) const fn fight() -> Self { Self::Fight { each_nearby: false, defer_death: false } }
    pub(super) const fn fight_each_nearby() -> Self { Self::Fight { each_nearby: true, defer_death: false } }
    pub(super) const fn defer_death(mut self) -> Self {
        if let Self::Fight { defer_death, .. } = &mut self { *defer_death = true; }
        self
    }
}
#[derive(Clone, Copy)]
pub(super) enum StrikeTrait { Evil, Bearer, Spellcaster, Voidwalk, Submerge, Burrowing, Frog }
use StrikeTrait::*;

pub(super) const fn bonus_per_trait(amount: i16, traits: &[StrikeTrait]) -> StrikeRider {
    StrikeRider::bonus_per_trait(amount, traits)
}

impl StrikeRider {
    pub(super) const fn bonus_per_trait(amount: i16, traits: &[StrikeTrait]) -> Self {
        let (mut evil, mut bearer, mut caster, mut voidwalk, mut submerge, mut burrowing, mut frog) =
            (false, false, false, false, false, false, false);
        let mut i = 0;
        while i < traits.len() {
            match traits[i] {
                Evil => evil = true,
                Bearer => bearer = true,
                Spellcaster => caster = true,
                Voidwalk => voidwalk = true,
                Submerge => submerge = true,
                Burrowing => burrowing = true,
                Frog => frog = true,
            }
            i += 1;
        }
        Self::BonusPerTrait { amount, evil, bearer, caster, voidwalk, submerge, burrowing, frog }
    }
}
#[path = "policies/artifact.rs"]
mod artifact;
pub(crate) use artifact::*;
#[path = "policies/aura.rs"]
mod aura;
pub(crate) use aura::*;
#[path = "policies/avatar.rs"]
mod avatar;
pub(crate) use avatar::*;
#[path = "policies/magic.rs"]
mod magic;
pub(crate) use magic::*;
#[path = "policies/minion.rs"]
mod minion;
pub(crate) use minion::*;
#[path = "policies/shared.rs"]
mod shared;
pub(crate) use shared::*;
#[path = "policies/site.rs"]
mod site;
pub(crate) use site::*;

pub(super) fn owners() -> Owners {
    let mut owners = Owners::new();
    artifact::index(&mut owners);
    aura::index(&mut owners);
    avatar::index(&mut owners);
    magic::index(&mut owners);
    minion::index(&mut owners);
    shared::index(&mut owners);
    site::index(&mut owners);
    owners
}
