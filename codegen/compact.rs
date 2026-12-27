//! Frozen compatibility projection for the public CardIr table. These rows
//! preserve historical flags and lossy operation summaries. They are never
//! accepted as evidence of a complete execution plan. New effects belong in
//! the typed families, which provide the actual runtime and semantic bindings.
use crate::{
    declarations::Target,
    dsl::book,
    operand::{
        Duration::*,
        GrantedKeyword, Hook,
        Operand::{self, *},
        Recipient::*,
        Subject::ChosenUnit,
    },
};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Timing {
    Cast,
    Genesis,
    Deathrite,
    Start,
    End,
}
use Timing::*;

#[derive(Debug, Clone, Copy, Default)]
pub(crate) enum Legacy {
    #[default]
    None,
    Simple,
    Classified,
    Summary {
        phase: Timing,
        ops: &'static [Operand],
        classified: bool,
        incomplete: bool,
    },
}

impl Legacy {
    pub(crate) fn for_row(row: &crate::dsl::traits::Row) -> Self {
        use crate::dsl::cards::Mode;
        match row.mode {
            Mode::FromText if row.registrations.iter().any(|t| t.name != "printing") => Self::Classified,
            Mode::Vanilla | Mode::FromText | Mode::Keywords => Self::None,
            Mode::Body | Mode::Intrinsic | Mode::Shared(_) => Self::Classified,
        }
    }

    pub(crate) fn classified(self) -> bool {
        matches!(
            self,
            Self::Classified
                | Self::Summary {
                    classified: true,
                    ..
                }
        )
    }

    pub(crate) fn hook(self, phase: Timing) -> Option<Hook> {
        match self {
            Self::Summary {
                phase: t,
                ops,
                incomplete,
                ..
            } if t == phase => Some(Hook {
                incomplete,
                ..Hook::fixed(ops)
            }),
            _ => None,
        }
    }
}

// Historical imports have no typed declaration. Keep the old script keys
// confined to the compatibility projection.
pub(crate) fn imported_tier2(script: &serde_json::Value) -> bool {
    !script.is_null()
        && [
            "conts",
            "abilities",
            "onUnitEntersSquare",
            "onSpellCast",
            "costModifier",
            "damageModifier",
            "damagePreventer",
            "grantsPower",
            "grantsKeywords",
            "onWouldDie",
        ]
        .iter()
        .any(|&key| crate::catalog::set(&script[key]))
}

pub(crate) fn records() -> HashMap<&'static str, Legacy> {
    let mut out = HashMap::new();
    for (names, record) in [
        (EMPTY, Legacy::None),
        (SIMPLE, Legacy::Simple),
        (CLASSIFIED, Legacy::Classified),
    ] {
        for &name in names {
            assert!(
                out.insert(name, record).is_none(),
                "duplicate CardIr override for {name}"
            );
        }
    }
    for (incomplete, entries) in [(true, SUMMARIES), (false, NATIVE_OPERANDS)] {
        for &(name, phase, ops) in entries {
            assert!(!ops.is_empty());
            // A summary can be superseded by a more specific runtime hook.
            // Its original classification must survive even when the hook is absent.
            let classified = match out.remove(name) {
                Some(Legacy::Classified) => true,
                None => false,
                _ => panic!("conflicting CardIr summary for {name}"),
            };
            out.insert(
                name,
                Legacy::Summary {
                    phase,
                    ops,
                    classified,
                    incomplete,
                },
            );
        }
    }
    out
}

// These rules had no public record despite a native implementation.
const EMPTY: &[&str] = &[
    book::KorCrematory::NAME,
    book::KytheraMechanism::NAME,
    book::Lance::NAME,
    book::LuckyCharm::NAME,
    book::RiverOfFlame::NAME,
    book::Rubble::NAME,
    book::TheBaseOfBabel::NAME,
    book::WormelowTump::NAME,
];

