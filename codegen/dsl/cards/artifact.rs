use super::*;

printings! { Artifact;
    _13TreasuresOfBritain [Continuous] {
        artifact: artifact(TEXT) => ArtifactAbilitySpec::PickupDrawAndTeleport;
    },
    AlabasterBox [Registered] {
        death_life: artifact(TEXT) => DeathLifeSpec {
            heal_controller: true,
            amount: 1,
        };
    },
    AlgorOmphalos [] {
        omphalos_elements: artifact(TEXT) => OmphalosElements([OmphalosElement::Earth, OmphalosElement::Water]);
    },
    AllTerrainVestments [Registered] {
        layers: artifact(TEXT) => MinionTravel;
    },
    AmethystCore [Provides(&[Air])] {
        mana: artifact(TEXT) => Income::Controller(1);
    },
    AmuletOfNiniane [MagicProtected] {
        layers: artifact(TEXT) => ProtectBearerFromMagic;
    },
    AngelsEgg [Registered] {
        egg: artifact(TEXT) => 1;
    },
    AquamarineCore [Provides(&[Water])] {
        mana: artifact(TEXT) => Income::Controller(1);
    },
    ArcadeOfBones [MagicProtected] {
        permanent_static: artifact(TEXT) => PermanentStaticRuleSpec::UndeadRowPrivileges;
    },
    Bailey [Registered] {
        permanent_static: artifact(TEXT) => PermanentStaticRuleSpec::BlockEnemyGroundMovement;
    },
    BatteringRam [Registered] {
        artifact_activations => named(book::BatteringRam::NAME).when(book::BatteringRam::TEXT)
        .apply(ArtifactActivationSpec::DestroyStructure);
    },
    Belfry [],
    BlackObelisk [Registered] {
        site_upkeep: artifact(TEXT).clauses(&[("StartOfTurn/0", book::BlackObelisk::TEXT)]) => SiteUpkeep::LoseLifeGainMana { loss: 2, mana: 2 };
    },
    BladeOfThorns [CantDrop, Program(End, &[LoseLife(2, Controller)])] {
        layers: artifact(TEXT) => Bearer(Fixed(3));
        artifact_liability: artifact(TEXT).clauses(&[(
            "EndOfTurn/0",
            "and its controller loses 2 life at the end of their turn.",
        )]) => Liability::ControllerLoss { life: 2 };
    },
    BlastedOak [Registered] {
        interaction: artifact(TEXT).clauses(&[("Static/0", book::BlastedOak::TEXT)]) => Interaction::TargetPriority {
            source: 3,
            site: 2,
            occupant: 1,
        };
    },
    BleedingSkull [Registered] {
        death_life: artifact(TEXT) => DeathLifeSpec {
            heal_controller: false,
            amount: 1,
        };
    },
    Blightstone [Registered] {
        court_rule: artifact(TEXT).clauses(&[("Static/0", book::Blightstone::TEXT)]) => CourtRule::DisableHostSite { surface_only: true };
    },
    BookOfBlessings [OnSpellCast] {
        cast_response: artifact(TEXT).clauses(&[("CastReaction/0", book::BookOfBlessings::TEXT)]) => CastResponse::WardSingleChosenAlliedMinion { bearer_only: true };
    },
    BookOfTheDead [Continuous, Ability, OnWouldDie] {
        document_cast: artifact(TEXT).clauses(&[("Cast/0", book::BookOfTheDead::TEXT)]) => DocumentCast::OnceCastDeadAsUndeadBanishOnDeath {
            spellcaster_bearer: true,
        };
    },
    BullWhip [Ability] {
        artifact_activations => named(book::BullWhip::NAME).when(book::BullWhip::TEXT)
        .apply(ArtifactActivationSpec::Weapon(Weapon {
            cost: WeaponCost::OnceOnYourTurn,
            target: WeaponTarget::AdjacentMinion,
            damage: 1,
        }));
    },
    BuriedTreasure [Continuous, OnEntry] {
        permanent_rule: artifact(TEXT) => OpponentBuries {
            water: false,
            draw: 2,
        };
    },
    CageOfSidrak [] {
        entry_choice: artifact(TEXT).clauses(&[("Genesis/0", book::CageOfSidrak::TEXT)]) => EntryChoice::CageMinions { max_power: 2 };
    },
    ChainsOfPrometheus [Continuous] {
        draw_effect: artifact(TEXT).clauses(&[("DrawTrigger/0", book::ChainsOfPrometheus::TEXT)]) => DrawEffect::TapStrongest {
            untapped_only: true,
        };
    },
    CharOmphalos [] {
        omphalos_elements: artifact(TEXT) => OmphalosElements([OmphalosElement::Air, OmphalosElement::Fire]);
    },
    ClayGolem [Continuous] {
        hook_deathrite: artifact(TEXT) => Deathrite(PlayTopSiteToAdjacentVoidOrRubble);
    },
    ColdIronRod [Registered] {
        permanent_static: artifact(TEXT) => PermanentStaticRuleSpec::DisableFaeriesHere;
    },
    CorpseCatapult [Continuous, Ability] {
        artifact_activations => named(book::CorpseCatapult::NAME).when(book::CorpseCatapult::TEXT)
        .apply(ArtifactActivationSpec::LaunchDeadMinion);
    },
    CradleOfEtherrum [Continuous, Ability] {
        cradle_artifacts: artifact(TEXT) => "true";
    },
    CraveGolem [Continuous] {
        start_turn_policy => (
            "Artifact",
            TurnText::line(
                book::CraveGolem::TEXT,
            ),
            StartTurnPolicySpec::AttackOrStepTowardClosestMinion,
        );
    },
    CrownOfTheVictor [Registered] {
        layers: artifact(TEXT) => Bearer(AfterKill(3));
    },
    Crucifix [] {
        permanent_static: artifact(LINE_2) => PermanentStaticRuleSpec::BlockEntry {
            filter: EntryBlockFilterSpec::Evil,
        };
        unit_genesis: artifact(LINE_1) => UnitGenesisSpec::BounceMinionsHere {
            filter: UnitFilterSpec::Evil,
        };
    },
    DankOmphalos [] {
        omphalos_elements: artifact(TEXT) => OmphalosElements([OmphalosElement::Air, OmphalosElement::Water]);
    },
    DeVermisMysteriis [Ability, CostModifier] {
        rule_permissions => named(book::DeVermisMysteriis::NAME)
        .when("ignoring threshold")
        .permission("alternate_minion_cost");
    },
    DevilsEgg [Registered] {
        egg: artifact(TEXT) => -1;
    },
    DoomsdayDevice [] {
        relic_event: artifact(TEXT).clauses(&[
            (
                "EndOfTurn/0",
                "At the end of each player’s turn, remove a counter.",
            ),
            (
                "EndOfTurn/1",
                "When the last is removed, it detonates! Deals damage to each unit at affected locations:",
            ),
            (
                "Enter/0",
                "Doomsday Device enters the realm with 6 counters.",
            ),
        ]) => RelicEvent::EndTurnCountdown {
            counters: 6,
            quadrant: [[20, 8, 4], [8, 4, 2], [4, 2, 0]],
        };
    },
    DriftwoodMarrows [Registered] {
        movement: artifact(TEXT) => MovementRuleSpec::ProtectNearbySubmerge;
    },
    DrumsOfDoom [DamageModifier] {
        prevent: artifact(TEXT) => LethalNearby;
    },
    EerieCoral [Registered] {
        layers: artifact(TEXT) => Caster(Water, 1);
    },
    EriksCuriosa [Continuous, Ability] {
        collection_access: artifact(TEXT).clauses(&[("Activated/0", book::EriksCuriosa::TEXT)]) => CollectionAccessRule::RipToDraw {
            require_control: true,
        };
    },
    EtherCore [Registered] {
        artifact_income: artifact(TEXT).clauses(&[("Static/0", book::EtherCore::TEXT)]) => ArtifactIncome::InVoid { mana: 3 };
    },
    Excalibur [Registered] {
        prevent => ("Artifact", "If they have all four, they are also immune to damage.", BearerAllElements);
        rules => artifact("Bearer has +1 power for each of their elements.")
        .apply(Bearer(ElementCount));
    },
    FailNotBow [Registered] {
        equipment_ranged_range: artifact(TEXT) => 3;
    },
    FalseIdol [Registered] {
        permanent_rule: artifact(TEXT) => OpponentDrawsOnNearbyTap { spells: 1 };
    },
    FerrymansCoin [Continuous, Ability] {
        artifact_activations => named(book::FerrymansCoin::NAME).when(book::FerrymansCoin::TEXT)
        .apply(ArtifactActivationSpec::ManaOrBanish);
    },
    FlameOfTheFirstOnes [OnEntry] {
        collection_access: artifact(TEXT).clauses(&[
            ("Triggered/0", book::FlameOfTheFirstOnes::TEXT),
            ("Triggered/1", book::FlameOfTheFirstOnes::TEXT),
        ]) => CollectionAccessRule::NewSiteDrain { heal: 1, loss: 1 };
    },
    FlamingSword [Registered] {
        artifact: artifact(TEXT) => ArtifactAbilitySpec::SplashPowerWeapon;
        layers: artifact(TEXT) => Bearer(Fixed(1));
    },
    FourWatersOfParadise [Ability],
    FourberieKnot [DamageModifier, DamagePreventer] {
        prevent: artifact(TEXT) => BearerAgainstPower(4);
    },
    GildedAegis [OnWouldDie] {
        mortality: artifact(TEXT).clauses(&[("DeathPrevented/0", book::GildedAegis::TEXT)]) => Mortality::HealBearerAndBanishSelf { minions_only: true };
    },
    GoldenHarp [DamageModifier] {
        equipment_rule: artifact(TEXT) => CapNearbyStrikes { amount: 2 };
    },
    GoswhitHelmet [DamageModifier, DamagePreventer] {
        prevent: artifact(TEXT) => ReturnToPreventStrike;
    },
    GrimGuisarme [DamageModifier] {
        artifact: artifact(TEXT) => ArtifactAbilitySpec::DoubleUnitStrikeDamage;
    },
    HandOfGlory [Registered] {
        layers: artifact(TEXT) => Caster(Fire, 1);
    },
    Hemogoblet [Continuous, Ability] {
        artifact_activations => named(book::Hemogoblet::NAME).when(book::Hemogoblet::TEXT)
        .apply(ArtifactActivationSpec::StoreSacrifice);
    },
    Hemogolem [Registered] {
        artifact: artifact(TEXT) => ArtifactAbilitySpec::MirrorLifeLink;
    },
    HolyWater [Continuous, Ability] {
        artifact_activations => named(book::HolyWater::NAME).when(book::HolyWater::TEXT)
        .apply(ArtifactActivationSpec::Purify);
    },
    HornOfCaerleon [Registered] {
        layers: artifact(TEXT) => Charge(NearbyMinions);
    },
    IAmColossus [Continuous] {
        printed => artifact(book::IAmColossus::TEXT)
        .permission("uses_artifact_cast_for_automaton");
        payments: artifact(TEXT).clauses(&[("Cast/0", book::IAmColossus::TEXT)]) => Offer {
            zones: &[Realm, Hand, Cemetery],
            select: Minion,
            fate: Banish,
            less: 1,
            limit: 10,
            copy: false,
        };
    },
    IronMaiden [Registered] {
        draw_effect: artifact(TEXT).clauses(&[("DrawTrigger/0", book::IronMaiden::TEXT)]) => DrawEffect::NearbyLifeLoss { per_draw: 1 };
    },
    IronManTalus [Immovable] {
        artifact: artifact(TEXT) => ArtifactAbilitySpec::ImmuneToDisableAndForcedMove;
    },
    IronShackles [Registered] {
        equipment_rule: artifact(TEXT) => DisableBearer {
            enemy_allowed: true,
        };
    },
    JustARock [] {
        artifact: artifact(TEXT) => ArtifactAbilitySpec::CastOntoCarriedArtifactToBanish;
    },
    KairosTheArchivist [] {
        archive_cycle: artifact(TEXT).clauses(&[
            ("Deathrite/0", book::KairosTheArchivist::LINE_2),
            ("Genesis/0", book::KairosTheArchivist::LINE_1),
        ]) => ArchiveCycle::CaptureOnEntryRestoreOnDeath {
            banish_source: true,
        };
    },
    KeyToTheCity [Registered] {
        equipment_rule: artifact(LINE_2) => BearerIgnoresSites;
        mana: artifact(TEXT) => Income::Controller(1);
    },
    KoscheisEgg [] {
        permanent_rule: artifact(TEXT) => HideSoul { turns: 3 };
    },
    KytheraMechanism [] {
        instructions: instruction(TEXT) => Instruction::Determine(RandomRule::AllByBearerController);
    },
    Lance [] {
        artifact: artifact(TEXT) => ArtifactAbilitySpec::BreakOnFirstStrike { damage: 1 };
    },
    LandDeed [Registered] {
        layers: artifact(TEXT) => ControlBearerSite;
    },
    LovePotion [Ability] {
        artifact_activations => named(book::LovePotion::NAME).when(book::LovePotion::TEXT)
        .apply(ArtifactActivationSpec::ControlHere);
    },
    LuckyCharm [] {
        random_event: artifact(TEXT).clauses(&[("Static/0", book::LuckyCharm::TEXT)]) => RandomEvent::BearerExtraRolls { extra: 1 };
    },
    MaddeningBells [CostModifier] {
        court_rule: artifact(TEXT).clauses(&[("Static/0", book::MaddeningBells::TEXT)]) => CourtRule::CasterSurcharge { nearby: 2 };
    },
    MagellanGlobe [Registered] {
        edge_rule: artifact(TEXT).clauses(&[("Static/0", book::MagellanGlobe::TEXT)]) => EdgeRule::ConnectOpposite;
    },
    MagneticMuzzle [Continuous, CantDrop] {
        equipment_rule: artifact(TEXT) => SilenceAndReattach;
        layers: artifact(TEXT) => SilenceBearer;
        turn_event: artifact(TEXT).clauses(&[("EndOfTurn/0", book::MagneticMuzzle::LINE_2)]) => TurnEvent::EndAttachIfAbandoned { diagonal: true };
    },
    MakeshiftBarricade [DamageModifier, DamagePreventer] {
        equipment_rule: artifact(TEXT) => PreventAlliedDamage { break_at: 3 };
    },
    MandrakeJars [Registered] {
        layers: artifact(TEXT) => Caster(Earth, 1);
    },
    MaskOfMayhem [DamageModifier] {
        equipment_rule: artifact(TEXT) => NearbyStrikes {
            mandatory: true,
            factor: 2,
        };
    },
    MeatHook [Continuous, Ability] {
        travel: artifact(TEXT).clauses(&[
            ("Activated/0", "Shoot a projectile."),
            ("Activated/1", "If a unit is hit, drag it here,"),
            ("Activated/2", "and bearer may fight it when it arrives."),
            ("Static/0", book::MeatHook::TEXT),
        ]) => Travel::TapBearerToFire {
            move_shooter: false,
            arrival: OnArrival::MayFight,
        };
    },
    MerlinsStaff [OnSpellCast] {
        equipment_rule: artifact(TEXT) => Spellcaster { power_per_cast: 1 };
    },
    MixAer [Ability],
    MixAqua [Ability],
    MixIgnis [Ability],
    MixTerra [Ability],
    NadirSeed [Registered] {
        artifact_liability: artifact(TEXT).clauses(&[("EndOfTurn/0", book::NadirSeed::TEXT)]) => Liability::SiteControllerUnspent { loss_per_mana: 1 };
    },
    OnyxCore [Provides(&[Earth])] {
        mana: artifact(TEXT) => Income::Controller(1);
    },
    OrbOfBaalBerith [OnSpellCast] {
        cast_response: artifact(TEXT).clauses(&[("Trigger/0", book::OrbOfBaalBerith::TEXT)]) => CastResponse::CopyNearbyMagic {
            once_per_turn: true,
            diagonal: true,
        };
    },
    PanpipesOfPnom [Registered] {
        permanent_static: artifact(TEXT) => PermanentStaticRuleSpec::RaiseNearbyDamageTo { minimum: 2 };
    },
    PayloadTrebuchet [Continuous, Ability] {
        artifact_activations => named(book::PayloadTrebuchet::NAME).when(book::PayloadTrebuchet::TEXT)
        .apply(ArtifactActivationSpec::LaunchDiscard);
    },
    PeacemakerArbalest [DamageModifier] {
        equipment_ranged_range: artifact(TEXT) => 1;
        strike_rider: artifact(TEXT).clauses(&[(
            "Static/1",
            "and its strikes deal 1 more damage to units for each of the following they are: Evil, artifact bearers, spellcasters, voidwalkers, submergers, burrowers, and Frogs.",
        )]) => StrikeRider::BonusPerTrait {
            amount: 1,
            evil: true,
            bearer: true,
            caster: true,
            voidwalk: true,
            submerge: true,
            burrowing: true,
            frog: true,
        };
    },
    PendragonBanner [Registered] {
        layers: artifact(TEXT) => Static(UncontestedNearbyAllies);
    },
    PendulumOfPeril [Continuous] {
        permanent_rule: artifact(TEXT) => KillHereAndAdjacent;
    },
    PhilosophersStone [OnSpellCast, CostModifier] {
        court_rule: artifact(TEXT).clauses(&[("Static/0", book::PhilosophersStone::TEXT)]) => CourtRule::FirstNewElementDiscount { amount: 1 };
    },
    PileOfSkulls [Continuous, Ability] {
        artifact_activations => named(book::PileOfSkulls::NAME).when(book::PileOfSkulls::TEXT)
        .apply(ArtifactActivationSpec::BanishForSkeleton);
    },
    PlateOfTheWhale [DamageModifier, DamagePreventer] {
        prevent => ("Artifact", "If it has more than 3 power, prevent the first instance of damage it would take each turn.", FirstAbove(3));
        rules => artifact("Bearer is immobile if it has less than 3 power.")
        .apply(ImmobileBelow(3));
    },
    PnakoticManuscript [Ability] {
        artifact_activations => named(book::PnakoticManuscript::NAME).when(book::PnakoticManuscript::TEXT)
        .apply(ArtifactActivationSpec::DrawAndTakeDamage);
    },
    PoisonousDagger [Registered] {
        layers: artifact(TEXT) => BearerLethal;
    },
    PurgeJuggernaut [Continuous] {
        turn_event: artifact(TEXT).clauses(&[("StartOfTurn/0", book::PurgeJuggernaut::TEXT)]) => TurnEvent::StartMoveKillOtherMinions {
            tap: true,
            diagonal: false,
        };
    },
    RedRockOfRavannis [BlocksCarryingHere] {
        artifact_pull: artifact(TEXT).clauses(&[("EndOfTurn/0", book::RedRockOfRavannis::LINE_2)]) => ArtifactPull::StepTowardSource {
            include_bearer: true,
            same_region: true,
        };
    },
    Rhongomyniad [Continuous, Ability] {
        artifact_activations => named(book::Rhongomyniad::NAME).when(book::Rhongomyniad::TEXT)
        .apply(ArtifactActivationSpec::PiercingThrow { damage: 3, strike_first: true });
    },
    RingOfMorrigan [Continuous, OnSpellCast] {
        cast_reaction: artifact(TEXT).clauses(&[("SpellCast/0", book::RingOfMorrigan::TEXT)]) => CastReaction::BearerMayDamageNearby { damage: 1, heal: 1 };
    },
    RollingBoulder [Continuous] {
        relic_event: artifact(TEXT).clauses(&[("Activated/0", book::RollingBoulder::TEXT)]) => RelicEvent::TapHereToRoll { damage: 4 };
    },
    RubyCore [Provides(&[Fire])] {
        mana: artifact(TEXT) => Income::Controller(1);
    },
    Scarecrow [] {
        permanent_static => artifact("Airborne minions can't enter this location.").apply(
            PermanentStaticRuleSpec::BlockEntry {
                filter: EntryBlockFilterSpec::Airborne,
            },
        );
        unit_genesis: artifact(LINE_1) => UnitGenesisSpec::BounceMinionsHere {
            filter: UnitFilterSpec::Airborne,
        };
    },
    ScreamingSkull [Registered] {
        attack_kill: artifact(TEXT).clauses(&[("Strike/0", book::ScreamingSkull::TEXT)]) => AttackKill::UntapBearer { enemy_only: true };
    },
    SensuOfTheFang [Registered] {
        layers: artifact(TEXT) => Caster(Air, 1);
    },
    SentinelTrap [Registered] {
        sentinel_trap: artifact(TEXT) => 4;
    },
    SevenLeagueBoots [BearerMovement(7)],
    ShrineOfTheDragonlord [Provides(&[Air, Earth, Fire, Water])] {
        mana: artifact(TEXT) => Income::Controller(1);
        unit_genesis: artifact(LINE_1) => UnitGenesisSpec::TeleportAllDragonsHere;
    },
    SiegeBallista [Continuous, Ability] {
        artifact_activations => named(book::SiegeBallista::NAME).when(book::SiegeBallista::TEXT)
        .apply(ArtifactActivationSpec::Weapon(Weapon {
            cost: WeaponCost::TapBearerAndAlly,
            target: WeaponTarget::UnitWithinTwoSteps,
            damage: 3,
        }));
    },
    SilverBullet [Continuous, Ability] {
        artifact_activations => named(book::SilverBullet::NAME).when(book::SilverBullet::TEXT)
        .apply(ArtifactActivationSpec::Collection { exceptional: true });
    },
    SpearOfDestiny [Ability] {
        artifact_activations => named(book::SpearOfDestiny::NAME).when(book::SpearOfDestiny::TEXT)
        .apply(ArtifactActivationSpec::TeleportAndKill);
    },
    SunkenTreasure [Continuous, OnEntry] {
        permanent_rule: artifact(TEXT) => OpponentBuries {
            water: true,
            draw: 2,
        };
    },
    SwordAndShield [Registered] {
        layers: artifact(TEXT) => Bearer(Fixed(2));
    },
    TabulaRasa [CantDrop] {
        layers: artifact(LINE_2) => SilenceAndLockBearer;
        equipment_permission: artifact(TEXT).clauses(&[("Cast/0", book::TabulaRasa::LINE_1)]) => EquipmentPermission::CastOnAnyUnit {
            include_avatar: false,
        };
    },
    TheImmortalThrone [OnSpellCast] {
        equipment_rule: artifact(TEXT) => LevelOnMatchingCost { draw: 1, win_at: 8 };
    },
    TheMalleusMaleficarum [Continuous, Ability] {
        document_cast: artifact(TEXT).clauses(&[("Cast/0", book::TheMalleusMaleficarum::TEXT)]) => DocumentCast::OnceCastCollectionMagicAtEnemyCaster {
            location: true,
            site: true,
        };
    },
    ThePallidBust [Continuous] {
        borrowing: artifact(TEXT) => BanishDeadMinion { grant_types: true };
    },
    TheRack [Continuous] {
        relic_event: artifact(TEXT).clauses(&[
            (
                "Strike/0",
                "Whenever the bearer strikes an Avatar, stretch them so that they also occupy another adjacent location.",
            ),
            (
                "Strike/1",
                "Then they lose 1 life for each location they occupy.",
            ),
        ]) => RelicEvent::StretchStruckAvatar {
            life_per_location: 1,
        };
    },
    TheRoundTable [Registered] {
        equipment_rule: artifact(TEXT) => BackRowCourt { draw: 1 };
    },
    ThumbScrews [OnSpellCast] {
        cast_reaction: artifact(TEXT).clauses(&[("CastReaction/0", book::ThumbScrews::TEXT)]) => CastReaction::NearbyAvatarLoss { per_spell: 1 };
    },
    TombstoneWardens [Registered] {
        artifact: artifact(TEXT) => ArtifactAbilitySpec::AnimateOnOpponentTurn;
    },
    Toolbox [Continuous, Ability] {
        artifact_activations => named(book::Toolbox::NAME).when(book::Toolbox::TEXT)
        .apply(ArtifactActivationSpec::Collection { exceptional: false });
    },
    TorchAndPitchfork [Registered] {
        layers: artifact(TEXT) => Static(NearbyOrdinaryAlliesOfOrdinaryBearer);
    },
    TorridOmphalos [] {
        omphalos_elements: artifact(TEXT) => OmphalosElements([OmphalosElement::Earth, OmphalosElement::Fire]);
    },
    TorshammarTrinket [Registered] {
        end_turn_policy => (
            "Artifact",
            TurnText {
                line: concat!(
                    "Bearer has +1 power. ",
                    "After each turn, return this to its owner’s hand."
                ),
                clause: "After each turn, return this to its owner’s hand.",
            },
            EndTurnPolicySpec::ReturnToOwnerHand,
        );
    },
    TruesightCrossbow [BearerTruesight] {
        equipment_ranged_range: artifact(TEXT) => 1;
    },
    UndertakerEngine [Continuous] {
        permanent_rule: artifact(TEXT) => ToggleBurialHere;
    },
    WiccanTools [Ability] {
        artifact_activations => named(book::WiccanTools::NAME).when(book::WiccanTools::TEXT)
        .apply(ArtifactActivationSpec::GrantSpellcaster);
    },
    WickerManikin [Registered] {
        artifact: artifact(TEXT) => ArtifactAbilitySpec::NonFireSpellcaster;
    },
    WingsOfInvention [BearerMovement(1)] {
        layers: artifact(TEXT) => FlyingMinion(1);
    },
    TreasureMap [Ability] {
        marked_reward: artifact(TEXT).clauses(&[(
            "Activated/0",
            "Before setup, mark a square on this Map in the East or West. Banish at the spot marked X → Conjure five Treasure tokens here.",
        )]) => MarkedReward::BanishAtMarkForTreasure {
            count: 5,
            exclude_center: true,
        };
    },
    Treasure [Continuous] {
        start_turn_policy => (
            "Artifact",
            TurnText::line(
                book::Treasure::TEXT,
            ),
            StartTurnPolicySpec::MaySacrificeSelfAndOtherArtifactDraw { count: 1 },
        );
    },
}
