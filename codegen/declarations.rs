//! Types, validation and lowering shared by the reviewed authoring modules.
#[path = "dsl/families/casting.rs"]
mod casting;
pub(crate) use casting::*;
#[path = "dsl/families/draw_and_damage.rs"]
mod draw_and_damage;
pub(crate) use draw_and_damage::*;
#[path = "dsl/families/named_objects.rs"]
mod named_objects;
pub(crate) use named_objects::*;
#[path = "dsl/families/references.rs"]
mod references;
pub(crate) use references::*;
#[path = "dsl/families/combat.rs"]
mod combat;
pub(crate) use combat::*;
#[path = "dsl/families/sites_and_auras.rs"]
mod sites_and_auras;
pub(crate) use sites_and_auras::*;
#[path = "dsl/families/equipment.rs"]
mod equipment;
pub(crate) use equipment::*;
#[path = "dsl/families/units.rs"]
mod units;
pub(crate) use units::*;
#[path = "dsl/families/spells_and_items.rs"]
mod spells_and_items;
pub(crate) use spells_and_items::*;
#[path = "dsl/families/abilities.rs"]
mod abilities;
pub(crate) use abilities::*;
#[path = "dsl/families/triggers.rs"]
mod triggers;
pub(crate) use triggers::*;
#[path = "dsl/families/turns_and_zones.rs"]
mod turns_and_zones;
pub(crate) use turns_and_zones::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    AdjacentMinion,
    AlliedSite,
    AllyMinion,
    AllyUnit,
    AnyAvatar,
    AnySite,
    Artifact,
    Bless,
    Boil,
    CastIntoExile,
    CemeteryMinion,
    Duel,
    EnemyMinion,
    EnemyUnit,
    EvilAllyUnit,
    EvilMinion,
    Extinguish,
    FireHarpoons,
    CasterOrAlliedWard,
    Incinerate,
    IntoTheAbyss,
    LandSite,
    LocationWithinTwoSteps,
    MinionAtCaster,
    MinionOrArtifact,
    MortalMinion,
    AnyMinion,
    NearbyAlliedUndead,
    NearbyEvilMinion,
    NearbyMinion,
    NearbySite,
    NearbyUnit,
    None,
    Opponent,
    PlayerAvatar,
    RandomUnitAtLocation,
    SacrificeUndead,
    OtherMinion,
    NearbyArtifactOrDisabledMinion,
    Site,
    SiteWithinTwoSteps,
    Sleep,
    Slide,
    Smite,
    Square,
    Telekinesis,
    TrialByWater,
    Unit,
    UnitInRegion,
    WaterSite,
    Swap,
    Displace,
    WaterLine,
    SquareRotation,
    CardinalDirection,
    WoundedMinion,
}
impl Target {
    /// What an instruction acts on, whether it chooses or targets it.
    pub(crate) fn of(selection: Option<crate::dsl::selection::Selection<Self>>) -> Self {
        selection.map_or(Self::None, |selection| selection.subject())
    }
}

// Reviewed cast records keep target, payload, and caster permission together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cast {
    Damage(i16, Target, bool),
    Aboveground(i16),
    Heal(i16),
    Dispel,
    Search,
    Control,
    Shrink,
    Transform(&'static str),
}

// The family fixes Genesis timing, controller, zones and settlement.
pub struct GenesisMill {
    pub printed: &'static str,
    pub card: &'static str,
    pub ordinal: u16,
    pub count: u8,
    pub scenario: &'static str,
}

pub struct EndTurnSiteDamage {
    pub printed: &'static str,
    pub card: &'static str,
    pub ordinal: u16,
    pub amount: i16,
    pub scenario: &'static str,
}

pub struct EndTurnAreaDamage {
    pub printed: &'static str,
    pub card: &'static str,
    pub ordinal: u16,
    pub amount: i16,
    pub subject: super::operand::Subject,
    pub scenario: &'static str,
}

pub struct GenesisCountedDraw {
    pub kind: &'static str,
    pub instruction:&'static str,
    pub rule: super::operand::Draw,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DrawHook {
    Genesis,
    Deathrite,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SitePlacementSpec {
    ReturnOwned,
    Corner,
    VoidAdjacent,
    ReplaceEliteOrUnique,
    CopyNearby,
    OpenRift,
}

impl std::fmt::Display for SitePlacementSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallRuleSpec {
    BlockAir,
    BlockGround,
    Thorns,
    Burn,
}

impl std::fmt::Display for WallRuleSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

/// Reviewed activated clauses. The source name guards against catalogue drift.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArtifactActivationSpec {
    ManaOrBanish,
    DestroyStructure,
    Weapon(crate::catalog::equipment_rule::Weapon),
    DrawAndTakeDamage,
    GrantSpellcaster,
    BanishForSkeleton,
    StoreSacrifice,
    Purify,
    TeleportAndKill,
    ControlHere,
    LaunchDeadMinion,
    LaunchDiscard,
    PiercingThrow { damage: i16, strike_first: bool },
    Collection { exceptional: bool },
}

impl ArtifactActivationSpec {
    pub(crate) fn equipment(self) -> bool {
        matches!(self, Self::BanishForSkeleton | Self::StoreSacrifice | Self::Purify
            | Self::PiercingThrow { .. } | Self::TeleportAndKill | Self::ControlHere
            | Self::LaunchDeadMinion | Self::LaunchDiscard)
    }

    pub(crate) fn emit(self) -> String {
        use ArtifactActivationSpec::*;
        match self {
            ManaOrBanish => "Ability::Relic(Relic::ManaOrBanish)".into(),
            DestroyStructure => "Ability::Relic(Relic::DestroyStructure)".into(),
            Weapon(w) => format!(
                "Ability::Relic(Relic::Weapon(Weapon {{ cost: WeaponCost::{:?}, target: WeaponTarget::{:?}, damage: {} }}))",
                w.cost, w.target, w.damage
            ),
            DrawAndTakeDamage => "Ability::Relic(Relic::DrawAndTakeDamage)".into(),
            GrantSpellcaster => "Ability::Relic(Relic::GrantSpellcaster)".into(),
            BanishForSkeleton => "Ability::Equipment(Equipment::BanishToSummon(named::Skeleton))".into(),
            StoreSacrifice => "Ability::Equipment(Equipment::StoreSacrifice)".into(),
            Purify => "Ability::Equipment(Equipment::Purify)".into(),
            TeleportAndKill => "Ability::Equipment(Equipment::TeleportAndKill)".into(),
            ControlHere => "Ability::Equipment(Equipment::ControlHere)".into(),
            LaunchDeadMinion => "Ability::Equipment(Equipment::LaunchDeadMinion)".into(),
            LaunchDiscard => "Ability::Equipment(Equipment::LaunchDiscard)".into(),
            PiercingThrow { damage, strike_first } => format!(
                "Ability::Equipment(Equipment::PiercingThrow {{damage:{damage}, strike_first:{strike_first}}})"
            ),
            Collection { exceptional } => format!("Ability::Collection {{ exceptional: {exceptional} }}"),
        }
    }
}

use super::operand::{Operand, Region};
use crate::dsl::printings::{PRINTINGS, Printing, Element};
use super::Card;

pub fn depth_cast(card: &Card) -> Option<(Target, &'static Operand)> {
    crate::dsl::printed::exact(card, DEPTH_CASTS)
}

fn printing(card: &Card) -> Option<&'static Printing> {
    PRINTINGS.iter().find(|p| p.kind == card.kind && p.name == card.name)
}

pub fn element_mask(card: &Card) -> u8 {
    if let Some(element) = printing(card).and_then(|p| p.element) {
        return match element {
            Element::Air => 1, Element::Earth => 2, Element::Fire => 4, Element::Water => 8,
        };
    }
    card.elements.iter().fold(0, |mask, e| mask | match e.as_str() {
        "Air" => 1, "Earth" => 2, "Fire" => 4, "Water" => 8,
        _ => panic!("unknown element {e}"),
    })
}

// All types are granted by a suppressible ability. Keep the feed subtypes
// for catalogue metadata, but exclude them from the printed type mask.
pub fn no_printed_tribes(card: &Card) -> bool {
    printing(card).is_some_and(|p| p.no_printed_tribes)
}