// These records predate tier classification or were registered without a tier flag.
const SIMPLE: &[&str] = &[
    book::AMidsummerNightsDream::NAME,
    book::AYetiSoShy::NAME,
    book::Abundance::NAME,
    book::AcidRain::NAME,
    book::Aethermoeba::NAME,
    book::AlabasterBox::NAME,
    book::AlbespinePikemen::NAME,
    book::AllTerrainVestments::NAME,
    book::AltarOfMalachai::NAME,
    book::AmethystCore::NAME,
    book::AmuletOfNiniane::NAME,
    book::AngelsEgg::NAME,
    book::AquamarineCore::NAME,
    book::ArcLightning::NAME,
    book::ArcadeOfBones::NAME,
    book::AstralAlcazar::NAME,
    book::Avalanche::NAME,
    book::Avalon::NAME,
    book::AvengingAngel::NAME,
    book::AzuridgeCaravan::NAME,
    book::Bailey::NAME,
    book::BarrowWight::NAME,
    book::BatteringRam::NAME,
    book::BeastOfBurden::NAME,
    book::Bedrock::NAME,
    book::Begone::NAME,
    book::BlackKnight::NAME,
    book::BlackObelisk::NAME,
    book::BlacksmithFamily::NAME,
    book::BlastedOak::NAME,
    book::BleedingSkull::NAME,
    book::Blightstone::NAME,
    book::BloodRavens::NAME,
    book::BluecapKnockers::NAME,
    book::Blunderbore::NAME,
    book::Boudicca::NAME,
    book::BoulevardOfBones::NAME,
    book::BoundSpirit::NAME,
    book::BowerOfBliss::NAME,
    book::BridgeTroll::NAME,
    book::Brocéliande::NAME,
    book::BureauOfOccultControl::NAME,
    book::Bury::NAME,
    book::CaerleonUponUsk::NAME,
    book::CaptainBaldassare::NAME,
    book::CastleServants::NAME,
    book::CaveIn::NAME,
    book::Chart::NAME,
    book::CityOfGlass::NAME,
    book::CityOfPlenty::NAME,
    book::CityOfSouls::NAME,
    book::CityOfTraitors::NAME,
    book::ColdIronRod::NAME,
    book::CommonCottagers::NAME,
    book::ConsecratedGround::NAME,
    book::Cornerstone::NAME,
    book::Corruptor::NAME,
    book::CorruptorFreak::NAME,
    book::Crawler::NAME,
    book::CrawlingCongregation::NAME,
    book::CrownOfTheVictor::NAME,
    book::Crusade::NAME,
    book::CursedIron::NAME,
    book::CursedLand::NAME,
    book::DalceanPhalanx::NAME,
    book::DaperyllVampire::NAME,
    book::DefilerSpire::NAME,
    book::DesecratedGround::NAME,
    book::DesecratorKite::NAME,
    book::DevilsEgg::NAME,
    book::Disenchant::NAME,
    book::Dispel::NAME,
    book::DivineHealing::NAME,
    book::DomeOfOsiros::NAME,
    book::DoomsdayCult::NAME,
    book::DormantMonstrosity::NAME,
    book::DreadThicket::NAME,
    book::DriftwoodMarrows::NAME,
    book::Drought::NAME,
    book::Drown::NAME,
    book::Drowned::NAME,
    book::Duplicator::NAME,
    book::EastWestDragon::NAME,
    book::Eclipse::NAME,
    book::EdgeOfTheWorld::NAME,
    book::EerieCoral::NAME,
    book::Elementalist::NAME,
    book::EndlessFence::NAME,
    book::Entombed::NAME,
    book::EscyllionCyclops::NAME,
    book::EtherCore::NAME,
    book::EvilPresence::NAME,
    book::Excalibur::NAME,
    book::FailNotBow::NAME,
    book::FailedMutation::NAME,
    book::FalseIdol::NAME,
    book::FelbogFrogMen::NAME,
    book::FieldsOfPhyxis::NAME,
    book::FineCourser::NAME,
    book::Finwife::NAME,
    book::FishermansFamily::NAME,
    book::Flagellant::NAME,
    book::FlamingSword::NAME,
    book::FlatRealmSociety::NAME,
    book::Forsaken::NAME,
    book::FowlBones::NAME,
    book::GardenOfEden::NAME,
    book::GlastonburyTor::NAME,
    book::GnarledLaborers::NAME,
    book::GnarledWendigo::NAME,
    book::GnomeHollows::NAME,
    book::GossamerGhost::NAME,
    book::GrainSparrow::NAME,
    book::GranaryRats::NAME,
    book::GrandmasterWizard::NAME,
    book::GreatOldOne::NAME,
    book::GreatWall::NAME,
    book::GreaterBloodDemon::NAME,
    book::GriefLarvae::NAME,
    book::HaastEagle::NAME,
    book::HandOfGlory::NAME,
    book::HarassingRuffians::NAME,
    book::Haystack::NAME,
    book::HearkeningKraken::NAME,
    book::HeirloomLost::NAME,
    book::Hellmouth::NAME,
    book::Hemogolem::NAME,
    book::HighgateGuide::NAME,
    book::HillockBasilisk::NAME,
    book::HollowOne::NAME,
    book::Homecoming::NAME,
    book::HornOfCaerleon::NAME,
    book::HoundsOfOndaros::NAME,
    book::HuntersLodge::NAME,
    book::HuntingParty::NAME,
    book::Iceberg::NAME,
    book::Immolation::NAME,
    book::ImpenetrableCopse::NAME,
    book::IntrepidHero::NAME,
    book::IronMaiden::NAME,
    book::IronManTalus::NAME,
    book::IronShackles::NAME,
    book::Ironclad::NAME,
    book::Jihad::NAME,
    book::Jormungand::NAME,
    book::JoyousGarde::NAME,
    book::JussiPuffins::NAME,
    book::KeeningBanshee::NAME,
    book::KeyToTheCity::NAME,
    book::KingdomOfAgartha::NAME,
    book::LandDeed::NAME,
    book::LesserBloodDemon::NAME,
    book::LeylineHenge::NAME,
    book::LoneWolf::NAME,
    book::LordOfDestruction::NAME,
    book::LordOfFear::NAME,
    book::LugbogCat::NAME,
    book::LumberingGiant::NAME,
    book::MagellanGlobe::NAME,
    book::Magician::NAME,
    book::ManMadeIceAge::NAME,
    book::MandrakeJars::NAME,
    book::MasterTracker::NAME,
    book::MazeMinotaur::NAME,
    book::Megamoeba::NAME,
    book::MenOfLeng::NAME,
    book::Mirage::NAME,
    book::MonksOfKobalsa::NAME,
    book::MonstrousLion::NAME,
    book::MoonClanWerewolf::NAME,
    book::MordricDruids::NAME,
    book::MortalSoil::NAME,
    book::MountUssarSanctuary::NAME,
    book::MountainGiant::NAME,
    book::MountainPass::NAME,
    book::MuddyPigs::NAME,
    book::MyrrhsTrophyRoom::NAME,
    book::MàzujIfrit::NAME,
    book::NadirSeed::NAME,
    book::Nanurluk::NAME,
    book::NoMansLand::NAME,
    book::NoneSurviveTheSun::NAME,
    book::OldSaltAnchorman::NAME,
    book::OminousOwl::NAME,
    book::OnyxCore::NAME,
    book::OrderOfThePaleWorm::NAME,
    book::OrderOfTheSacredOak::NAME,
    book::OrderOfTheWhiteWing::NAME,
    book::OrmInfestor::NAME,
    book::OutbackStrider::NAME,
    book::PanpipesOfPnom::NAME,
    book::PebbledPaths::NAME,
    book::PendragonBanner::NAME,
    book::PerilousBridge::NAME,
    book::PhantasmalShade::NAME,
    book::PhantomSteed::NAME,
    book::PoisonousDagger::NAME,
    book::PolarBears::NAME,
    book::PolarExplorers::NAME,
    book::PosternGate::NAME,
    book::PrimordialSpring::NAME,
    book::PristineParadise::NAME,
    book::Purgatory::NAME,
    book::PutridPresence::NAME,
    book::RecurringSpecter::NAME,
    book::RedRockOfRavannis::NAME,
    book::RenatusTrueblood::NAME,
    book::Research::NAME,
    book::RhittaGawrOfSnowdonia::NAME,
    book::RiftValley::NAME,
    book::RiverOfBlood::NAME,
    book::RoamingMonster::NAME,
    book::RootSpider::NAME,
    book::RootsOfYggdrasil::NAME,
    book::RowdyBoys::NAME,
    book::RoyalBodyguard::NAME,
    book::RubyCore::NAME,
    book::SaintOfRedemption::NAME,
    book::Saintweald::NAME,
    book::SaracenRaiders::NAME,
    book::SaracenScout::NAME,
    book::Sawbones::NAME,
    book::ScentHounds::NAME,
    book::Scoria::NAME,
    book::ScreamingSkull::NAME,
    book::SeaRaider::NAME,
    book::SecretTunnel::NAME,
    book::SedgeCrabs::NAME,
    book::SeirawanHydra::NAME,
    book::SensuOfTheFang::NAME,
    book::SentinelTrap::NAME,
    book::SevenLeagueBoots::NAME,
    book::SewerRats::NAME,
    book::ShallowGrave::NAME,
    book::Shellycoat::NAME,
    book::ShieldMaidens::NAME,
    book::Silence::NAME,
    book::SirAgravaine::NAME,
    book::SirBalin::NAME,
    book::SirBorsTheYounger::NAME,
    book::SirKay::NAME,
    book::SirLancelot::NAME,
    book::SirPelleas::NAME,
    book::SirPriamus::NAME,
    book::SissiMarksmen::NAME,
    book::SisterStefánia::NAME,
    book::SistersOfSilence::NAME,
    book::Skeleton::NAME,
    book::SkyBaron::NAME,
    book::Smite::NAME,
    book::SmokestacksOfGnaak::NAME,
    book::Spellslinger::NAME,
    book::SphereOfAnimosity::NAME,
    book::SquirmingMass::NAME,
    book::Stagecoach::NAME,
    book::StandingStones::NAME,
    book::Stargazer::NAME,
    book::StompingMammoth::NAME,
    book::StoneGazeGorgons::NAME,
    book::StormySeas::NAME,
    book::StygianArchers::NAME,
    book::SulfurVents::NAME,
    book::SummoningSphere::NAME,
    book::Supervolcano::NAME,
    book::SwordAndShield::NAME,
    book::SylvanSplendor::NAME,
    book::TabulaRasa::NAME,
    book::Tawny::NAME,
    book::TempleOfMoloch::NAME,
    book::TheColourOutOfSpace::NAME,
    book::TheEmpyrean::NAME,
    book::TheGeistwood::NAME,
    book::TheHexhamHaunts::NAME,
    book::TheRoundTable::NAME,
    book::TheVoid::NAME,
    book::TheWhiteDeath::NAME,
    book::ThievingMagpie::NAME,
    book::Tintagel::NAME,
    book::Tithe::NAME,
    book::TombstoneWardens::NAME,
    book::TorchAndPitchfork::NAME,
    book::TorshammarTrinket::NAME,
    book::TournamentGrounds::NAME,
    book::TrialByFire::NAME,
    book::TruesightCrossbow::NAME,
    book::Tundra::NAME,
    book::TvinnaxBerserker::NAME,
    book::Undesirables::NAME,
    book::UpdraftRidge::NAME,
    book::VampireBats::NAME,
    book::Vanishment::NAME,
    book::VantageHills::NAME,
    book::VarmintWarrens::NAME,
    book::VindictiveNation::NAME,
    book::WarHorse::NAME,
    book::Watchtower::NAME,
    book::WateryGrave::NAME,
    book::WeatheredTrunks::NAME,
    book::WhiteHart::NAME,
    book::WhiteKnight::NAME,
    book::WickerManikin::NAME,
    book::WingsOfInvention::NAME,
    book::WinterNymph::NAME,
    book::WizardsDen::NAME,
    book::WrathOfTheSea::NAME,
    book::Zap::NAME,
    book::ZephyranneAirship::NAME,
    book::ZeppelinOfZealots::NAME,
    book::ZombieBruiser::NAME,
    book::ZombieHorde::NAME,
    book::ÄlvalinneDryads::NAME,
];

