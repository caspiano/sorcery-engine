use crate::dsl::book;
use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub(crate) const SITE_CASTER_GRANT: &[Definition<SiteCasterGrant>] = &[cards::MerlinsTower!(site_caster_grant)];

pub(crate) const DIGGING_GRANT: &[Definition<DiggingGrant>] = &[
    cards::KingdomOfAgartha!(digging_grant),
    cards::DwarvenDiggingTeam!(digging_grant),
];

pub(crate) const COLLECTION_ACCESS: &[Definition<CollectionAccessRule>] = &[
    cards::BureauOfOccultControl!(collection_access),
    cards::EriksCuriosa!(collection_access),
    cards::ElderRuins!(collection_access),
    cards::ReleaseTheHounds!(collection_access),
    cards::FlameOfTheFirstOnes!(collection_access),
];

pub(crate) const SITE_UPKEEP: &[Definition<SiteUpkeep>] = &[cards::BlackObelisk!(site_upkeep)];

pub(crate) const EQUIPMENT_PERMISSION: &[Definition<EquipmentPermission>] = &[
    cards::TabulaRasa!(equipment_permission),
    cards::ThievingMagpie!(equipment_permission),
];

pub(crate) const EDGE_RULE: &[Definition<EdgeRule>] = &[
    cards::MagellanGlobe!(edge_rule),
    cards::FlatRealmSociety!(edge_rule),
];

pub(crate) const CAST_REACTION: &[Definition<CastReaction>] = &[
    cards::MobbedCourt!(cast_reaction),
    cards::ThumbScrews!(cast_reaction),
    cards::FenvaleMuse!(cast_reaction),
    cards::Sturmgeist!(cast_reaction),
    cards::RingOfMorrigan!(cast_reaction),
];

pub(crate) const SUMMON_MODIFIER: &[Definition<SummonModifier>] = &[
    cards::MockCourt!(summon_modifier),
    cards::OrderOfTheWhiteWing!(summon_modifier),
    cards::AwakenedMummies!(summon_modifier),
];

pub(crate) const AMBUSH: &[Definition<Ambush>] = &[cards::JackTheRipper!(ambush)];

pub(crate) const TRAVEL: &[Definition<Travel>] = &[
    cards::Blaze!(travel),
    cards::GrappleShot!(travel),
    cards::MeatHook!(travel),
];

pub(crate) const COLLECTION_ENTRY: &[Definition<CollectionEntry>] = &[cards::AncientThaw!(collection_entry)];

pub(crate) const ON_UNBURROW: &[Definition<Unburrow>] = &[cards::KhamaseenMummy!(on_unburrow)];

pub(crate) const COURT_RULE: &[Definition<CourtRule>] = &[
    cards::OverflowingCourt!(court_rule),
    cards::Blightstone!(court_rule),
    cards::CourtOfEquity!(court_rule),
    cards::MaddeningBells!(court_rule),
    cards::PhilosophersStone!(court_rule),
];

pub(crate) const CHANGE_CONTROL: &[Definition<ChangeControl>] = &[
    cards::AssimilatorSnail!(change_control),
    cards::SeasonedSellsword!(change_control),
    cards::PeaceOffering!(change_control),
    cards::PuppetMaster!(change_control),
    cards::DarkestDungeon!(change_control),
];

pub(crate) const ANIMATION_RULE: &[Definition<AnimationRule>] = &[
    cards::InfusionFactory!(animation_rule),
    cards::GrössePoltergeist!(animation_rule),
    cards::Enchantress!(animation_rule),
];

pub(crate) const RESURRECTION: &[Definition<Resurrection>] = &[
    cards::RaiseDead!(resurrection),
    cards::Boneyard!(resurrection),
    cards::BoneRabble!(resurrection),
];

pub(crate) const MORTALITY: &[Definition<Mortality>] = &[
    cards::Purgatory!(mortality),
    cards::GildedAegis!(mortality),
    cards::Bladderblimp!(mortality),
    cards::GrimReaper!(mortality),
    cards::LadyIseult!(mortality),
    cards::TheGeistwood!(mortality),
    cards::SeirawanHydra!(mortality),
];

pub(crate) const ATTACK_KILL: &[Definition<AttackKill>] = &[
    cards::Battlemage!(attack_kill),
    cards::ScreamingSkull!(attack_kill),
];

pub(crate) const BURST: &[Definition<Burst>] = &[
    cards::KingKrakalak!(burst),
    cards::Hellstar!(burst),
    cards::Craterize!(burst),
];

pub(crate) const SPECIAL_ACTION: &[Definition<SpecialAction>] = &[
    cards::ArcticFox!(special_action),
    cards::Bearserker!(special_action),
    cards::BodachBogeyman!(special_action),
    cards::BlazeOfGlory!(special_action),
    cards::Duel!(special_action),
    cards::LucidDreamers!(special_action),
    cards::PassPlugSerpent!(special_action),
];

pub(crate) const RANDOM_EVENT: &[Definition<RandomEvent>] = &[
    cards::Pookas!(random_event),
    cards::CourtJester!(random_event),
    cards::LuckyCharm!(random_event),
    cards::SalmonOfKnowledge!(random_event),
    cards::HauntlessHead!(random_event),
    cards::HeadlessHaunt!(random_event),
    cards::RibbleBoggart!(random_event),
    cards::LightningBolt!(random_event),
];

pub(crate) const RELIC_EVENT: &[Definition<RelicEvent>] = &[
    cards::RollingBoulder!(relic_event),
    cards::TheRack!(relic_event),
    cards::DoomsdayDevice!(relic_event),
    cards::Witch!(relic_event),
];

pub(crate) const ENTRY_CHOICE: &[Definition<EntryChoice>] = &[
    cards::SwindlerTroupe!(entry_choice),
    cards::TreetopHideout!(entry_choice),
    cards::HyterSprites!(entry_choice),
    cards::PithImp!(entry_choice),
    cards::CageOfSidrak!(entry_choice),
    cards::StitchedAbomination!(entry_choice),
    cards::SkeletonMage!(entry_choice),
];

pub(crate) const INTERACTION: &[Definition<Interaction>] = &[
    cards::DameBritomart!(interaction),
    cards::TringhConstrictor!(interaction),
    cards::HillockBasilisk!(interaction),
    cards::SkirmishersOfMu!(interaction),
    cards::BlastedOak!(interaction),
    cards::Caelestis!(interaction),
];

pub(crate) const TURN_EVENT: &[Definition<TurnEvent>] = &[
    cards::MagneticMuzzle!(turn_event),
    cards::PurgeJuggernaut!(turn_event),
    cards::SirBedivere!(turn_event),
    cards::RedcapPowries!(turn_event),
];

pub(crate) const CAST_RESPONSE: &[Definition<CastResponse>] = &[
    cards::OrbOfBaalBerith!(cast_response),
    cards::BookOfBlessings!(cast_response),
    cards::SylvanSplendor!(cast_response),
];