#[test]
fn printed_type_correction_follows_only_the_matching_printing() {
    let mut card = crate::catalogue().into_iter().find(|c| c.name == "Azuridge Caravan").unwrap();
    assert!(!card.subtypes.is_empty());
    assert!(no_printed_tribes(&card));
    card.kind = "Artifact".into();
    assert!(!no_printed_tribes(&card));
    card.kind = "Minion".into();
    card.name = "Alternate caravan".into();
    assert!(!no_printed_tribes(&card));
}

pub fn token(card: &Card) -> bool {
    card.token || printing(card).is_some_and(|p| p.token)
}

/// The basic site that a trap is played as, which its first element decides.
pub fn trap_disguise(card: &Card) -> Option<&'static str> {
    card.has(crate::dsl::traits::Property::Trap).then(|| {
        let element = crate::catalog::ELEMENTS
            .iter()
            .position(|k| card.thresholds[k].as_u64().unwrap_or(0) > 0)
            .expect("trap needs a threshold");
        ["Spire", "Valley", "Wasteland", "Stream"][element]
    })
}

pub fn apply_printing_corrections(cards: &mut [Card]) {
    for card in cards {
        let Some(p) = printing(card) else { continue };
        if let Some(tribe) = p.tribe {
            card.subtypes = vec![tribe.into()];
            if let Some(frame) = p.element {
                card.elements = vec![match frame {
                    Element::Air => "Air", Element::Earth => "Earth",
                    Element::Fire => "Fire", Element::Water => "Water",
                }.into()];
            }
        }
    }
}

// Resumable instructions match the entire printed effect, including any follow-up.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum StrikePolicy {
    UntapAgainstWeaker,
    MayStepAfterRanged,
    HealControllerByDealtDamage,
}

impl StrikePolicy {
    pub fn method(self) -> &'static str {
        match self {
            Self::UntapAgainstWeaker => "attack_trigger",
            Self::MayStepAfterRanged => "steps_after_ranged_strike",
            Self::HealControllerByDealtDamage => "strike_damage_heals",
        }
    }
}