// These printings retain the tier flag independently of their emitted hooks.
const CLASSIFIED: &[&str] = &[
    book::ArmyOfTheDead::NAME,
    book::Blasphemy::NAME,
    book::FourWatersOfParadise::NAME,
    book::Ghoul::NAME,
    book::Harbinger::NAME,
    book::HornsOfBehemoth::NAME,
    book::IslandLeviathan::NAME,
    book::KissersOfWounds::NAME,
    book::LightningBolt::NAME,
    book::Lilith::NAME,
    book::MaidenMotherCrone::NAME,
    book::MixAer::NAME,
    book::MixAqua::NAME,
    book::MixIgnis::NAME,
    book::MixTerra::NAME,
    book::MotherNature::NAME,
    book::PanoramaManticore::NAME,
    book::PigsOfTheSounder::NAME,
    book::PolarShift::NAME,
    book::RulerOfThul::NAME,
    book::Slide::NAME,
    book::Squeakers::NAME,
    book::TheApexOfBabel::NAME,
];

// These native rules also populated the public CardIr operand columns.
// The historic completeness bit controls is_tier2, independently of routing.
const NATIVE_OPERANDS: &[(&str, Timing, &[Operand])] = &[
    (book::AngryMob::NAME, Genesis, &[KillUnit]),
    (book::BaneWidow::NAME, Genesis, &[KillUnit]),
    (book::BladeOfThorns::NAME, End, &[LoseLife(2, Controller)]),
    (
        book::Charge::NAME,
        Cast,
        &[GrantKeyword(GrantedKeyword::Charge, EndOfTurn, ChosenUnit)],
    ),
    (book::Craterize::NAME, Cast, &[DestroySite]),
    (book::CrownPrince::NAME, Deathrite, &[BounceUnit]),
    (book::DemonHunter::NAME, Genesis, &[KillUnit]),
    (book::Fatality::NAME, Cast, &[KillUnit]),
    (book::FeyChangeling::NAME, Genesis, &[BounceUnit]),
    (book::FireHarpoons::NAME, Cast, &[Damage(1)]),
    (book::GiantKiller::NAME, Genesis, &[KillUnit]),
    (
        book::GiftOfTheSerpent::NAME,
        Cast,
        &[GrantKeyword(GrantedKeyword::Lethal, EndOfTurn, ChosenUnit)],
    ),
    (
        book::GiftOfTheWolf::NAME,
        Cast,
        &[ModifyPower(2, EndOfTurn)],
    ),
    (book::Gigantism::NAME, Cast, &[ModifyPower(6, EndOfTurn)]),
    (book::HelpfulHob::NAME, Genesis, &[UntapUnit(ChosenUnit)]),
    (
        book::Invigorate::NAME,
        Cast,
        &[GainLife(3, Controller), ModifyPower(3, EndOfTurn)],
    ),
    (book::KingKrakalak::NAME, Genesis, &[DestroySite]),
    (book::KissOfDeath::NAME, Cast, &[KillUnit]),
    (book::Lash::NAME, Cast, &[Damage(1)]),
    (book::LavaElemental::NAME, Genesis, &[Damage(2)]),
    (book::MageSlayer::NAME, Genesis, &[KillUnit]),
    (book::MonsterHunter::NAME, Genesis, &[KillUnit]),
    (book::Necropotence::NAME, Cast, &[ModifyPower(3, EndOfTurn)]),
    (book::Nosferatu::NAME, Deathrite, &[BanishUnit]),
    (book::Overpower::NAME, Cast, &[ModifyPower(2, EndOfTurn)]),
    (book::PanoramaManticore::NAME, End, &[UntapUnit(ChosenUnit)]),
    (
        book::PowerOfFlight::NAME,
        Cast,
        &[GrantKeyword(
            GrantedKeyword::Airborne,
            Permanent,
            ChosenUnit,
        )],
    ),
    (book::RedcapPowries::NAME, End, &[KillUnit]),
    (book::RiteOfEruption::NAME, Start, &[DestroySite]),
    (book::SaltTheEarth::NAME, Genesis, &[DestroySite]),
    (book::Shatter::NAME, Cast, &[KillUnit]),
    (book::SirTomThumb::NAME, Deathrite, &[BounceUnit]),
    (book::TheNinthLegion::NAME, Deathrite, &[BounceUnit]),
    (book::TownPriest::NAME, Genesis, &[BounceUnit]),
    (book::VileImp::NAME, Genesis, &[Damage(2)]),
];

