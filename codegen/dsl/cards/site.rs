use super::*;

printings! { Site;
    AccursedDesert [] {
        genesis => ("BreakWards", book::AccursedDesert::TEXT);
    },
    AccursedTower [],
    ActiveVolcano [],
    AlgaeBloom [] {
        temporary_affinity: instruction(TEXT) => [1, 1, 1, 0];
    },
    AltarOfMalachai [Registered] {
        permanent_rule: site(TEXT) => SacrificeAtSiteInsteadOfDeathOnce;
    },
    AnnualFair [Continuous, Ability] {
        site_activation: site(TEXT) => SiteActivationSpec { requires_control: true, once_per_turn: false, mana_cost: 1, fire_threshold: 0, air_threshold: 0, effect: SiteActivationEffectSpec::AddTemporaryAffinity };
    },
    Aqueduct [],
    AridDesert [Continuous] {
        genesis => ("Scorch", book::AridDesert::TEXT);
    },
    AstralAlcazar [Registered] {
        site_trigger: site(TEXT) => SiteTriggerSpec::ConnectVoidAdjacency;
    },
    AutumnBloom [] {
        temporary_affinity: instruction(TEXT) => [1, 0, 1, 1];
    },
    AutumnRiver [Continuous] {
        seasonal_river_clause => book::AutumnRiver::TEXT;
    },
    Avalon [Registered] {
        income => (SiteIncome::Shared, book::Avalon::TEXT);
    },
    BabaYagasHut [Continuous, Ability] {
        site_activation: site(TEXT) => SiteActivationSpec { requires_control: true, once_per_turn: true, mana_cost: 0, fire_threshold: 0, air_threshold: 0, effect: SiteActivationEffectSpec::SwapWithUnoccupiedBackRowSite };
    },
    BabblingBrook [] {
        site_modifier_genesis: site(TEXT) => SiteModifierGenesisSpec::MarkNearbyUntilNextTurn {
            effect: NearbySiteEffectSpec::DisableMinionsAtop,
        };
    },
    Battlefield [Continuous] {
        permanent_rule: site(TEXT) => ConjureBrokenArms;
    },
    Beacon [] {
        site_modifier_genesis: site(TEXT) => SiteModifierGenesisSpec::GainManaPerNearbyEnemySite { amount: 1 };
    },
    Bedrock [Registered] {
        rule_permissions => named(book::Bedrock::NAME)
        .when(book::Bedrock::TEXT)
        .permission("immutable_site");
    },
    BlessedVillage [],
    BlessedWell [],
    Bog [Continuous] {
        site_modifier_genesis: site(TEXT) => SiteModifierGenesisSpec::GrantAtopNearbyTargetUntilNextTurn {
            keyword: Keyword::Immobile,
        };
    },
    Boneyard [Continuous] {
        resurrection: site(TEXT).clauses(&[("Genesis/0", book::Boneyard::TEXT)]) => Resurrection::EachMaySummonHere {
            nonactive_first: true,
        };
    },
    Bonfire [Continuous] {
        site_trigger_genesis: site(TEXT) => SiteTriggerGenesisSpec::MayDestroyNearbyEquipment;
    },
    BottomlessPit [OnEntry] {
        site_contact: site(TEXT).clauses(&[("Trigger/0", book::BottomlessPit::TEXT)]) => SiteContact::KillEnteringSurfaceMinion {
            spare_airborne: true,
        };
    },
    BoulevardOfBones [Registered] {
        site_board: site(TEXT) => "SummonOnAdjacentSitePlayed(named::Skeleton)";
    },
    BowerOfBliss [Registered] {
        terrain_rule: site(TEXT) => SilenceMortalsAsBeasts;
    },
    BriarPatch [OnEntry] {
        site_contact: site(TEXT).clauses(&[("SiteMovement/0", book::BriarPatch::TEXT)]) => SiteContact::CrossingDamage {
            enemies_only: true,
            amount: 1,
        };
    },
    Brocéliande [] {
        genesis => site(book::Brocéliande::TEXT)
        .at(Genesis)
        .perform(&[
            UntapUnit(Faeries),
            TapUnit(Mortals),
            GrantKeyword(Cow::Borrowed("STEALTH"), Permanent, Beasts),
        ]);
    },
    BureauOfOccultControl [Registered] {
        collection_access: site(TEXT).clauses(&[("Static/0", book::BureauOfOccultControl::TEXT)]) => CollectionAccessRule::Tax { mana: 2 };
    },
    CaerleonUponUsk [Registered] {
        income => (SiteIncome::BackRow, book::CaerleonUponUsk::TEXT);
    },
    Camelot [CostModifier] {
        destination_price: site(TEXT).clauses(&[("Static/0", book::Camelot::TEXT)]) => DestinationPrice::Rarity {
            target: PriceRarity::Unique,
            nearby: true,
            less: 1,
        };
    },
    CityOfGlass [Registered] {
        site_modifier: site(TEXT) => SiteModifierSpec::ThresholdBonusMana { element: SiteElem::Air, bonus: 1, drawback: SiteDrawbackSpec::DestroyWhenDamaged };
    },
    CityOfPlenty [Registered] {
        income => (SiteIncome::SharedWithWater, book::CityOfPlenty::TEXT);
    },
    CityOfSouls [Registered] {
        site_modifier: site(TEXT) => SiteModifierSpec::ThresholdBonusMana { element: SiteElem::Earth, bonus: 1, drawback: SiteDrawbackSpec::RedirectDamageToUnit };
    },
    CityOfTraitors [Registered] {
        site_modifier: site(TEXT) => SiteModifierSpec::ThresholdBonusMana { element: SiteElem::Fire, bonus: 1, drawback: SiteDrawbackSpec::OpponentMayCastStealthedHere };
    },
    CloudCity [Continuous, Ability] {
        site_flight: site(TEXT).clauses(&[("Activation/0", book::CloudCity::TEXT)]) => SiteFlight::ToVacancy {
            air: 3,
            diagonal: true,
            once_per_turn: true,
        };
    },
    CommonVillage [Continuous] {
        paid_token: instruction(TEXT) => "FootSoldier";
    },
    ConsecratedGround [Registered] {
        site_static: site(TEXT) => "EvilNoPowerHere";
    },
    Cornerstone [Registered] {
        site_placements: site(TEXT) => SitePlacementSpec::Corner;
    },
    CroakingSwamp [Continuous] {
        paid_token: instruction(TEXT) => "Frog";
    },
    Crossroads [Continuous] {
        deck_look: site(TEXT) => DeckLookSpec::KeepTopSite;
    },
    CursedLand [Registered] {
        site_board: site(TEXT) => "DamageOnNearbySitePlayed";
    },
    DarkAlley [OnEntry] {
        site_modifier: site(TEXT) => SiteModifierSpec::FirstEntryStealth;
    },
    DarkTower [] {
        site_modifier_genesis: site(TEXT) => SiteModifierGenesisSpec::GainManaIfUniqueControlled { amount: 1 };
    },
    DarkestDungeon [] {
        change_control: site(TEXT).clauses(&[("Genesis/0", book::DarkestDungeon::TEXT)]) => ChangeControl::NextAvatarStrikePullBothHere { allied_only: true };
    },
    DeepSea [],
    DefilerSpire [Registered] {
        printed => site(book::DefilerSpire::TEXT)
        .permission("grants_evil_occupancy_life_loss");
    },
    DenOfEvil [] {
        next_cast: instruction(TEXT) => SiteFilter::Evil;
    },
    DesecratedGround [Registered] {
        layers: site(TEXT) => Static(EvilHere);
    },
    DesertBloom [] {
        temporary_affinity: instruction(TEXT) => [1, 1, 0, 1];
    },
    DomeOfOsiros [Registered] {
        site_aura_static: site(TEXT) => SiteAuraStaticRuleSpec::PreventSiteAndMinionAttacks;
    },
    DonnybrookInn [CostModifier] {
        site_static: site(TEXT) => "CastMinionDiscountOne";
    },
    DozmaryPool [Continuous] {
        sequence => genesis! { DozmaryPool {
            let relic = may_choose_from_hand(SubmersibleArtifact(3));
            relic.submerge_here();
        }};
    },
    DragonlordsLair [CostModifier] {
        destination_price: site(TEXT).clauses(&[("Static/0", book::DragonlordsLair::TEXT)]) => DestinationPrice::Dragon {
            less: 1,
            waive_threshold: true,
        };
    },
    DreadThicket [Registered] {
        site_trigger: site(TEXT) => SiteTriggerSpec::FirstAttackUndefendable;
    },
    DwarvenForge [CostModifier] {
        permanent_rule: site(TEXT) => OpenArmsMarket { discount: 1 };
    },
    EdgeOfTheWorld [Registered] {
        site_placements: site(TEXT) => SitePlacementSpec::VoidAdjacent;
    },
    ElderRuins [Continuous, Ability] {
        collection_access: site(TEXT).clauses(&[("Activated/0", book::ElderRuins::TEXT)]) => CollectionAccessRule::SacrificeHereCast { minion: crate::catalog::OutputCard::Shoggoth, submerged: true };
    },
    EndlessFence [Registered] {
        site_trigger: site(TEXT) => SiteTriggerSpec::BlockVoidEntryOnLandSpan;
    },
    ErsatzPlatz [Continuous, Ability] {
        site_stack: site(TEXT).clauses(&[("Static/0", book::ErsatzPlatz::TEXT)]) => SiteStack::BanishForCollectionSite {
            rarity: PriceRarity::Exceptional,
        };
    },
    FaeCity [Continuous, Ability] {
        site_trigger: site(TEXT) => SiteTriggerSpec::ActivateTapFaerieShoot { damage: 1 };
    },
    FertileEarth [],
    FieldsOfCamlann [Continuous] {
        site_trigger_genesis: site(TEXT) => SiteTriggerGenesisSpec::KeepOneMinionEach { fire_threshold: 3 };
    },
    FieldsOfPhyxis [Registered] {
        site_board: site(TEXT) => "SilenceFrontSite";
    },
    Floodplain [Ability] {
        site_board: site(TEXT) => "FloodAdjacentOncePerTurn";
    },
    Forge [Continuous] {
        paid_token: instruction(TEXT) => "Lance";
    },
    ForgottenTomb [Continuous] {
        site_trigger_genesis: site(TEXT) => SiteTriggerGenesisSpec::SearchTopDiscardMinion { look_count: 5 };
    },
    ForlornKeep [Continuous] {
        collection_genesis => (
            book::ForlornKeep::TEXT,
            &["Penitent Knight"],
        );
    },
    ForsakenCrypt [Continuous] {
        collection_genesis => (
            book::ForsakenCrypt::TEXT,
            &["Ghoul"],
        );
    },
    FreeCity [Continuous, Ability, OnWouldDie] {
        site_engagement: site(TEXT).clauses(&[("Attack/0", book::FreeCity::TEXT)]) => SiteEngagement::FightHere {
            attack: true,
            defend: true,
            once: true,
        };
    },
    FuneralPyre [Continuous] {
        site_trigger_genesis: site(TEXT) => SiteTriggerGenesisSpec::BanishFromOneCemetery { max_count: 3 };
    },
    GardenOfEden [Registered] {
        terrain_rule: site(TEXT) => SpellDrawLimit(1);
    },
    GhostTown [] {
        site_modifier_genesis: site(TEXT) => SiteModifierGenesisSpec::GainMana { amount: 1 };
    },
    GilmanHouse [Continuous, Ability] {
        zone_plan: site(TEXT) => CollectionForm { form: crate::catalog::OutputCard::HorribleHybrids, water: 4 };
    },
    GlastonburyTor [Registered],
    GnomeHollows [Registered] {
        terrain_policy: site(TEXT).clauses(&[("Static/0", book::GnomeHollows::TEXT)]) => TerrainPolicy::ForbidEntry { min_power: 3 };
    },
    GothicTower [] {
        site_modifier_genesis: site(TEXT) => SiteModifierGenesisSpec::GainManaIfUniqueControlled { amount: 1 };
    },
    GreatWall [Registered] {
        site_trigger: site(TEXT) => SiteTriggerSpec::BlockEnemyTopBorderGround;
    },
    Hamlet [CostModifier] {
        destination_price: site(TEXT).clauses(&[("Static/0", book::Hamlet::TEXT)]) => DestinationPrice::Rarity {
            target: PriceRarity::Ordinary,
            nearby: false,
            less: 1,
        };
    },
    MockCourt [CostModifier] {
        summon_modifier: site(TEXT).clauses(&[("Static/0", book::MockCourt::TEXT)]) => SummonModifier::Surcharge {
            rarity: PriceRarity::Ordinary,
            mana: 1,
        };
    },
    OverflowingCourt [] {
        court_rule: site(TEXT).clauses(&[("Genesis/0", book::OverflowingCourt::TEXT)]) => CourtRule::DisableCourtsUntilNextStart {
            exclude_source: true,
        };
    },
    CourtOfEquity [CostModifier] {
        court_rule: site(TEXT).clauses(&[("Static/0", book::CourtOfEquity::TEXT)]) => CourtRule::SurchargeByRarity {
            elite: 1,
            unique: 2,
        };
    },
    MobbedCourt [OnSpellCast] {
        cast_reaction: site(TEXT).clauses(&[("CastReaction/0", book::MobbedCourt::TEXT)]) => CastReaction::CasterLoses {
            elite: 1,
            unique: 2,
        };
    },
    Haystack [Registered] {
        search: site(TEXT) => SearchRuleSpec::LimitOpponentSearchTop { count: 3 };
    },
    HeirloomLost [Registered] {
        site_placements: site(TEXT) => SitePlacementSpec::ReplaceEliteOrUnique;
    },
    Hellmouth [Registered] {
        site_modifier: site(TEXT) => SiteModifierSpec::NearbyEvilBurrowing;
    },
    HillsideChapel [Continuous] {
        site_trigger_genesis: site(TEXT) => SiteTriggerGenesisSpec::MayPayTapWardNearbyAlly { mana_cost: 1 };
    },
    HolyGround [] {
        site_genesis: site(TEXT) => "HealNearbyAvatars3";
    },
    HornsOfBehemoth [Ability],
    HumbleVillage [Continuous] {
        paid_token: instruction(TEXT) => "FootSoldier";
    },
    HuntersLodge [] {
        genesis => site(book::HuntersLodge::TEXT)
        .at(Genesis)
        .perform(&[RemoveStealth(AllEnemyUnits)]);
    },
    Iceberg [Registered] {
        site_modifier: site(TEXT) => SiteModifierSpec::BlockNearbySubmergeToggle;
    },
    ImpenetrableCopse [Registered] {
        site_trigger: site(TEXT) => SiteTriggerSpec::BlockIncomingProjectiles;
    },
    ImperialRoad [Continuous] {
        sequence => genesis! { ImperialRoad {
            may_play_adjacent([Opponent, Controller]);
        }};
    },
    InfusionFactory [OnEntry] {
        animation_rule: site(TEXT).clauses(&[("Static/0", book::InfusionFactory::TEXT)]) => AnimationRule::AnimateAdjacentArtifacts { power: 2 };
    },
    InnsmouthDock [Ability] {
        site_trigger: site(TEXT) => SiteTriggerSpec::ForceStep(SiteStep::AdjacentToHere);
    },
    IslandLeviathan [Ability],
    JoyousGarde [Registered],
    KelpCavern [Continuous] {
        deck_look: site(TEXT) => DeckLookSpec::RaiseBottomSpell;
    },
    KingdomOfAgartha [Registered] {
        digging_grant: site(TEXT).clauses(&[("Static/0", book::KingdomOfAgartha::TEXT)]) => DiggingGrant::AllMinions { earth: 3 };
    },
    KorCrematory [] {
        site_trigger: site(TEXT) => SiteTriggerSpec::BanishCemeteryReplacement { fire_threshold: 4 };
    },
    Leadworks [] {
        site_modifier_genesis: site(TEXT) => SiteModifierGenesisSpec::MarkNearbyUntilNextTurn {
            effect: NearbySiteEffectSpec::SilenceSites,
        };
    },
    LeylineHenge [] {
        genesis_counted_draw => GenesisCountedDraw {
            kind: "Site",
            instruction: book::LeylineHenge::TEXT,
            rule: crate::operand::Draw::SpellPerAdjacentSiteCopy,
        };
    },
    Lighthouse [],
    LoneTower [] {
        site_modifier_genesis: site(TEXT) => SiteModifierGenesisSpec::GainManaIfUniqueControlled { amount: 1 };
    },
    Lookout [] {
        site_trigger_genesis: site(TEXT) => SiteTriggerGenesisSpec::RevealOpponentsHand;
    },
    Maelström [Continuous] {
        site_event: site(TEXT).clauses(&[("Trigger/0", book::Maelström::TEXT)]) => SiteEvent::PullWaterBodyOneStep { minions_only: true };
    },
    MajorCity [CostModifier] {
        destination_price: site(TEXT).clauses(&[("Static/0", book::MajorCity::TEXT)]) => DestinationPrice::Rarity {
            target: PriceRarity::Elite,
            nearby: false,
            less: 1,
        };
    },
    MerlinsTower [] {
        site_caster_grant: site(TEXT).clauses(&[("Genesis/0", book::MerlinsTower::TEXT)]) => SiteCasterGrant::ThisTurn {
            air: 3,
            next_magic_discount: 3,
        };
    },
    Mirage [Registered] {
        site_placements: site(TEXT) => SitePlacementSpec::ReturnOwned;
    },
    MirrorRealm [Continuous] {
        site_placements: site(TEXT) => SitePlacementSpec::CopyNearby;
    },
    MismanagedMortuary [] {
        site_trigger: site(TEXT) => SiteTriggerSpec::SwapCemeteries;
    },
    MoltenMaar [Continuous] {
        collection_genesis => (
            book::MoltenMaar::TEXT,
            &["Hellhounds"],
        );
    },
    MountUssarSanctuary [Registered] {
        site_trigger: site(TEXT) => SiteTriggerSpec::DeathsDoorFleeHereWithWard { earth_threshold: 4 };
    },
    MountainPass [Registered] {
        site_trigger: site(TEXT) => SiteTriggerSpec::BlockGroundEntryIfOccupied;
    },
    MountainPeaks [],
    Mudflow [Continuous] {
        site_trigger: site(TEXT) => SiteTriggerSpec::StartOfTurnRevealNearbyMinions;
    },
    Mudslide [Continuous] {
        site_trigger_genesis: site(TEXT) => SiteTriggerGenesisSpec::SlideColumnLandUnits;
    },
    MyrrhsTrophyRoom [Registered] {
        income => (SiteIncome::UniqueEnemyDead, book::MyrrhsTrophyRoom::TEXT);
    },
    NoMansLand [Registered] {
        terrain_policy: site(TEXT).clauses(&[("Static/0", book::NoMansLand::TEXT)]) => TerrainPolicy::BlockSummons {
            here: true,
            front: true,
        };
    },
    Oasis [],
    Observatory [] {
        deck_look: site(TEXT) => DeckLookSpec::OrderTopSpells;
    },
    OldMortimersDen [OnEntry] {
        site_modifier: site(TEXT) => SiteModifierSpec::KillEntryAndBounceAsRubble;
    },
    OpenGrave [Continuous] {
        paid_token: instruction(TEXT) => "Skeleton";
    },
    OpenMausoleum [Continuous] {
        paid_token: instruction(TEXT) => "Skeleton";
    },
    OrpheusCrossing [Continuous] {
        site_modifier_genesis: site(TEXT) => SiteModifierGenesisSpec::EnterDeathsDoorAndSummonDead;
    },
    PebbledPaths [Registered] {
        layers: site(TEXT) => Charge(SuppressOnNearbySites);
    },
    PeculiarPort [Continuous] {
        collection_genesis => (
            book::PeculiarPort::TEXT,
            &["Horrible Hybrids"],
        );
    },
    PerilousBridge [Registered] {
        terrain_policy: site(TEXT).clauses(&[("Static/0", book::PerilousBridge::TEXT)]) => TerrainPolicy::BlockGroundBorder { top: true };
    },
    PilgrimsShrine [OnEntry] {
        site_trigger: site(TEXT) => SiteTriggerSpec::Departure(departure::Departure::TransferWard);
    },
    PillarOfZeiros [] {
        site_genesis: site(TEXT) => "BanishDeadMinionsHeal";
    },
    PlaguePits [] {
        site_genesis: site(TEXT) => "BanishCemeteriesIfThreeDeadMinions";
    },
    PlanarGate [OnEntry] {
        terrain_rule: site(TEXT) => GrantVoidTraversal;
    },
    PoisonedWell [] {
        site_arrival: site(TEXT).clauses(&[("Genesis/0", book::PoisonedWell::TEXT)]) => SiteArrival::EnemyLifePerNearbySite { loss: 1 };
    },
    Pond [] {
        next_cast: instruction(TEXT) => SiteFilter::Beast;
    },
    PosternGate [Registered] {
        terrain_policy: site(TEXT).clauses(&[("Static/0", book::PosternGate::TEXT)]) => TerrainPolicy::EnterUnderOpponent;
    },
    PrimordialSpring [Program(Genesis, &[DrawAtlas(3)])] {
        genesis_counted_draw => GenesisCountedDraw {
            kind: "Site",
            instruction: book::PrimordialSpring::TEXT,
            rule: crate::operand::Draw::SitesWhenBehind(3),
        };
    },
    PristineParadise [Registered] {
        site_modifier: site(TEXT) => SiteModifierSpec::ManaOnlyWhenEmpty;
    },
    Purgatory [Registered] {
        mortality: site(TEXT).clauses(&[("Death/0", book::Purgatory::TEXT)]) => Mortality::OnNearbyEvilDeath { life: 1 };
    },
    Quagmire [] {
        site_modifier_genesis: site(TEXT) => SiteModifierGenesisSpec::MarkNearbyUntilNextTurn {
            effect: NearbySiteEffectSpec::ImmobileUnits,
        };
    },
    RedDesert [Continuous],
    RemoteDesert [Continuous],
    RiftValley [Registered] {
        site_placements: site(TEXT) => SitePlacementSpec::OpenRift;
    },
    RiverRapids [Continuous, Ability] {
        site_trigger: site(TEXT) => SiteTriggerSpec::ForceStep(SiteStep::OnConnectedRivers);
    },
    RiverOfBlood [Registered] {
        site_static: site(TEXT) => "HalveHealing";
    },
    RiverOfFlame [] {
        rule_permissions => named(book::RiverOfFlame::NAME)
        .when(book::RiverOfFlame::TEXT)
        .permission("is_fire_spellcaster_site");
    },
    RoadToPerdition [Continuous] {
        site_trigger_genesis: site(TEXT) => SiteTriggerGenesisSpec::ModifyNearbyEvilPowerThisTurn;
    },
    RootsOfYggdrasil [Registered] {
        site_modifier: site(TEXT) => SiteModifierSpec::DestroyAllOnDeath;
    },
    Rubble [] {
        site_modifier: site(TEXT) => SiteModifierSpec::NoPrintedMana;
    },
    Ruins [],
    RusticVillage [Continuous] {
        paid_token: instruction(TEXT) => "FootSoldier";
    },
    Saintweald [Registered] {
        borrowing: site(TEXT) => RepeatDeathrite { surface_only: true };
    },
    SeaOfAsh [OnEntry] {
        site_static: site(TEXT) => "KillBelowNearby";
    },
    SecretTunnel [Registered] {
        site_trigger: site(TEXT) => SiteTriggerSpec::ConnectBurrowedAlliedSites;
    },
    ShallowGrave [] {
        mill => GenesisMill {
            card: book::ShallowGrave::NAME,
            ordinal: 0,
            count: 2,
            scenario: "site_affinity::shallow_grave_transfers_spells_in_top_order_without_a_draw",
        };
    },
    ShiftingSands [] {
        reactivate_desert_genesis_text => book::ShiftingSands::TEXT;
    },
    ShrikeOrchard [Continuous] {
        site_trigger: site(TEXT) => SiteTriggerSpec::OnSummonKillNearbyEnemyBeast { max_power: 2 };
    },
    SilentHills [] {
        site_modifier_genesis: site(TEXT) => SiteModifierGenesisSpec::MarkNearbyUntilNextTurn {
            effect: NearbySiteEffectSpec::SilenceMinionsAtop,
        };
    },
    SimpleVillage [Continuous] {
        paid_token: instruction(TEXT) => "FootSoldier";
    },
    SinisterPond [Continuous] {
        zone_plan: site(TEXT) => MortalToEvilFromHand;
    },
    Sinkhole [Ability] {
        site_sacrifice: site(TEXT).clauses(&[("Activated/0", book::Sinkhole::TEXT)]) => SiteSacrifice::DestroySite { diagonal: true };
    },
    SmokestacksOfGnaak [Registered] {
        site_board: site(TEXT) => "SilenceNearbyOtherSites";
    },
    SoldOutCemetery [Continuous, OnEntry] {
        site_trigger: site(TEXT) => SiteTriggerSpec::OnUndeadEntryPushAnotherOneStep;
    },
    SphinxSarcophagus [Continuous] {
        site_trigger_genesis: site(TEXT) => SiteTriggerGenesisSpec::BanishIdenticalPairToDraw;
    },
    Spire [],
    SporeSpouts [] {
        site_modifier_genesis: site(TEXT) => SiteModifierGenesisSpec::AllowLowPowerCastAnySiteThisTurn { max_power: 2 };
    },
    SpringRiver [Continuous],
    StandingStones [Registered] {
        site_aura_static: site(TEXT) => SiteAuraStaticRuleSpec::GrantSpellcasterHere;
    },
    Steppe [],
    StingingKelp [Continuous] {
        site_trigger_genesis: site(TEXT) => SiteTriggerGenesisSpec::DamageMinionsAtWaterBodySite;
    },
    Stream [],
    SummerRiver [Continuous],
    TadpolePool [] {
        site_modifier_genesis: site(TEXT) => SiteModifierGenesisSpec::SummonFrogsHere {
            count: 3,
            water_threshold: 3,
            submerged: true,
        };
    },
    TempleOfMoloch [Registered] {
        site_activation: site(TEXT) => SiteActivationSpec { requires_control: false, once_per_turn: true, mana_cost: 0, fire_threshold: 0, air_threshold: 0, effect: SiteActivationEffectSpec::SacrificeMinionHereForMana { mana: 2 } };
    },
    TheApexOfBabel [Continuous] {
        site_stack: site(TEXT).clauses(&[("Genesis/0", book::TheApexOfBabel::TEXT)]) => SiteStack::Crown {
            group: 1,
            draw: 1,
            may_cast_free: true,
        };
    },
    TheBaseOfBabel [] {
        site_stack: site(TEXT).clauses(&[("Play/0", book::TheBaseOfBabel::TEXT)]) => SiteStack::Foundation { group: 1 };
    },
    TheColourOutOfSpace [Registered] {
        income => (SiteIncome::AdjacentVoid, book::TheColourOutOfSpace::TEXT);
    },
    TheEmpyrean [Registered] {
        site_event: site(TEXT).clauses(&[("Static/0", book::TheEmpyrean::TEXT)]) => SiteEvent::NearbyAngelOrWardAffinity {
            air: 1,
            earth: 1,
            fire: 1,
            water: 1,
        };
    },
    TheGeistwood [Registered] {
        mortality: site(TEXT).clauses(&[("Static/0", book::TheGeistwood::TEXT)]) => Mortality::GenesisAlsoDeathrite {
            include_depths: true,
        };
    },
    TheManorAtDaperyllHill [Continuous, Ability] {
        site_activation: site(TEXT) => SiteActivationSpec { requires_control: true, once_per_turn: true, mana_cost: 0, fire_threshold: 0, air_threshold: 4, effect: SiteActivationEffectSpec::DamageEnemyHereAndHeal { damage: 3, life: 3 } };
    },
    TheVoid [Registered] {
        site_overlap: site(TEXT).clauses(&[("Static/0", book::TheVoid::TEXT)]) => SiteOverlap::AdditionalVoid;
    },
    ThinIce [] {
        printed => site(book::ThinIce::TEXT)
        .permission("submerges_minions_at_turn_end");
    },
    Tintagel [Registered],
    TournamentGrounds [Registered] {
        site_static: site(TEXT) => "CastKnightNoThreshold";
    },
    Town [CostModifier] {
        destination_price: site(TEXT).clauses(&[("Static/0", book::Town::TEXT)]) => DestinationPrice::Rarity {
            target: PriceRarity::Exceptional,
            nearby: false,
            less: 1,
        };
    },
    TradeEncampment [Continuous] {
        sequence => genesis! { TradeEncampment {
            let artifact = may_choose_from_hand(TradableArtifact);
            artifact.trade_for_equal_rarity();
        }};
    },
    TreetopHideout [Continuous] {
        entry_choice: site(TEXT).clauses(&[("Genesis/0", book::TreetopHideout::TEXT)]) => EntryChoice::StealthNearbyAlly {
            optional: true,
            other_only: false,
        };
    },
    TrollBridge [Continuous, OnEntry] {
        site_trigger: site(TEXT) => SiteTriggerSpec::FirstLoneEnemyDiscardOrStrike { damage: 3 };
    },
    TroubledTown [Continuous] {
        collection_genesis => (
            book::TroubledTown::TEXT,
            &["Eltham Townsfolk", "Serava Townsfolk"],
        );
    },
    TwilightBloom [] {
        temporary_affinity: instruction(TEXT) => [0, 1, 1, 1];
    },
    Undertow [Continuous] {
        site_trigger_genesis: site(TEXT) => SiteTriggerGenesisSpec::MoveUnitInWaterBody;
    },
    UpdraftRidge [Registered] {
        site_trigger: site(TEXT) => SiteTriggerSpec::FreeAirborneDeparture;
    },
    Valley [],
    ValleyOfDelight [Continuous] {
        site_arrival: site(TEXT).clauses(&[("Genesis/0", book::ValleyOfDelight::TEXT)]) => SiteArrival::ChoosePermanentAffinity { elements: 0b1111 };
    },
    VantageHills [Registered] {
        surface_range_sites: site(TEXT) => "true";
    },
    VarmintWarrens [Registered] {
        terrain_rule: site(TEXT) => ShieldBeastsFromEnemyTargets;
    },
    VastDesert [Continuous],
    VaultsOfZul [OnEntry] {
        site_event: site(TEXT).clauses(&[("Trigger/0", book::VaultsOfZul::TEXT)]) => SiteEvent::FirstAvatarStopDrawAndSkip { draw: 3 };
    },
    Vesuvius [Ability] {
        site_activation: site(TEXT) => SiteActivationSpec { requires_control: true, once_per_turn: false, mana_cost: 0, fire_threshold: 3, air_threshold: 0, effect: SiteActivationEffectSpec::DestroyAndDamageNearby { damage: 3 } };
    },
    VindictiveNation [Registered] {
        site_board: site(TEXT) => "PunishNearbyAllyChange";
    },
    Wasteland [],
    Watchtower [Registered] {
        layers: site(TEXT) => Loss(EnemyStealthAtopNearbySites);
    },
    WateryGrave [Registered] {
        site_trigger: site(TEXT) => SiteTriggerSpec::SummonSkeletonOnNearbyEnemyDrown;
    },
    WeddingHall [] {
        start_turn_policy => (
            "Site",
            TurnText {
                line: concat!(
                    "Provides no mana, ",
                    "but if Arthur and Guinevere start your turn here, you win."
                ),
                clause: "but if Arthur and Guinevere start your turn here, you win.",
            },
            StartTurnPolicySpec::WinWithGuests,
        );
        site_modifier: site(TEXT) => SiteModifierSpec::NoPrintedMana;
    },
    Windmill [],
    WinterRiver [Continuous],
    WizardsDen [] {
        site_engagement: site(TEXT).clauses(&[(
            "Trigger/0",
            "Discard a spell when this site is first attacked successfully.",
        )]) => SiteEngagement::DiscardSpellOnSuccess { first_only: true };
    },
    WormelowTump [] {
        site_trigger: site(TEXT) => SiteTriggerSpec::ProtectCemetery { earth_threshold: 3 };
    },
    WutheringHeights [Continuous, Ability] {
        site_trigger: site(TEXT) => SiteTriggerSpec::ActivateFlyMinionNearby;
    },
    SmolderingHollow [] {
        site_modifier_genesis: site(TEXT) => SiteModifierGenesisSpec::MarkNearbyDamageBonusThisTurn { bonus: 1 };
    },
    Scoria [Registered] {
        site_static: site(TEXT) => "EqualizeEarthFire";
    },
    Tundra [Registered] {
        site_static: site(TEXT) => "EqualizeAirWater";
    },
    SpikeTrap [Continuous, Trap] {
        damage_traps: site(TEXT) => DamageTrap {
            mana: 1,
            fire: 0,
            group: HitGroup::UnitHere,
            amount: 3,
        };
    },
    VolcanicEruption [Continuous, Trap] {
        shot_trigger: site(TEXT) => DistinctDirections {
            mana: 2,
            shots: 3,
            damage: 1,
        };
    },
    IcicleDome [Continuous, Trap] {
        trap_rule: site(TEXT).clauses(&[("Trap/0", book::IcicleDome::TEXT)]) => TrapRule::DestroyAdjacentMinion {
            mana: 1,
            disabled: true,
            immobile: true,
        };
    },
    SpringstemMeadow [Continuous, Trap] {
        movement_trap: site(TEXT).clauses(&[("Trap/0", book::SpringstemMeadow::TEXT)]) => MovementTrap::FlingAtopUnit {
            mana: 1,
            diagonal: true,
        };
    },
    DeepSnow [Continuous, Trap] {
        trap_rule: site(TEXT).clauses(&[("Trap/0", book::DeepSnow::TEXT)]) => TrapRule::TapMinionsAtAdjacentSite {
            mana: 1,
            skip_untap: true,
        };
    },
    CombustingBusts [Continuous, Trap] {
        damage_traps: site(TEXT) => DamageTrap {
            mana: 4,
            fire: 0,
            group: HitGroup::OtherAdjacentLocation,
            amount: 3,
        };
    },
    SulfurVents [Trap] {
        damage_traps: site(TEXT) => DamageTrap {
            mana: 1,
            fire: 0,
            group: HitGroup::AdjacentMinions,
            amount: 1,
        };
    },
    Avalanche [Trap] {
        movement_trap: site(TEXT).clauses(&[("Trap/0", book::Avalanche::TEXT)]) => MovementTrap::SweepSurface {
            mana: 2,
            forward: true,
        };
    },
    Supervolcano [Trap] {
        damage_traps: site(TEXT) => DamageTrap {
            mana: 7,
            fire: 3,
            group: HitGroup::SurfaceMinions,
            amount: 20,
        };
    },
    TrappersRest [Continuous] {
        site_event: site(TEXT).clauses(&[("Genesis/0", book::TrappersRest::TEXT)]) => SiteEvent::ReactivateAdjacentTrap { discount: 1 };
    },
    Bouldermaw [Continuous, Trap] {
        trap_rule: site(TEXT).clauses(&[("Trap/0", book::Bouldermaw::TEXT)]) => TrapRule::RollBoulderFromCollection { mana: 6 };
    },
    AncientThaw [Continuous, CostModifier] {
        collection_entry: site(TEXT).clauses(&[("Genesis/0", book::AncientThaw::TEXT)]) => CollectionEntry::CastAlphaBeastHere {
            disable_until_next_start: true,
        };
    },
    HummingHummocks [] {
        genesis => ("ProtectNearby", book::HummingHummocks::TEXT);
    },
    Landslide [Continuous, Trap] {
        movement_trap: site(TEXT).clauses(&[("Trap/0", book::Landslide::TEXT)]) => MovementTrap::ExchangeSites {
            mana: 2,
            diagonal: false,
        };
    },
    Permafrost [OnEntry] {
        site_trigger: site(TEXT) => SiteTriggerSpec::Departure(departure::Departure::ExpireDisables);
    },
}