pub fn strikes(card: &super::Card) -> impl Iterator<Item=(&'static str, StrikePolicy)> + '_ {
    STRIKE_RULES.iter().copied().filter(|(line,_)|
        card.kind == "Minion" && card.text.lines().any(|l| l == *line))
}

#[path="sequences.rs"]
pub mod sequences;
#[path="resolutions.rs"]
pub mod resolutions;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuraBehaviorSpec {
    CombatShield,
    EntangleTerrain,
    SummonThenStrikeOnExpiry,
    SummonFootSoldiers,
    DamageRandomThenMayStep { damage: i16 },
}

impl std::fmt::Display for AuraBehaviorSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::CombatShield | Self::EntangleTerrain => write!(f, "{self:?}"),
            Self::SummonThenStrikeOnExpiry => f.write_str("OnExpiry(&const
{
    may_summon_from_hand(minions(),
    Surface).then_strike_at_landing(units().other())
})"),
            Self::SummonFootSoldiers => f.write_str("EndTurn(SummonAtEachEmptyEnemySite(named::FootSoldier), Finish)"),
            Self::DamageRandomThenMayStep { damage } => write!(f, "EndTurn(DamageRandomUnitAtopSites({damage}), MayStep)"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteAuraEndTiming { ControllerTurn, EveryTurn }

impl std::fmt::Display for SiteAuraEndTiming {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteAuraEndEffect {
    KillWeakest,
    KillStrongest,
    Sun { here: i16, elsewhere: i16 },
    Spread { damage: i16 },
}

impl std::fmt::Display for SiteAuraEndEffect {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::KillWeakest | Self::KillStrongest => write!(f, "{self:?}"),
            Self::Sun { here, elsewhere } => write!(f, "DamageThenMove(SurfaceMinions {{ here: {here}, elsewhere: {elsewhere} }}, WestOrDispel)"),
            Self::Spread { damage } => write!(f, "DamageThenMove(UnitsHere({damage}), UnvisitedAdjacentOrDispel)"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SiteActivationSpec {
    pub requires_control: bool,
    pub once_per_turn: bool,
    pub mana_cost: u8,
    pub fire_threshold: u8,
    pub air_threshold: u8,
    pub effect: SiteActivationEffectSpec,
}

impl SiteActivationEffectSpec {
    pub const fn activated(self) -> SiteActivationSpec {
        SiteActivationSpec {
            requires_control: true,
            once_per_turn: false,
            mana_cost: 0,
            fire_threshold: 0,
            air_threshold: 0,
            effect: self,
        }
    }
    pub const fn any_player(self) -> SiteActivationSpec {
        SiteActivationSpec {
            requires_control: false,
            once_per_turn: false,
            mana_cost: 0,
            fire_threshold: 0,
            air_threshold: 0,
            effect: self,
        }
    }
}

impl SiteActivationSpec {
    pub const fn once_per_turn(mut self) -> Self {
        self.once_per_turn = true;
        self
    }
    pub const fn mana(mut self, mana_cost: u8) -> Self {
        self.mana_cost = mana_cost;
        self
    }
    pub const fn fire(mut self, fire_threshold: u8) -> Self {
        self.fire_threshold = fire_threshold;
        self
    }
    pub const fn air(mut self, air_threshold: u8) -> Self {
        self.air_threshold = air_threshold;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteActivationEffectSpec {
    AddTemporaryAffinity,
    DestroyAndDamageNearby { damage: i16 },
    SacrificeMinionHereForMana { mana: u8 },
    DamageEnemyHereAndHeal { damage: i16, life: i16 },
    SwapWithUnoccupiedBackRowSite,
}

impl std::fmt::Display for SiteActivationSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self { requires_control, once_per_turn, mana_cost, fire_threshold, air_threshold, effect } = self;
        write!(f, "SiteActivation {{ requires_control: {requires_control}, once_per_turn: {once_per_turn}, mana_cost: {mana_cost}, fire_threshold: {fire_threshold}, air_threshold: {air_threshold}, effect: SiteActivationEffect::{effect:?} }}")
    }
}

// Typed site modifier declarations (no card-named enum variants).
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteElem { Air, Earth, Fire, Water }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteDrawbackSpec { DestroyWhenDamaged, RedirectDamageToUnit, OpponentMayCastStealthedHere }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteModifierSpec {
    ThresholdBonusMana { element: SiteElem, bonus: u8, drawback: SiteDrawbackSpec },
    NoPrintedMana,
    ManaOnlyWhenEmpty,
    NearbyEvilBurrowing,
    BlockNearbySubmergeToggle,
    DestroyAllOnDeath,
    FirstEntryStealth,
    KillEntryAndBounceAsRubble,
}

impl SiteModifierSpec {
    pub fn emit(self) -> String {
        match self {
            Self::ThresholdBonusMana { element, bonus, drawback } => format!(
                "SiteModifier::ThresholdBonusMana {{ element: Element::{element:?}, bonus: {bonus}, drawback: SiteDrawback::{drawback:?} }}"
            ),
            other => format!("SiteModifier::{other:?}"),
        }
    }
}

// Site-modifying aura rules: (kind, full text, variant).
// Typed site-modifier Genesis declarations (no card-named enum variants).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NearbySiteEffectSpec {
    DisableMinionsAtop,
    SilenceMinionsAtop,
    SilenceSites,
    ImmobileUnits,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteModifierGenesisSpec {
    GrantAtopNearbyTargetUntilNextTurn { keyword: Keyword },
    GainMana { amount: u8 },
    GainManaIfUniqueControlled { amount: u8 },
    GainManaPerNearbyEnemySite { amount: u8 },
    SummonFrogsHere { count: u8, water_threshold: u8, submerged: bool },
    MarkNearbyUntilNextTurn { effect: NearbySiteEffectSpec },
    MarkNearbyDamageBonusThisTurn { bonus: u8 },
    AllowLowPowerCastAnySiteThisTurn { max_power: u8 },
    EnterDeathsDoorAndSummonDead,
}

impl SiteModifierGenesisSpec {
    pub fn emit(self) -> String {
        match self {
            Self::GrantAtopNearbyTargetUntilNextTurn { keyword } => format!(
                "SiteModifierGenesis::GrantAtopNearbyTargetUntilNextTurn {{ keywords: crate::cards::Keywords::{} }}",
                format!("{keyword:?}").to_ascii_uppercase()
            ),
            Self::MarkNearbyUntilNextTurn { effect } => format!(
                "SiteModifierGenesis::MarkNearbyUntilNextTurn {{ effect: NearbySiteEffect::{effect:?} }}"
            ),
            Self::SummonFrogsHere { count, water_threshold, submerged } =>
                format!("SiteModifierGenesis::SummonHere {{ token: named::Frog, count: {count}, water_threshold: {water_threshold}, submerged: {submerged} }}"),
            other => format!("SiteModifierGenesis::{other:?}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteStep {
    Lure(crate::dsl::movement::Lure),
    OnConnectedRivers,
}

// Typed site trigger and movement-rule site declarations (no card-named enum variants).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteTriggerSpec {
    ForceStep(SiteStep),
    ActivateFlyMinionNearby,
    ConnectVoidAdjacency,
    SwapCemeteries,
    ProtectCemetery { earth_threshold: u8 },
    FirstAttackUndefendable,
    BlockVoidEntryOnLandSpan,
    BlockEnemyTopBorderGround,
    BlockIncomingProjectiles,
    BanishCemeteryReplacement { fire_threshold: u8 },
    BlockGroundEntryIfOccupied,
    DeathsDoorFleeHereWithWard { earth_threshold: u8 },
    SummonSkeletonOnNearbyEnemyDrown,
    Departure(departure::Departure),
    ConnectBurrowedAlliedSites,
    FreeAirborneDeparture,
    StartOfTurnRevealNearbyMinions,
    ActivateTapFaerieShoot { damage: i16 },
    OnSummonKillNearbyEnemyBeast { max_power: i16 },
    OnUndeadEntryPushAnotherOneStep,
    FirstLoneEnemyDiscardOrStrike { damage: i16 },
}

#[path = "departure_ops.rs"]
pub(crate) mod departure;

impl SiteTriggerSpec {
    pub fn emit(self) -> String {
        match self {
            Self::Departure(op) => format!("SiteTrigger::Departure(Departure::{op:?})"),
            Self::ForceStep(SiteStep::Lure(_)) => "SiteTrigger::ActivateLureAdjacentMinion".into(),
            Self::ForceStep(SiteStep::OnConnectedRivers) => "SiteTrigger::ActivatePushOnConnectedRivers".into(),
            Self::SummonSkeletonOnNearbyEnemyDrown =>
                "SiteTrigger::SummonOnNearbyEnemyDrown(named::Skeleton)".into(),
            _ => format!("SiteTrigger::{self:?}"),
        }
    }
}

// Typed site trigger Genesis declarations (no card-named enum variants).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteTriggerGenesisSpec {
    MayDestroyNearbyEquipment,
    KeepOneMinionEach { fire_threshold: u8 },
    SearchTopDiscardMinion { look_count: u8 },
    BanishFromOneCemetery { max_count: u8 },
    MayPayTapWardNearbyAlly { mana_cost: u8 },
    RevealOpponentsHand,
    SlideColumnLandUnits,
    ModifyNearbyEvilPowerThisTurn,
    BanishIdenticalPairToDraw,
    DamageMinionsAtWaterBodySite,
    MoveUnitInWaterBody,
}

impl SiteTriggerGenesisSpec {
    pub fn emit(self) -> String {
        format!("SiteTriggerGenesis::{self:?}")
    }
}

// Typed artifact ability declarations (no card-named enum variants).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArtifactAbilitySpec {
    BreakOnFirstStrike { damage: i16 },
    ImmuneToDisableAndForcedMove,
    SplashPowerWeapon,
    DoubleUnitStrikeDamage,
    NonFireSpellcaster,
    CastOntoCarriedArtifactToBanish,
    PickupDrawAndTeleport,
    MirrorLifeLink,
    AnimateOnOpponentTurn,
}

impl ArtifactAbilitySpec {
    pub fn emit(self) -> String {
        format!("ArtifactAbility::{self:?}")
    }
}

// Typed minion Deathrite declarations (no card-named enum variants).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MinionDeathriteSpec {
    DeathriteStrikeNearbyEnemy,
    DeathriteMaySummonFromCollection,
    RevealAndSummon { count: u8, target: &'static str, plural: bool },
}

impl MinionDeathriteSpec {
    pub fn emit(self) -> String {
        match self {
            Self::RevealAndSummon { count, target, .. } => format!(
                "MinionDeathrite::RevealAndSummon {{ count: {count}, target: named::{} }}",
                target.replace(' ', "")
            ),
            Self::DeathriteMaySummonFromCollection =>
                "MinionDeathrite::MaySummonFromCollection(named::HorribleHybrids)".into(),
            _ => format!("MinionDeathrite::{self:?}"),
        }
    }
}

/// Parse a full instruction. The target must already be a reviewed named
/// minion, with a unique definition verified by named_targets.
pub fn reveal_and_summon(card: &Card) -> Option<(&str, MinionDeathriteSpec)> {
    if card.kind != "Minion" {
        return None;
    }
    let mut lines = card.text.lines().filter(|line| line.contains("Deathrite"));
    let line = lines.next()?;
    let body = line.strip_prefix("Deathrite → Reveal your next ")?
        .strip_suffix(" from among them to this site. Put the rest on the bottom in a random order.")?;
    if lines.next().is_some() {
        return None;
    }
    let (amount, name) = body.split_once(" spells, then summon all ")?;
    let count = match amount {
        "two" => 2, "three" => 3, "four" => 4, "five" => 5,
        "six" => 6, "seven" => 7, "eight" => 8, "nine" => 9, "ten" => 10,
        _ => positive_amount(amount)?,
    };
    let mut candidates = NAMED_TARGETS.iter().filter_map(|&(kind, target)| {
        (kind == "Minion" && (name == target || name.strip_suffix('s') == Some(target)))
            .then_some(target)
    });
    let target = candidates.next()?;
    if candidates.next().is_some() {
        return None;
    }
    Some((line, MinionDeathriteSpec::RevealAndSummon { count, target, plural: name != target }))
}

/// Unconditional movement only. Conditional grants have separate eligibility rules.
pub fn bearer_movement(card: &Card) -> Option<(&str, i8)> {
    if card.kind != "Artifact" {
        return None;
    }
    let mut lines = card.text.lines().map(str::trim)
        .filter(|line| line.starts_with("Bearer has Movement +"));
    let line = lines.next()?;
    let amount = positive_amount(line.strip_prefix("Bearer has Movement +")?.strip_suffix('.')?)?;
    if lines.next().is_some() || card.bearer_movement()? != u64::from(amount)
    {
        return None;
    }
    Some((line, amount.try_into().ok()?))
}

pub fn positive_amount(text: &str) -> Option<u8> {
    if text.starts_with('0') || !text.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

pub fn minion_deathrite(card: &Card) -> Option<(&str, MinionDeathriteSpec)> {
    MINION_DEATHRITE_RULES.iter().find_map(|&(kind, text, rule)| {
        (card.kind == kind && card.text == text).then_some((text, rule))
    }).or_else(|| reveal_and_summon(card))
}

pub fn frog_token(c: &Card) -> bool {
    c.kind == "Minion" && printing(c).is_some_and(|p| p.frog)
}
#[derive(Clone,Copy,Debug)]
pub enum Protected {Avatar,Ally,AvatarOrRoyalty}
#[derive(Clone,Copy,Debug)]
pub enum Reach {Nearby,Anywhere,Adjacent}
#[derive(Clone,Copy,Debug)]
pub struct Redirect {pub protected:Protected,pub reach:Reach,pub optional:bool}
impl Redirect {
    pub const fn to(protected: Protected, reach: Reach) -> Self {
        Self { protected, reach, optional: false }
    }
    pub const fn optional(mut self) -> Self {
        self.optional = true;
        self
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Adjacent { Evil, Ward }
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Condition { BearOrSiteInCemetery, Stealthed }
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Keyword { Charge, Lethal, Immobile }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MovementRuleSpec {
    ProtectNearbyEnemyMove,
    ProtectNearbySubmerge,
    DragOnSubmerge,
    DamageOtherOnStop(i16),
}

impl std::fmt::Display for MovementRuleSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ProtectNearbyEnemyMove => f.write_str("ProtectNearby(EnemyMove)"),
            Self::ProtectNearbySubmerge => f.write_str("ProtectNearby(Submerge)"),
            Self::DragOnSubmerge => f.write_str("DragOnSubmerge"),
            Self::DamageOtherOnStop(amount) => write!(f, "DamageOtherOnStop({amount})"),
        }
    }
}

// Source and optionality of the entry choice.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EntryCopySpec {
    NearbyMinion,
    CarriableArtifact,
    EnemyMinion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Forward,
    Horizontal,
}

// Typed passive minion declarations (no card-named enum variants).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MinionPassiveSpec {
    RestrictSelf(Direction),
    FreeSidewaysMovement,
    FreeUnoccupiedLandMovement,
    FreeWaterMovement,
    LifeCompareCastDiscount { discount: u16, more_life: bool },
    ImmuneToImmobilizeAndDisable,
    ChargeIfDeadSqueakers,
    GenesisSummonAndBlockProjectiles,
    FloodOccupiedSite,
    DestroyWhenStruck,
    UntapAfterStrikingUndead,
    HealNearbyAlliesSurvivingDamage,
    OpponentTurnPowerBonus { bonus: i16 },
    PowerPerDeadBeast { per_beast: i16 },
    ImmuneToBanishDestroyModify,
    AirborneWhileWarded,
    DisableAdjacentRestingMinions,
    UntapOnFirstFightEachTurn,
    AttackExcessDamageToSite,
    LoseStealthOnMove,
    GainStealthOnVoidEntry,
    KillEnemiesOnVoidEntry,
    DrawOnFirstCornerEntry,
    ActivateDiscardFireBlast { damage: i16 },
}

impl MinionPassiveSpec {
    pub fn emit(self) -> String {
        match self {
            Self::ChargeIfDeadSqueakers => "MinionPassive::ChargeIfDead { target: named::Squeakers }".into(),
            Self::RestrictSelf(Direction::Horizontal) => "MinionPassive::MoveSidewaysOnly".into(),
            Self::RestrictSelf(Direction::Forward) => "MinionPassive::MoveForwardOnly".into(),
            _ => format!("MinionPassive::{self:?}"),
        }
    }
}

// Typed conditional minion declarations (no card-named enum variants).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MinionConditionSpec {
    PowerIfLostLifeThisTurn { bonus: i16 },
    ChargeAndLethalIfAllyDiedLastTurn,
    DisabledUntilNearbyMortalOrBeastDies,
    FreeCastIfAlliedMortalDiedThisTurn,
    DiesIfItLeavesItsSummoningSite,
    LeapOverAdjacentSites,
    SacrificeSkeletonToSummonFromCemetery { mana_cost: u8, use_skeleton_region: bool },
}

impl MinionConditionSpec {
    pub fn emit(self) -> String {
        format!("MinionCondition::{self:?}")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitAreaSpec {
    Here,
    Nearby,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitFilterSpec {
    Evil,
    Airborne,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GenesisTokenSpec {
    Skeleton,
    FootSoldier,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitGenesisSpec {
    LoseLifePerEvilMinion { include_cemetery: bool, per_minion: i16 },
    GainControlNearbyWardedMinions,
    MillSpellbook { count: usize },
    BounceMinionsHere { filter: UnitFilterSpec },
    KillOtherMinions,
    DrawBottomSpellbook,
    DamageOtherUnits { area: UnitAreaSpec, amount: i16 },
    CoverNearbySitesWithSilencingSnow,
    SummonTokenEachAdjacentSite { token: GenesisTokenSpec },
    SummonTokenHere { token: GenesisTokenSpec, count: u8 },
    WardHereSite,
    TeleportAllDragonsHere,
    FallAsleep,
    StrikeEachEnemyHere,
}

impl UnitGenesisSpec {
    pub fn emit(self) -> String {
        match self {
            Self::LoseLifePerEvilMinion { include_cemetery, per_minion } => {
                format!("UnitGenesis::LoseLifePerEvilMinion {{ include_cemetery: {include_cemetery}, per_minion: {per_minion} }}")
            }
            Self::GainControlNearbyWardedMinions => "UnitGenesis::GainControlNearbyWardedMinions".into(),
            Self::MillSpellbook { count } => format!("UnitGenesis::MillSpellbook {{ count: {count} }}"),
            Self::BounceMinionsHere { filter } => format!("UnitGenesis::BounceMinionsHere {{ filter: UnitFilter::{filter:?} }}"),
            Self::KillOtherMinions => "UnitGenesis::KillOtherMinions".into(),
            Self::DrawBottomSpellbook => "UnitGenesis::DrawBottomSpellbook".into(),
            Self::DamageOtherUnits { area, amount } => {
                format!("UnitGenesis::DamageOtherUnits {{ area: UnitArea::{area:?}, amount: {amount} }}")
            }
            Self::CoverNearbySitesWithSilencingSnow => "UnitGenesis::CoverNearbySitesWithSilencingSnow".into(),
            Self::SummonTokenEachAdjacentSite { token } => {
                format!("UnitGenesis::SummonTokenEachAdjacentSite {{ token: named::{token:?} }}")
            }
            Self::SummonTokenHere { token, count } => {
                format!("UnitGenesis::SummonTokenHere {{ token: named::{token:?}, count: {count} }}")
            }
            Self::WardHereSite => "UnitGenesis::WardHereSite".into(),
            Self::TeleportAllDragonsHere => "UnitGenesis::TeleportAllDragonsHere".into(),
            Self::FallAsleep => "UnitGenesis::FallAsleep".into(),
            Self::StrikeEachEnemyHere => "UnitGenesis::StrikeEachEnemyHere".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitActivatedEffectSpec {
    LureAdjacentEnemy { damage: i16, heal: i16 },
    BreakStealthDestroyNearby { artifacts: bool, disabled_minions: bool },
    BreakStealthDisableNearby { other: bool },
    TapDragAdjacent { may_strike: bool },
    FireSitesAreFireballsThisTurn,
    EncaseNearbyMinionInIce { mana_cost: u8, air_threshold: u8, water_threshold: u8 },
    TapBanishDeadFireMinionsShootProjectile,
    TapTeleportToBurrowTappedMinion,
    PullNearbyEnemyAndTap,
    TapCardinalMoveAndStrikeUntapped { steps: u8 },
    PayManaDrawSpell { mana_cost: u8, count: usize },
    PayManaGainTempPower { mana_cost: u8, bonus: i8 },
    UntapAlliedMinion,
    SacrificeUntapAdjacentEvilAlly,
    AcquireLanceToken,
    BanishDocumentOrCemeteryMagic,
    BanishDeadMinionPeekTopSpell,
    DiscardWaterSiteUntapSelf,
    DiscardSpellDamageRandomOtherHere { damage: i16 },
    TapBanishDeadMinionDamageLocation { range: u8, damage: i16 },
    TapFacingGrid { grid: crate::catalog::core_plans::Grid },
    TapNearbyEnemySkipUntap,
    TeleportNearbyAndTapOthers,
    FlyToWoundedMinion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnitActivatedSpec {
    pub once_per_turn: bool,
    pub effect: UnitActivatedEffectSpec,
}

impl UnitActivatedEffectSpec {
    pub const fn activated(self) -> UnitActivatedSpec {
        UnitActivatedSpec { once_per_turn: false, effect: self }
    }
    pub const fn once_per_turn(self) -> UnitActivatedSpec {
        UnitActivatedSpec { once_per_turn: true, effect: self }
    }
}

impl UnitActivatedSpec {
    pub fn emit(self) -> String {
        let eff = match self.effect {
            UnitActivatedEffectSpec::LureAdjacentEnemy { .. } | UnitActivatedEffectSpec::TapDragAdjacent { .. }
            | UnitActivatedEffectSpec::BreakStealthDisableNearby { .. } | UnitActivatedEffectSpec::BreakStealthDestroyNearby { .. } => format!("UnitActivated::{:?}", self.effect),
            UnitActivatedEffectSpec::FireSitesAreFireballsThisTurn => "UnitActivated::FireSitesAreFireballsThisTurn".into(),
            UnitActivatedEffectSpec::EncaseNearbyMinionInIce { mana_cost, air_threshold, water_threshold } => {
                format!("UnitActivated::EncaseNearbyMinionInIce {{ mana_cost: {mana_cost}, air_threshold: {air_threshold}, water_threshold: {water_threshold} }}")
            }
            UnitActivatedEffectSpec::TapBanishDeadFireMinionsShootProjectile => "UnitActivated::TapBanishDeadFireMinionsShootProjectile".into(),
            UnitActivatedEffectSpec::TapTeleportToBurrowTappedMinion => "UnitActivated::TapTeleportToBurrowTappedMinion".into(),
            UnitActivatedEffectSpec::PullNearbyEnemyAndTap => "UnitActivated::PullNearbyEnemyAndTap".into(),
            UnitActivatedEffectSpec::TapCardinalMoveAndStrikeUntapped { steps } => {
                format!("UnitActivated::TapCardinalMoveAndStrikeUntapped {{ steps: {steps} }}")
            }
            UnitActivatedEffectSpec::PayManaDrawSpell { mana_cost, count } => {
                format!("UnitActivated::PayManaDrawSpell {{ mana_cost: {mana_cost}, count: {count} }}")
            }
            UnitActivatedEffectSpec::PayManaGainTempPower { mana_cost, bonus } => {
                format!("UnitActivated::PayManaGainTempPower {{ mana_cost: {mana_cost}, bonus: {bonus} }}")
            }
            UnitActivatedEffectSpec::UntapAlliedMinion => "UnitActivated::UntapAlliedMinion".into(),
            UnitActivatedEffectSpec::SacrificeUntapAdjacentEvilAlly => "UnitActivated::SacrificeUntapAdjacentEvilAlly".into(),
            UnitActivatedEffectSpec::AcquireLanceToken => "UnitActivated::AcquireArtifact(named::Lance)".into(),
            UnitActivatedEffectSpec::BanishDocumentOrCemeteryMagic => "UnitActivated::BanishDocumentOrCemeteryMagic".into(),
            UnitActivatedEffectSpec::BanishDeadMinionPeekTopSpell => "UnitActivated::BanishDeadMinionPeekTopSpell".into(),
            UnitActivatedEffectSpec::DiscardWaterSiteUntapSelf => "UnitActivated::DiscardWaterSiteUntapSelf".into(),
            UnitActivatedEffectSpec::DiscardSpellDamageRandomOtherHere { damage } => {
                format!("UnitActivated::DiscardSpellDamageRandomOtherHere {{ damage: {damage} }}")
            }
            UnitActivatedEffectSpec::TapBanishDeadMinionDamageLocation { range, damage } => {
                format!("UnitActivated::TapBanishDeadMinionDamageLocation {{ range: {range}, damage: {damage} }}")
            }
            UnitActivatedEffectSpec::TapFacingGrid { grid } => format!(
                "UnitActivated::TapFacingGrid {{ grid: {} }}",
                crate::catalog::core_plans::grid_literal(grid),
            ),
            UnitActivatedEffectSpec::TapNearbyEnemySkipUntap => "UnitActivated::TapNearbyEnemySkipUntap".into(),
            UnitActivatedEffectSpec::TeleportNearbyAndTapOthers => "UnitActivated::TeleportNearbyAndTapOthers".into(),
            UnitActivatedEffectSpec::FlyToWoundedMinion => "UnitActivated::FlyToWoundedMinion".into(),
        };
        format!("UnitActivatedSpec {{ once_per_turn: {}, effect: {eff} }}", self.once_per_turn)
    }
}

mod immediate {
    type Form = &'static str;
    include!("immediate_ops.rs");
}
pub use immediate::ImmediateMagicRule as ImmediateMagicRuleSpec;

impl ImmediateMagicRuleSpec {
    pub fn emit(self) -> String {
        let op = match self {
            Self::WardAndTransformSite { form } | Self::StrikeAndTransformSite { form } => {
                let name = if matches!(self, Self::WardAndTransformSite { .. }) {
                    "WardAndTransformSite"
                } else {
                    "StrikeAndTransformSite"
                };
                let symbol = crate::dsl::book::symbol(form);
                format!("{name} {{ form: named::{symbol} }}")
            }
            _ => format!("{self:?}"),
        };
        format!("ImmediateMagicRule::{op}")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeckLookSpec {
    OrderTopSpells,
    KeepTopSite,
    RaiseBottomSpell,
}

impl std::fmt::Display for DeckLookSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WaterFloodRule {
    pub diagonal_reach: bool,
    pub teleport: bool,
    pub tap_non_submerged: bool,
}

impl std::fmt::Display for WaterFloodRule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

// Artifact end-of-turn liabilities: (kind, full text, Liability variant).

// Artifact nearby-death life rules: (kind, full text, DeathLifeRule struct literal).
#[derive(Clone, Copy, Debug)]
pub struct DeathLifeSpec {
    pub heal_controller: bool,
    pub amount: i16,
}
impl DeathLifeSpec {
    pub const fn heal_controller(amount: i16) -> Self {
        Self { heal_controller: true, amount }
    }
    pub const fn opponent_loses(amount: i16) -> Self {
        Self { heal_controller: false, amount }
    }
}
impl std::fmt::Display for DeathLifeSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DeathLifeRule {{ heal_controller: {}, amount: {} }}", self.heal_controller, self.amount)
    }
}

// Site-granting obelisk life/mana trigger: (kind, full text, constant name).

// Active unit transport rules: (kind, full text, UnitTransport variant).
#[derive(Clone, Copy, Debug)]
pub enum UnitTransportSpec {
    OneWeakerAlliedMinion,
    OneAnyMinion,
    OneAlliedMinion,
    AlliedMinions,
    AnyMinions,
}
impl std::fmt::Display for UnitTransportSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self, f)
    }
}

// Movement trap site rules: (kind, full text, MovementTrap variant).

// Site Genesis trap-reactivation rule: (kind, full text, bool literal).

// First-stop site draw-and-skip-turn trigger: (kind, full text, bool literal).

// Counter-based detonating artifact: (kind, full text, bool literal).

// Avatar/minion availability predicates bound to reviewed instructions.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OmphalosElement { Air, Earth, Fire, Water }

impl OmphalosElement {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Air => "Air",
            Self::Earth => "Earth",
            Self::Fire => "Fire",
            Self::Water => "Water",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OmphalosElements(pub [OmphalosElement; 2]);

impl std::fmt::Display for OmphalosElements {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [first, second] = self.0.map(|element| element.name().to_ascii_uppercase());
        write!(formatter, "Elements::{first} | Elements::{second}")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RandomRule {
    OpposingByUnitController,
    AllByBearerController,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instruction {
    Lives(u16),
    Determine(RandomRule),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Population { HereOrAdjacent, EnemiesInWaterBody }

/// The places that a casting rule names. None of them says at which level: that comes from the minion's abilities.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CastPlace {
    AnySite, WaterSite, EliteOrUniqueSite, SiteWithoutEnemies, AlliedSiteWithEnemy, UnderAnySite,
    Corner, OuterColumn, Void, WithoutNearbyAllies,
}

/// "May" adds a place to the usual ones. "Must" excludes every other place. "Can and must" does both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CastRule {
    ReplaceAvatar, SummonEvil, To { place: CastPlace, may: bool, must: bool }, Discount(Population, u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CastRules {
    items: [CastRule; 4],
    len: usize,
}

impl CastRules {
    const fn single(rule: CastRule) -> Self {
        Self { items: [rule; 4], len: 1 }
    }
    pub const fn as_slice(&self) -> &[CastRule] {
        self.items.split_at(self.len).0
    }
    const fn push(mut self, rule: CastRule) -> Self {
        assert!(self.len < self.items.len(), "too many cast rules");
        self.items[self.len] = rule;
        self.len += 1;
        self
    }
    pub const fn must(self, place: CastPlace) -> Self {
        self.push(CastRule::To { place, may: false, must: true })
    }
    pub const fn discount(self, pop: Population, amount: u8) -> Self {
        self.push(CastRule::Discount(pop, amount))
    }
}

const fn to(place: CastPlace, may: bool, must: bool) -> CastRules {
    CastRules::single(CastRule::To { place, may, must })
}
pub const fn may(place: CastPlace) -> CastRules { to(place, true, false) }
pub const fn must(place: CastPlace) -> CastRules { to(place, false, true) }
pub const fn can_and_must(place: CastPlace) -> CastRules { to(place, true, true) }
pub const fn replace_avatar() -> CastRules { CastRules::single(CastRule::ReplaceAvatar) }
pub const fn summon_evil() -> CastRules { CastRules::single(CastRule::SummonEvil) }
pub const fn discount(pop: Population, amount: u8) -> CastRules {
    CastRules::single(CastRule::Discount(pop, amount))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetRangeSpec {
    Adjacent,
    Nearby,
    Steps(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeathriteTokenSpec {
    Skeleton,
    FootSoldier,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitRuleDeathriteSpec {
    SummonTokenHere { token: DeathriteTokenSpec },
    SummonTokenEachAdjacent { token: DeathriteTokenSpec },
}

impl UnitRuleDeathriteSpec {
    pub fn emit(self) -> String {
        match self {
            Self::SummonTokenHere { token } => format!("UnitRuleDeathrite::SummonTokenHere {{ token: named::{token:?} }}"),
            Self::SummonTokenEachAdjacent { token } => format!("UnitRuleDeathrite::SummonTokenEachAdjacent {{ token: named::{token:?} }}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnitRuleAbilitySpec {
    pub once_per_turn: bool,
    pub effect: UnitRuleAbilityEffectSpec,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitRuleAbilityEffectSpec {
    TapLocationDamage {
        range: TargetRangeSpec,
        amount: i16,
        exclude_self: bool,
        token_per_death: Option<crate::catalog::OutputCard>,
    },
    TapGainMana {
        amount: u8,
    },
    TapSurfaceAndStrikeNearby,
    WardAdjacentOtherMinion,
    DamageAndUntapAdjacentOrdinary {
        amount: i16,
    },
    BanishWeakMinionsAtAdjacent {
        max_power: i16,
    },
    MoveToAdjacentWaterSite,
}

impl UnitRuleAbilityEffectSpec {
    pub const fn activated(self) -> UnitRuleAbilitySpec {
        UnitRuleAbilitySpec { once_per_turn: false, effect: self }
    }
    pub const fn once_per_turn(self) -> UnitRuleAbilitySpec {
        UnitRuleAbilitySpec { once_per_turn: true, effect: self }
    }
}

impl UnitRuleAbilitySpec {
    pub const fn tap_location_damage(range: TargetRangeSpec, amount: i16) -> Self {
        Self {
            once_per_turn: false,
            effect: UnitRuleAbilityEffectSpec::TapLocationDamage {
                range,
                amount,
                exclude_self: false,
                token_per_death: None,
            },
        }
    }
    pub const fn exclude_self(mut self) -> Self {
        if let UnitRuleAbilityEffectSpec::TapLocationDamage { exclude_self, .. } = &mut self.effect {
            *exclude_self = true;
        }
        self
    }
    pub const fn token_per_death(mut self, token: crate::catalog::OutputCard) -> Self {
        if let UnitRuleAbilityEffectSpec::TapLocationDamage { token_per_death, .. } = &mut self.effect {
            *token_per_death = Some(token);
        }
        self
    }
    pub fn emit(self) -> String {
        let eff = match self.effect {
            UnitRuleAbilityEffectSpec::TapLocationDamage { range, amount, exclude_self, token_per_death } => {
                format!("UnitRuleAbility::TapLocationDamage {{ range: TargetRange::{range:?}, amount: {amount}, exclude_self: {exclude_self}, token_per_death: {token_per_death:?} }}")
            }
            UnitRuleAbilityEffectSpec::TapGainMana { amount } => format!("UnitRuleAbility::TapGainMana {{ amount: {amount} }}"),
            UnitRuleAbilityEffectSpec::TapSurfaceAndStrikeNearby => "UnitRuleAbility::TapSurfaceAndStrikeNearby".into(),
            UnitRuleAbilityEffectSpec::WardAdjacentOtherMinion => "UnitRuleAbility::WardAdjacentOtherMinion".into(),
            UnitRuleAbilityEffectSpec::DamageAndUntapAdjacentOrdinary { amount } => {
                format!("UnitRuleAbility::DamageAndUntapAdjacentOrdinary {{ amount: {amount} }}")
            }
            UnitRuleAbilityEffectSpec::BanishWeakMinionsAtAdjacent { max_power } => {
                format!("UnitRuleAbility::BanishWeakMinionsAtAdjacent {{ max_power: {max_power} }}")
            }
            UnitRuleAbilityEffectSpec::MoveToAdjacentWaterSite => "UnitRuleAbility::MoveToAdjacentWaterSite".into(),
        };
        format!("UnitRuleAbilitySpec {{ once_per_turn: {}, effect: {eff} }}", self.once_per_turn)
    }
}

/// One printed instruction, even when both entry and death can fire it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeathTrigger {
    Deathrite(HookDeathriteSpec),
    GenesisAndDeathrite(HookDeathriteSpec),
}

impl DeathTrigger {
    pub fn effect(self) -> HookDeathriteSpec {
        match self {
            Self::Deathrite(effect) | Self::GenesisAndDeathrite(effect) => effect,
        }
    }

    pub fn emit(self) -> String {
        self.effect().emit()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookDeathriteSpec {
    ReturnSelfIfOtherMortal,
    DamageUnitsHere { amount: i16 },
    ReturnSelfToHand,
    ProceedToEndPhase,
    SetPlayersMaxLifeToCurrent,
    SummonTokenHereForOpponent { count: u8 },
    WardAlliedMinion,
    WardHereSite,
    StrikeEachNearbyEnemy,
    KillAdjacentEnemyMinion,
    PlayTopSiteToAdjacentVoidOrRubble,
}

impl HookDeathriteSpec {
    pub fn emit(self) -> String {
        match self {
            Self::ReturnSelfIfOtherMortal => "HookDeathrite::ReturnSelfIfOtherMortal".into(),
            Self::DamageUnitsHere { amount } => format!("HookDeathrite::DamageUnitsHere {{ amount: {amount} }}"),
            Self::ReturnSelfToHand => "HookDeathrite::ReturnSelfToHand".into(),
            Self::ProceedToEndPhase => "HookDeathrite::ProceedToEndPhase".into(),
            Self::SetPlayersMaxLifeToCurrent => "HookDeathrite::SetPlayersMaxLifeToCurrent".into(),
            Self::SummonTokenHereForOpponent { count } => format!("HookDeathrite::SummonTokenHereForOpponent {{ token: named::Skeleton, count: {count} }}"),
            Self::WardAlliedMinion => "HookDeathrite::WardAlliedMinion".into(),
            Self::WardHereSite => "HookDeathrite::WardHereSite".into(),
            Self::StrikeEachNearbyEnemy => "HookDeathrite::StrikeEachNearbyEnemy".into(),
            Self::KillAdjacentEnemyMinion => "HookDeathrite::KillAdjacentEnemyMinion".into(),
            Self::PlayTopSiteToAdjacentVoidOrRubble => "HookDeathrite::PlayTopSiteToAdjacentVoidOrRubble".into(),
        }
    }
}

#[path = "end_turn_ops.rs"]
mod end_turn_ops;
pub(crate) use end_turn_ops::{EndTurnScope, HookEndOfTurn};

impl HookEndOfTurn {
    pub fn emit(self) -> String {
        match self {
            Self::KillSelf => "HookEndOfTurn::KillSelf".into(),
            Self::UntapOtherAlly { scope } => format!("HookEndOfTurn::UntapOtherAlly {{ scope: EndTurnScope::{scope:?} }}"),
            Self::MaySubmerge { scope } => format!("HookEndOfTurn::MaySubmerge {{ scope: EndTurnScope::{scope:?} }}"),
            Self::StrikeSelfOrAdjacent => "HookEndOfTurn::StrikeSelfOrAdjacent".into(),
            Self::MayStep => "HookEndOfTurn::MayStep".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CombatRuleSpec {
    StrikeFirstWhileAttacking,
    NoDamageWhileAttacking,
    NoDefensiveStrike,
    LethalToEvil,
    OtherAlliesSiteAttackBonus { bonus: i16 },
    EnemiesCannotDefendAlone,
    SuppressSiteThreshold,
    OtherAlliesInWaterBodyBonus { bonus: i16 },
    ProjectilesFlyOver { adjacent_allies: bool },
    HealControllerOnDamage { amount: i16 },
}

impl CombatRuleSpec {
    pub fn emit(self) -> String {
        match self {
            Self::StrikeFirstWhileAttacking => "CombatRule::StrikeFirstWhileAttacking".into(),
            Self::NoDamageWhileAttacking => "CombatRule::NoDamageWhileAttacking".into(),
            Self::NoDefensiveStrike => "CombatRule::NoDefensiveStrike".into(),
            Self::LethalToEvil => "CombatRule::LethalToEvil".into(),
            Self::OtherAlliesSiteAttackBonus { bonus } => format!("CombatRule::OtherAlliesSiteAttackBonus {{ bonus: {bonus} }}"),
            Self::EnemiesCannotDefendAlone => "CombatRule::EnemiesCannotDefendAlone".into(),
            Self::SuppressSiteThreshold => "CombatRule::SuppressSiteThreshold".into(),
            Self::OtherAlliesInWaterBodyBonus { bonus } => format!("CombatRule::OtherAlliesInWaterBodyBonus {{ bonus: {bonus} }}"),
            Self::ProjectilesFlyOver { adjacent_allies } => format!("CombatRule::ProjectilesFlyOver {{ adjacent_allies: {adjacent_allies} }}"),
            Self::HealControllerOnDamage { amount } => format!("CombatRule::HealControllerOnDamage {{ amount: {amount} }}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryBlockFilterSpec {
    Evil,
    Airborne,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PermanentStaticRuleSpec {
    UndeadRowPrivileges,
    BlockEnemyGroundMovement,
    DisableFaeriesHere,
    BlockEntry { filter: EntryBlockFilterSpec },
    RaiseNearbyDamageTo { minimum: i16 },
    DiscountFirstKnight { discount: u16 },
}

impl PermanentStaticRuleSpec {
    pub fn emit(self) -> String {
        match self {
            Self::UndeadRowPrivileges => "PermanentStaticRule::UndeadRowPrivileges".into(),
            Self::BlockEnemyGroundMovement => "PermanentStaticRule::BlockEnemyGroundMovement".into(),
            Self::DisableFaeriesHere => "PermanentStaticRule::DisableFaeriesHere".into(),
            Self::BlockEntry { filter } => format!("PermanentStaticRule::BlockEntry {{ filter: EntryBlockFilter::{filter:?} }}"),
            Self::RaiseNearbyDamageTo { minimum } => format!("PermanentStaticRule::RaiseNearbyDamageTo {{ minimum: {minimum} }}"),
            Self::DiscountFirstKnight { discount } => format!("PermanentStaticRule::DiscountFirstKnight {{ discount: {discount} }}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteAuraStaticRuleSpec {
    DisableSurfacePermanents,
    PreventArtifactDropAndDamageBearer { damage: i16 },
    RestrictAvatars,
    GrantSpellcasterHere,
    PreventSiteAndMinionAttacks,
}

impl SiteAuraStaticRuleSpec {
    pub fn emit(self) -> String {
        match self {
            Self::DisableSurfacePermanents => "SiteAuraStaticRule::DisableSurfacePermanents".into(),
            Self::PreventArtifactDropAndDamageBearer { damage } => format!("SiteAuraStaticRule::PreventArtifactDropAndDamageBearer {{ damage: {damage} }}"),
            Self::RestrictAvatars => "SiteAuraStaticRule::RestrictAvatars".into(),
            Self::GrantSpellcasterHere => "SiteAuraStaticRule::GrantSpellcasterHere".into(),
            Self::PreventSiteAndMinionAttacks => "SiteAuraStaticRule::PreventSiteAndMinionAttacks".into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitGroup {
    UnitHere,
    AdjacentMinions,
    SurfaceMinions,
    OtherAdjacentLocation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DamageTrap {
    pub mana: u8,
    pub fire: u8,
    pub group: HitGroup,
    pub amount: i16,
}

impl DamageTrap {
    pub fn emit(self) -> String {
        let Self { mana, fire, group, amount } = self;
        format!("TrapAbility {{ mana: {mana}, thresholds: Thresholds {{ fire: {fire}, ..Thresholds::default() }}, effect: TrapEffect::Damage(TrapDamage::{group:?}({amount})) }}")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MinionEntryRuleSpec {
    EndTurnStrikeAdjacent,
    TransformAllyWithSubmerge { mana_cost: u8 },
    GenesisSilenceAdjacentSite,
    GenesisSummonUndyingGhouls { count: u8 },
    TapNearbySummon,
    UntapOnAttackKill,
    SummonSkeletonOnKill,
    GenesisTapAdjacentEnemyStepAway,
    GenesisTapNearbyEnemyDropAll,
    GenesisDiscardSpellDrawSpell,
    GenesisSacrificeMinionOrDamage { damage: i16 },
    GenesisTaxOpponentSpells { amount: u8 },
    GenesisBounceAdjacentEvilMinion,
}

impl MinionEntryRuleSpec {
    pub fn emit(self) -> String {
        match self {
            Self::EndTurnStrikeAdjacent => "MinionEntryRule::EndTurnStrikeAdjacent".into(),
            Self::TransformAllyWithSubmerge { mana_cost } => format!("MinionEntryRule::TransformAllyWithSubmerge {{ mana_cost: {mana_cost} }}"),
            Self::GenesisSilenceAdjacentSite => "MinionEntryRule::GenesisSilenceAdjacentSite".into(),
            Self::GenesisSummonUndyingGhouls { count } => format!("MinionEntryRule::GenesisSummonProtected {{ minion: named::Ghoul, count: {count} }}"),
            Self::TapNearbySummon => "MinionEntryRule::TapNearbySummon".into(),
            Self::UntapOnAttackKill => "MinionEntryRule::UntapOnAttackKill".into(),
            Self::SummonSkeletonOnKill => "MinionEntryRule::SummonOnKill(named::Skeleton)".into(),
            Self::GenesisTapAdjacentEnemyStepAway => "MinionEntryRule::GenesisTapAdjacentEnemyStepAway".into(),
            Self::GenesisTapNearbyEnemyDropAll => "MinionEntryRule::GenesisTapNearbyEnemyDropAll".into(),
            Self::GenesisDiscardSpellDrawSpell => "MinionEntryRule::GenesisDiscardSpellDrawSpell".into(),
            Self::GenesisSacrificeMinionOrDamage { damage } => format!("MinionEntryRule::GenesisSacrificeMinionOrDamage {{ damage: {damage} }}"),
            Self::GenesisTaxOpponentSpells { amount } => format!("MinionEntryRule::GenesisTaxOpponentSpells {{ amount: {amount} }}"),
            Self::GenesisBounceAdjacentEvilMinion => "MinionEntryRule::GenesisBounceAdjacentEvilMinion".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MinionTriggerRuleSpec {
    RevealTransformAlliedMortal,
    EndTurnBanishTwoReturnOneFromThree,
    CompelEnemyAttack,
    MustAttackUnit,
    GenesisPrivateSpell,
    GenesisStepThenStrikeEnemies,
    GenesisStrikeOrWardNearbyAvatar,
    GenesisBanishFromOneCemetery { count: u8 },
    GenesisStrikeAvatarUnlessDiscard,
    GenesisMayReturnMinionDiedThisTurn,
    GenesisBanishBecomeDemon { count: u8, power_bonus: i8 },
    GenesisMayDamageAdjacent { damage: i16 },
}

impl MinionTriggerRuleSpec {
    pub fn emit(self) -> String {
        match self {
            Self::RevealTransformAlliedMortal => "MinionTriggerRule::RevealTransformAlliedMortal".into(),
            Self::EndTurnBanishTwoReturnOneFromThree => "MinionTriggerRule::EndTurnBanishTwoReturnOneFromThree".into(),
            Self::CompelEnemyAttack => "MinionTriggerRule::CompelEnemyAttack".into(),
            Self::MustAttackUnit => "MinionTriggerRule::MustAttackUnit".into(),
            Self::GenesisPrivateSpell => "MinionTriggerRule::GenesisPrivateSpell".into(),
            Self::GenesisStepThenStrikeEnemies => "MinionTriggerRule::GenesisStepThenStrikeEnemies".into(),
            Self::GenesisStrikeOrWardNearbyAvatar => "MinionTriggerRule::GenesisStrikeOrWardNearbyAvatar".into(),
            Self::GenesisBanishFromOneCemetery { count } => format!("MinionTriggerRule::GenesisBanishFromOneCemetery {{ count: {count} }}"),
            Self::GenesisStrikeAvatarUnlessDiscard => "MinionTriggerRule::GenesisStrikeAvatarUnlessDiscard".into(),
            Self::GenesisMayReturnMinionDiedThisTurn => "MinionTriggerRule::GenesisMayReturnMinionDiedThisTurn".into(),
            Self::GenesisBanishBecomeDemon { count, power_bonus } => format!("MinionTriggerRule::GenesisBanishBecomeDemon {{ count: {count}, power_bonus: {power_bonus} }}"),
            Self::GenesisMayDamageAdjacent { damage } => format!("MinionTriggerRule::GenesisMayDamageAdjacent {{ damage: {damage} }}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitProjectileRuleSpec {
    SacrificeUndeadShoot { damage: i16 },
    EndTurnShoot { damage: i16 },
}

impl UnitProjectileRuleSpec {
    pub fn emit(self) -> String {
        match self {
            Self::SacrificeUndeadShoot { damage } => format!("UnitProjectileRule::SacrificeUndeadShoot {{ damage: {damage} }}"),
            Self::EndTurnShoot { damage } => format!("UnitProjectileRule::EndTurnShoot {{ damage: {damage} }}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnChoiceRuleSpec {
    SwapNearbyEmptySites,
    EndTurnFreezeHere,
    EndTurnCopyNearby,
    EndTurnEatOrShoot,
    GenesisDrawPrivateSpell,
}

impl TurnChoiceRuleSpec {
    pub fn emit(self) -> String {
        match self {
            Self::SwapNearbyEmptySites => "TurnChoiceRule::SwapNearbyEmptySites".into(),
            Self::EndTurnFreezeHere => "TurnChoiceRule::EndTurnFreezeHere".into(),
            Self::EndTurnCopyNearby => "TurnChoiceRule::EndTurnCopyNearby".into(),
            Self::EndTurnEatOrShoot => "TurnChoiceRule::EndTurnEatOrShoot".into(),
            Self::GenesisDrawPrivateSpell => "TurnChoiceRule::GenesisDrawPrivateSpell".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GenesisZoneRuleSpec {
    TapPlayTopSiteMoveLoseAbility,
    GenesisMaySacrificeOtherDraw { count: u8 },
    GenesisPlayTopSiteToAdjacentRubble,
    GenesisPlayOrDrawSite,
}

impl GenesisZoneRuleSpec {
    pub fn emit(self) -> String {
        match self {
            Self::TapPlayTopSiteMoveLoseAbility => "GenesisZoneRule::TapPlayTopSiteMoveLoseAbility".into(),
            Self::GenesisMaySacrificeOtherDraw { count } => format!("GenesisZoneRule::GenesisMaySacrificeOtherDraw {{ count: {count} }}"),
            Self::GenesisPlayTopSiteToAdjacentRubble => "GenesisZoneRule::GenesisPlayTopSiteToAdjacentRubble".into(),
            Self::GenesisPlayOrDrawSite => "GenesisZoneRule::GenesisPlayOrDrawSite".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchRuleSpec {
    DistinctBeastsUpToCostX,
    ExceptionalMortal,
    CheapArtifact,
    LimitOpponentSearchTop { count: usize },
}

impl SearchRuleSpec {
    pub fn emit(self) -> String {
        match self {
            Self::DistinctBeastsUpToCostX => "SearchRule::DistinctBeastsUpToCostX".into(),
            Self::ExceptionalMortal => "SearchRule::ExceptionalMortal".into(),
            Self::CheapArtifact => "SearchRule::CheapArtifact".into(),
            Self::LimitOpponentSearchTop { count } => format!("SearchRule::LimitOpponentSearchTop {{ count: {count} }}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndTurnPolicySpec {
    ClaimUnoccupiedSite,
    MayBurrow,
    UntapIfCastNonFireSpell,
    ReturnToOwnerHand,
    DelayedDestroyTarget,
}

impl EndTurnPolicySpec {
    pub fn emit(self) -> String {
        match self {
            Self::ClaimUnoccupiedSite => "EndTurnPolicy::ClaimUnoccupiedSite".into(),
            Self::MayBurrow => "EndTurnPolicy::MayBurrow".into(),
            Self::UntapIfCastNonFireSpell => "EndTurnPolicy::UntapIfCastNonFireSpell".into(),
            Self::ReturnToOwnerHand => "EndTurnPolicy::ReturnToOwnerHand".into(),
            Self::DelayedDestroyTarget => "EndTurnPolicy::DelayedDestroyTarget".into(),
        }
    }
}

/// The catalogue sometimes joins a turn trigger to an earlier instruction.
/// The ledger can also include a keyword on the preceding line.
#[derive(Clone, Copy, Debug)]
pub struct TurnText {
    pub line: &'static str,
    evidence: Option<(&'static str, &'static str)>,
}
impl TurnText {
    const fn line(line: &'static str) -> Self { Self { line, evidence: None } }

    const fn occurrence(mut self, source: &'static str, key: &'static str) -> Self {
        self.evidence = Some((source, key));
        self
    }

    // Only the projection needs the reviewed fragment. Runtime dispatch
    // continues to follow the printed line, even on a synthetic card.
    pub fn clause(self, kind: &str) -> &'static str {
        let Some((source, key)) = self.evidence else { return self.line };
        crate::dsl::printed::fragment(kind, source, key)
            .unwrap_or_else(|| panic!("missing {kind} turn occurrence {key} for {source}"))
    }

    pub fn on(self, card: &super::Card) -> bool {
        let mut hits = card.text.lines().filter(|line| *line == self.line);
        let found = hits.next().is_some();
        assert!(hits.next().is_none(), "duplicate turn policy on {}: {}", card.name, self.line);
        found
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartTurnPolicySpec {
    AttackOrStepTowardClosestMinion,
    PullNearbyEnemyOneStep,
    EachPlayerDrawPerFaerie,
    PeekTopSiteOrSpellMayBottom,
    MaySacrificeSelfAndOtherArtifactDraw { count: u8 },
    EachPlayerDiscardPerFaerie,
    TapNearbyEnemy,
    WinWithGuests,
}

impl StartTurnPolicySpec {
    pub fn emit(self) -> String {
        match self {
            Self::AttackOrStepTowardClosestMinion => "StartTurnPolicy::AttackOrStepTowardClosestMinion".into(),
            Self::PullNearbyEnemyOneStep => "StartTurnPolicy::PullNearbyEnemyOneStep".into(),
            Self::EachPlayerDrawPerFaerie => "StartTurnPolicy::EachPlayerDrawPerFaerie".into(),
            Self::PeekTopSiteOrSpellMayBottom => "StartTurnPolicy::PeekTopSiteOrSpellMayBottom".into(),
            Self::MaySacrificeSelfAndOtherArtifactDraw { count } => format!("StartTurnPolicy::MaySacrificeSelfAndOtherArtifactDraw {{ count: {count} }}"),
            Self::EachPlayerDiscardPerFaerie => "StartTurnPolicy::EachPlayerDiscardPerFaerie".into(),
            Self::TapNearbyEnemy => "StartTurnPolicy::TapNearbyEnemy".into(),
            Self::WinWithGuests => "StartTurnPolicy::WinWithGuests { guests: [named::KingArthur, named::QueenGuinevere] }".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KillTriggerPolicySpec {
    UntapAttacker,
}

impl KillTriggerPolicySpec {
    pub fn emit(self) -> String {
        match self {
            Self::UntapAttacker => "KillTriggerPolicy::UntapAttacker".into(),
        }
    }
}