// Old CardIr records describe the kind of object used by a spell, even
// for some objects chosen during resolution. Preserve the distinction from
// declared_target (legal casts) and from Selection::Target (Ward). In
// particular the Book reaction still reads this column.
pub(crate) fn target(
    card: &crate::Card,
    slots: &crate::catalog::Slots,
    declared: Option<Target>,
) -> Option<Target> {
    use crate::catalog::{core_plans, payments, targeted::ops::Rule};
    use crate::declarations::sequences::{Action, ops::{Actor, Actors}};
    use Target as T;
    if card.kind != "Magic" || !card.script.is_null() || matches!(card.compact, Legacy::None) {
        return None;
    }
    if let Some(action) = slots.sequence_start() {
        return match action {
            Action::Ally(Actor::AnyAlly) | Action::AllyWithTarget(..)
            | Action::Walk(Actors::One, ..) => Some(T::Unit),
            Action::PushEach(_) | Action::ChooseAtTarget(_) | Action::TeleportAllies(_) => Some(T::Square),
            _ => None,
        };
    }
    Some(match declared? {
        T::Telekinesis => T::Artifact,
        T::Incinerate | T::LocationWithinTwoSteps => T::Square,
        T::AlliedSite if matches!(slots.targeted(), Some((_, _, Rule::SacrificeSite { .. }))) => return None,
        T::AlliedSite | T::AnySite | T::Boil | T::Extinguish | T::LandSite
        | T::NearbySite | T::Site | T::SiteWithinTwoSteps | T::WaterSite => T::Site,
        T::AllyUnit | T::Duel | T::EnemyUnit | T::EvilAllyUnit | T::NearbyUnit
        | T::Teleport | T::TrialByWater => T::Unit,
        T::None if payments::target(card) == Some(T::None) => T::Site,
        T::None if slots.chooses_on_resolution()
            || core_plans::relocation_target(card, true) == Some(T::None)
            || core_plans::fight_target(card) == Some(T::None) => T::Unit,
        _ => return None,
    })
}

const SUMMARIES: &[(&str, Timing, &[Operand])] = &[
    (book::AllMortalsGone::NAME, Cast, &[KillUnit]),
    (book::Armageddon::NAME, Cast, &[KillUnit, DestroySite]),
    (
        book::AttackByNight::NAME,
        Cast,
        &[GrantKeyword(
            GrantedKeyword::StrikeFirst,
            EndOfTurn,
            ChosenUnit,
        )],
    ),
    (book::Blasphemy::NAME, Cast, &[Damage(1)]),
    (book::CastlesAblaze::NAME, Start, &[DestroySite]),
    (book::Crucifix::NAME, Genesis, &[BounceUnit]),
    (book::DeathDealer::NAME, Genesis, &[KillUnit]),
    (book::Deliverance::NAME, Cast, &[BanishUnit]),
    (book::Disintegrate::NAME, Cast, &[BanishUnit]),
    (book::Extinguish::NAME, Cast, &[BanishUnit]),
    (book::Flayer::NAME, Genesis, &[Damage(1)]),
    (
        book::Geyser::NAME,
        Cast,
        &[
            FloodSite,
            GrantKeyword(GrantedKeyword::Airborne, EndOfTurn, ChosenUnit),
        ],
    ),
    (
        book::GoldenDawn::NAME,
        Cast,
        &[GrantKeyword(GrantedKeyword::Charge, Permanent, ChosenUnit)],
    ),
    (book::Hailstriker::NAME, Genesis, &[Damage(1)]),
    (book::HamletsAblaze::NAME, Start, &[DestroySite]),
    (book::Hellfire::NAME, Cast, &[Damage(2)]),
    (book::HolyGround::NAME, Genesis, &[GainLife(3, Dynamic)]),
    (book::Incinerate::NAME, Cast, &[Damage(4)]),
    (book::InfernalLegion::NAME, End, &[Damage(3)]),
    (
        book::KissersOfWounds::NAME,
        Genesis,
        &[GainLife(2, Controller)],
    ),
    (book::MurderOfCrows::NAME, Cast, &[Damage(1)]),
    (
        book::Onslaught::NAME,
        Cast,
        &[
            ModifyPower(1, EndOfTurn),
            GrantKeyword(GrantedKeyword::Charge, EndOfTurn, ChosenUnit),
        ],
    ),
    (book::PeasantRevolt::NAME, Cast, &[DestroySite]),
    (book::PolarShift::NAME, Cast, &[DrawSpellbook(1)]),
    (book::PsionicBlast::NAME, Cast, &[Damage(1)]),
    (book::RainOfArrows::NAME, Cast, &[Damage(1)]),
    (book::Raze::NAME, Cast, &[KillUnit, DestroySite]),
    (book::RedbreastRobin::NAME, End, &[Damage(1)]),
    (
        book::ReleaseTheHounds::NAME,
        Cast,
        &[GrantKeyword(GrantedKeyword::Charge, EndOfTurn, ChosenUnit)],
    ),
    (book::SacredScarabs::NAME, Deathrite, &[Damage(3)]),
    (book::Scarecrow::NAME, Genesis, &[BounceUnit]),
    (book::Sjaelström::NAME, Cast, &[BanishUnit]),
    (book::Slide::NAME, Cast, &[DrawSpellbook(1)]),
    (book::StaticServant::NAME, Genesis, &[Damage(1)]),
    (book::StoneRain::NAME, Cast, &[Damage(1)]),
    (book::TheApexOfBabel::NAME, Genesis, &[DrawSpellbook(1)]),
    (book::TheGreatDrowningOfMen::NAME, Start, &[DestroySite]),
    (book::Upwelling::NAME, Cast, &[BounceUnit]),
    (
        book::WitchingHour::NAME,
        Cast,
        &[
            ModifyPower(1, EndOfTurn),
            GrantKeyword(GrantedKeyword::Airborne, EndOfTurn, ChosenUnit),
        ],
    ),
    (book::WreathedInRighteousness::NAME, Cast, &[Damage(2)]),
    (book::YearOfTheBlaze::NAME, Start, &[DestroySite]),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clearing_all_compatibility_columns_preserves_semantic_analysis() {
        let mut cards = crate::catalogue();
        crate::declarations::apply_printing_corrections(&mut cards);
        let compile = |cards: &[crate::Card]| {
            let ids = cards
                .iter()
                .enumerate()
                .map(|(i, c)| (c.name.as_str(), i))
                .collect();
            let slots = crate::catalog::bind_cards(cards);
            let (_, _, evidence) = crate::effects::emit_with_evidence(cards, &ids, &slots);
            let report = crate::analysis::compile(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
                cards,
                &slots,
                &evidence,
                None,
            );
            serde_json::to_vec(&report).unwrap()
        };
        let baseline = compile(&cards);
        for card in &mut cards {
            card.compact = Legacy::None;
        }
        assert!(
            compile(&cards) == baseline,
            "CardIr compatibility changed semantic analysis"
        );
    }

    #[test]
    fn every_native_operand_has_an_independent_handler_at_the_same_phase() {
        let clauses = include_str!("../spec/clauses.tsv");
        for &(name, phase, _) in NATIVE_OPERANDS {
            let hook = match phase {
                Cast => "Cast",
                Genesis => "Genesis",
                Deathrite => "Deathrite",
                Start => "StartOfTurn",
                End => "EndOfTurn",
            };
            assert!(
                clauses.lines().any(|line| {
                    let mut row = line.split('\t');
                    row.next() == Some(name)
                        && row.next() == Some(hook)
                        && row.nth(1) == Some("Native")
                }),
                "{name} needs a native {hook} handler"
            );
        }
    }

    #[test]
    fn imported_flags_keep_the_historical_tier() {
        for key in [
            "conts",
            "abilities",
            "onUnitEntersSquare",
            "onSpellCast",
            "costModifier",
            "damageModifier",
            "damagePreventer",
            "grantsPower",
            "grantsKeywords",
            "onWouldDie",
        ] {
            assert!(imported_tier2(&serde_json::json!({ (key): true })), "{key}");
            assert!(!imported_tier2(&serde_json::json!({ (key): 0 })), "{key}");
        }
        assert!(!imported_tier2(&serde_json::json!({ "registered": true })));
    }

    #[test]
    fn apex_stays_classified_when_its_genesis_summary_is_superseded() {
        let record = records()[book::TheApexOfBabel::NAME];
        assert!(record.hook(Genesis).is_some());
        assert!(record.classified());
        assert!(!records()[book::RainOfArrows::NAME].classified());
    }

    #[test]
    fn frozen_records_keep_presence_separate_from_tier() {
        let cards = crate::catalogue();
        let record = |name| cards.iter().find(|c| c.name == name).unwrap().compact;
        assert!(matches!(record(book::AmazonWarriors::NAME), Legacy::None));
        assert!(matches!(record(book::Lance::NAME), Legacy::None));
        assert!(matches!(record(book::Ghoul::NAME), Legacy::Classified));
        assert!(matches!(record(book::Cherubim::NAME), Legacy::Classified));
        assert!(matches!(record(book::AlabasterBox::NAME), Legacy::Simple));
        assert!(matches!(record(book::GrainSparrow::NAME), Legacy::Simple));
        assert!(matches!(record(book::Slide::NAME), Legacy::Summary { .. }));
    }
}
