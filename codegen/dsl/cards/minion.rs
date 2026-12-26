use super::*;

printings! { Minion;
    AajKegonGhostCrabs [GrantsPower] {
        layers: minion(LINE_2) => Terrain(VoidInRow);
    },
    AbaddonSuccubus [Continuous, Ability] {
        unit_activated: minion(TEXT) => UnitActivatedSpec { once_per_turn: true, effect: UnitActivatedEffectSpec::LureAdjacentEnemy { damage: 2, heal: 2 } };
    },
    AccursedAlbatross [] {
        minion_rule: minion(TEXT) => KillKillersOtherAllies { nearby: true };
    },
    AdeptIllusionist [Continuous, Ability] {
        resolutions: instruction(LINE_2) => TapToFind(
            find(SameName, &[Hand, Cemetery, SpellbookOnRequest]).summon(WithinRegion)
        );
    },
    Adtonitum [Continuous, OnEntry] {
        movement: minion(LINE_2) => MovementRuleSpec::DamageOtherOnStop(3);
    },
    Aethermoeba [Registered] {
        body_shape: minion(TEXT).clauses(&[(
            "Static/0",
            "Voidwalk Moves by expanding from any part of itself. It occupies all locations it has ever occupied, and has +1 power for each one that is void.",
        )]) => BodyShape::Expand {
            void_only: true,
            power_per_location: 1,
        };
    },
    Aino [Continuous] {
        end_movement: minion(TEXT).clauses(&[("EndOfTurn/0", book::Aino::TEXT)]) => EndMovement::MayCrossTopBottom { gain_stealth: true };
    },
    AlbespinePikemen [Registered] {
        combat: minion(TEXT) => CombatRuleSpec::StrikeFirstWhileAttacking;
    },
    AmazonWarriors [],
    AncientDragon [Ability] {
        unit_rule_abilities: minion(LINE_2) => UnitRuleAbilitySpec { once_per_turn: false, effect: UnitRuleAbilityEffectSpec::TapLocationDamage { range: TargetRangeSpec::Nearby, amount: 4, exclude_self: true, token_per_death: None } };
    },
    AngelAscendant [GrantsPower, GrantsKeywords] {
        layers: minion(TEXT) => Ward(AirborneAndPower(1));
    },
    AngryMob [Program(Genesis, &[KillUnit])] {
        prompted_genesis: minion(TEXT) => Select {
            reach: Adjacent,
            select: Target(Rare),
            optional: false,
            outcome: Kill,
        };
    },
    AnuiUndine [GrantsPower] {
        layers: minion(LINE_2) => Terrain(BodyOfWater);
    },
    ApostlesOfThamariel [Continuous] {
        resolutions: instruction(TEXT) => Find(
            find(Angel, &[TopThenShuffle(7)])
                .summon(Anywhere)
                .banish_when_source_leaves()
        );
    },
    ApprenticeWizard [],
    AramosMercenaries [Continuous] {
        payments: minion(TEXT).clauses(&[("Cast/0", book::AramosMercenaries::TEXT)]) => RandomDiscardInsteadOfMana;
    },
    ArchangelGabriel [] {
        minion_trigger: minion(LINE_2) => MinionTriggerRuleSpec::GenesisPrivateSpell;
    },
    ArchangelMichael [Continuous] {
        minion_trigger: minion(LINE_2) => MinionTriggerRuleSpec::GenesisStepThenStrikeEnemies;
    },
    ArchangelRaphael [Continuous] {
        minion_trigger: minion(LINE_2) => MinionTriggerRuleSpec::GenesisStrikeOrWardNearbyAvatar;
    },
    ArchangelSamael [] {
        unit_genesis: minion(LINE_2) => UnitGenesisSpec::LoseLifePerEvilMinion {
            include_cemetery: true,
            per_minion: 1,
        };
    },
    ArjaroExorcist [Continuous] {
        encounter_genesis: minion(TEXT).clauses(&[("Genesis/1", book::ArjaroExorcist::LINE_2)]) => EncounterGenesis::Banish {
            demons: true,
            spirits: true,
            auras: true,
            diagonal: false,
        };
    },
    ArmyOfTheDead [OnEntry],
    AskelonPhoenix [DamageModifier, DamagePreventer] {
        prevent: minion(LINE_2) => FireToTurnPower(1);
    },
    Asmodeus [Ability] {
        unit_action: minion(TEXT).clauses(&[("Activated/1", book::Asmodeus::LINE_2)]) => UnitAction::BreakStealthDestroyOthers {
            site: true,
            artifacts: true,
        };
    },
    AssimilatorSnail [Continuous, Ability] {
        change_control: minion(TEXT).clauses(&[("Activated/0", book::AssimilatorSnail::TEXT)]) => ChangeControl::BanishDeadCopyUntilNextStart {
            both_cemeteries: true,
        };
    },
    AtlasWanderers [Continuous] {
        site_exchange: minion(TEXT).clauses(&[("Genesis/0", book::AtlasWanderers::TEXT)]) => SiteExchange::OnEntry { diagonal: false };
    },
    AutumnUnicorn [],
    AvengingAngel [Registered] {
        minion_condition: minion(TEXT) => MinionConditionSpec::ChargeAndLethalIfAllyDiedLastTurn;
    },
    AwakenedMummies [OnEntry, SummonUnderground] {
        summon_modifier: minion(TEXT).clauses(&[
            (
                "Trigger/0",
                "When an enemy unit moves onto the ground above them, they unburrow and fight.",
            ),
            ("Summon/0", "Summon Awakened Mummies burrowed safely."),
        ]) => SummonModifier::UndergroundAmbush {
            safe: true,
            enemy_only: true,
        };
    },
    AzuridgeCaravan [Registered] {
        unit_trait: minion(TEXT).clauses(&[("Static/0", book::AzuridgeCaravan::TEXT)]) => UnitTrait::AllTypesAndElements {
            suppressed_elements: 0b0100,
        };
    },
    BalorOfTheEvilEye [Continuous, Ability] {
        aim: minion(TEXT) => OncePerTurn.volley(2);
    },
    BandOfThieves [],
    BaneWidow [Program(Genesis, &[KillUnit])] {
        prompted_genesis: minion(TEXT) => Select {
            reach: Here,
            select: Target(Minion),
            optional: true,
            outcome: Kill,
        };
    },
    BaneOfAventis [] {
        unit_genesis: minion(TEXT) => UnitGenesisSpec::GainControlNearbyWardedMinions;
    },
    BargingBarghest [],
    BarrowWight [Registered] {
        minion_condition: minion(TEXT) => MinionConditionSpec::SacrificeSkeletonToSummonFromCemetery { mana_cost: 2, use_skeleton_region: false };
    },
    BeastOfBurden [Registered],
    BelmotteLongbowmen [],
    Bitten [] {
        prompted_genesis: minion(LINE_1) => Select {
            reach: Nearby,
            select: Target(Evil),
            optional: false,
            outcome: Strike,
        };
        hook_deathrite: minion(LINE_2) => Deathrite(SummonTokenHereForOpponent { count: 1 });
    },
    BitterDeparted [Continuous] {
        prompted_genesis: minion(TEXT) => MayTeleportToLastKillerAndStrike;
    },
    BlackCat [OnWouldDie] {
        instructions: instruction(LINE_1) => Instruction::Lives(9);
        instructions_line_2: instruction(LINE_2) => Instruction::Determine(RandomRule::OpposingByUnitController);
    },
    BlackKnight [Registered] {
        minion_passive: minion(TEXT) => MinionPassiveSpec::LifeCompareCastDiscount { discount: 2, more_life: true };
    },
    BlacksmithFamily [Provides(&[Fire])],
    Bladderblimp [] {
        mortality: minion(TEXT).clauses(&[("Deathrite/0", book::Bladderblimp::LINE_2)]) => Mortality::LifeLossPerNearbySite { amount: 1 };
    },
    BloodRavens [Registered] {
        strike: instruction(LINE_2) => StrikePolicy::HealControllerByDealtDamage;
    },
    BlueKnight [],
    BluecapKnockers [Registered] {
        rule_permissions => named(book::BluecapKnockers::NAME)
        .when("site can't be moved, destroyed, or modified.")
        .permission("protects_own_site");
    },
    Blunderbore [Registered] {
        minion_rule: minion(TEXT) => GiantsBanishKills { power: 1 };
    },
    BodachBogeyman [Continuous, Ability] {
        special_action: minion(TEXT).clauses(&[
            ("Activated/0", "Can pick up adjacent weaker enemy minions."),
            ("Static/0", "They're disables while carried."),
        ]) => SpecialAction::PickupAdjacentEnemies {
            weaker_only: true,
            disable: true,
        };
    },
    BoneJumble [Continuous] {
        minion_condition: minion(TEXT) => MinionConditionSpec::SacrificeSkeletonToSummonFromCemetery { mana_cost: 1, use_skeleton_region: false };
    },
    BoneRabble [Continuous] {
        resurrection: minion(TEXT).clauses(&[("Trigger/0", book::BoneRabble::TEXT)]) => Resurrection::MayReturnHereOnSitePlay { element: 2 };
    },
    BookBurners [Continuous, Ability] {
        unit_activated: minion(TEXT) => UnitActivatedSpec { once_per_turn: true, effect: UnitActivatedEffectSpec::BanishDocumentOrCemeteryMagic };
    },
    BoskTroll [],
    Boudicca [Registered] {
        combat: minion(TEXT) => CombatRuleSpec::OtherAlliesSiteAttackBonus { bonus: 3 };
    },
    BoundSpirit [Registered] {
        layers: minion(TEXT) => RequireAdjacentCaster;
    },
    BridgeTroll [Registered] {
        unit_response: minion(TEXT).clauses(&[("Triggered/0", book::BridgeTroll::TEXT)]) => UnitResponse::OnAttackBankRemainingMana { enemy_only: true };
    },
    BrobdingnagBullfrog [] {
        resolutions: instruction(TEXT) => Meet(Contact {
            select: Target(OtherHere),
            travel: AlreadyHere,
            optional: false,
            then: CarryDisabled,
        });
        unit_transport_ongoing: minion(TEXT) => "Belly";
    },
    BroomstickWitch [],
    BrotherKnight [Continuous] {
        resolutions: instruction(TEXT) => Find(
            find(SameName, &[Hand, SpellbookOnRequest]).summon(Here)
        );
    },
    BrownBears [],
    Bruin [DamageModifier] {
        redirections: minion(TEXT) => Redirect {protected:Protected::Avatar,reach:Reach::Nearby,optional:false};
    },
    BullDemonsOfAdum [Continuous, Ability] {
        unit_activated: minion(TEXT) => UnitActivatedSpec { once_per_turn: false, effect: UnitActivatedEffectSpec::TapCardinalMoveAndStrikeUntapped { steps: 3 } };
    },
    Caelestis [Ability, CostModifier] {
        interaction: minion(TEXT).clauses(&[("Activated/0", book::Caelestis::LINE_2)]) => Interaction::TapNextFreeCastHere { dragon_only: true };
    },
    CandlemasMonks [] {
        hook_deathrite: minion(TEXT) => Deathrite(ProceedToEndPhase);
    },
    CaptainBaldassare [Registered] {
        plunder_rule: minion(TEXT).clauses(&[
            (
                "Attack/0",
                "Whenever Captain Baldassare attacks a unit or site, the defending player discards their topmost three spells.",
            ),
            (
                "Attack/1",
                "You may cast each of those spells once this turn, ignoring threshold requirements.",
            ),
        ]) => PlunderRule::OnAttack { spells: 3 };
    },
    CarrionBeetles [Continuous] {
        minion_trigger: minion(LINE_2) => MinionTriggerRuleSpec::GenesisBanishFromOneCemetery { count: 3 };
    },
    CastleHaunt [OnEntry] {
        minion_condition: minion(TEXT) => MinionConditionSpec::CastEliteOrUniqueDiesIfLeaves;
    },
    CastleServants [Provides(&[Air])],
    CauldronCrones [Continuous] {
        genesis_zone: minion(LINE_2) => GenesisZoneRuleSpec::GenesisMaySacrificeOtherDraw { count: 1 };
    },
    CaveTrolls [],
    CemeteryRats [] {
        unit_genesis: minion(LINE_2) => UnitGenesisSpec::MillSpellbook { count: 2 };
    },
    CerberusInChains [OnEntry] {
        tether: minion(TEXT).clauses(&[(
            "Static/0",
            "Must be summoned to your location. Cerberus in Chains automatically follows you and can't move itself away.",
        )]) => Tether::FollowAvatar {
            summon_here: true,
            prevent_separation: true,
        };
    },
    Cherubim [Continuous, Ability] {
        aim: minion(LINE_2) => Tap.projectile(4);
    },
    Clairvoyant [Continuous, Ability] {
        unit_activated: minion(LINE_2) => UnitActivatedSpec { once_per_turn: true, effect: UnitActivatedEffectSpec::BanishDeadMinionPeekTopSpell };
    },
    ClamorOfHarpies [Continuous] {
        prompted_genesis: minion(LINE_2) => MoveWeakerHere {
            adjacent_site: false,
            ignore_regions: false,
            may_strike: true,
        };
    },
    CloudSpirit [],
    ColickyDragonettes [Continuous] {
        unit_projectile: minion(TEXT) => UnitProjectileRuleSpec::EndTurnShoot { damage: 1 };
    },
    CommonCottagers [Provides(&[Earth])],
    ConquerorWorm [] {
        end_turn_policy => (
            "Minion",
            TurnText::line(
                book::ConquerorWorm::TEXT,
            ),
            EndTurnPolicySpec::ClaimUnoccupiedSite,
        );
    },
    CoralReefKelpie [],
    CorruptorFreak [Program(End, &[Damage(2)])] {
        damage_site => EndTurnSiteDamage {
            card: book::CorruptorFreak::NAME,
            ordinal: 0,
            amount: 2,
            scenario: "printed_damage::printed_site_damage_uses_site_control_and_ward_without_a_death_blow",
        };
    },
    CourtJester [] {
        random_event: minion(TEXT).clauses(&[("EndOfTurn/0", book::CourtJester::TEXT)]) => RandomEvent::EndDiscardNearbyAvatars { include_self: true };
    },
    CourtesanThaïs [] {
        entry_hand_or_control: minion(TEXT).clauses(&[("Genesis/0", book::CourtesanThaïs::TEXT)]) => EntryCommand::PreviousPlayerControlsNextTurn { include_self: true };
    },
    CoyNixie [Continuous, Ability] {
        unit_activated: minion(LINE_2) => UnitActivatedSpec { once_per_turn: true, effect: UnitActivatedEffectSpec::PullNearbyEnemyAndTap };
    },
    CrankyOverseer [Ability] {
        unit_rule_abilities: minion(TEXT) => UnitRuleAbilitySpec { once_per_turn: true, effect: UnitRuleAbilityEffectSpec::DamageAndUntapAdjacentOrdinary { amount: 1 } };
    },
    Crawler [Registered] {
        combat: minion(TEXT) => CombatRuleSpec::ProjectilesFlyOver {
            adjacent_allies: false,
        };
    },
    CrawlingCongregation [Registered] {
        combat: minion(TEXT) => CombatRuleSpec::ProjectilesFlyOver {
            adjacent_allies: true,
        };
    },
    CrollMorlocks [],
    CrownPrince [Program(Deathrite, &[BounceUnit])] {
        hook_deathrite: minion(TEXT) => Deathrite(ReturnSelfIfOtherMortal);
    },
    DalceanPhalanx [Registered] {
        minion_passive: minion(TEXT) => MinionPassiveSpec::RestrictSelf(Direction::Forward);
    },
    DameBritomart [Continuous] {
        interaction: minion(TEXT).clauses(&[("Replacement/0", book::DameBritomart::LINE_2)]) => Interaction::ReplaceAttackWithRescue { mortals_only: true };
    },
    DaperyllVampire [Registered] {
        strike: instruction(LINE_2) => StrikePolicy::HealControllerByDealtDamage;
    },
    DeadOfNightDemon [],
    DeathDealer [] {
        unit_genesis: minion(TEXT) => UnitGenesisSpec::KillOtherMinions;
    },
    DeathKnight [GrantsPower] {
        grant_text: instruction(TEXT) => Grant { scope: Nearby, other: true, allies: true, tribe: Some(Undead), max_power: None, effect: Power(1) };
    },
    DeepSeaMermaids [] {
        unit_genesis: minion(LINE_2) => UnitGenesisSpec::DrawBottomSpellbook;
    },
    DemonHunter [Program(Genesis, &[KillUnit])] {
        prompted_genesis: minion(TEXT) => Select {
            reach: Adjacent,
            select: Target(Demon),
            optional: false,
            outcome: Kill,
        };
    },
    DesecratorKite [Program(End, &[Damage(1)])] {
        damage_site => EndTurnSiteDamage {
            card: book::DesecratorKite::NAME,
            ordinal: 0,
            amount: 1,
            scenario: "printed_damage::printed_site_damage_uses_site_control_and_ward_without_a_death_blow",
        };
    },
    DiluvianKraken [Ability] {
        unit_rule_abilities: minion(LINE_2) => UnitRuleAbilitySpec { once_per_turn: false, effect: UnitRuleAbilityEffectSpec::TapSurfaceAndStrikeNearby };
    },
    DiriumFomorians [],
    DoctorDemetrius [Ability] {
        unit_rule_abilities: minion(TEXT) => UnitRuleAbilitySpec { once_per_turn: true, effect: UnitRuleAbilityEffectSpec::WardAdjacentOtherMinion };
    },
    DoomsdayCult [Registered] {
        top_access: minion(TEXT).clauses(&[(
            "Static/0",
            "Players play with the top card of their spellbook revealed. Players may cast Evil from the top of their spellbook here.",
        )]) => TopAccess::RevealMinionsHere { evil_only: true };
    },
    DoomsdayProphet [DamageModifier] {
        minion_rule: minion(TEXT) => NearbyNonStrikeDamage { factor: 2 };
    },
    DormantMonstrosity [Registered] {
        cast_line_2: instruction(LINE_2) => &[Corner, Void, Discount(HereOrAdjacent, 2)] as &[CastRule];
    },
    DracoCorvus [Ability] {
        unit_activated: minion(LINE_2) => UnitActivatedSpec { once_per_turn: false, effect: UnitActivatedEffectSpec::TapTeleportToBurrowTappedMinion };
    },
    DraconianBonekite [Ability] {
        unit_rule_abilities: minion(LINE_2) => UnitRuleAbilitySpec { once_per_turn: false, effect: UnitRuleAbilityEffectSpec::TapLocationDamage { range: TargetRangeSpec::Nearby, amount: 3, exclude_self: true, token_per_death: Some(crate::catalog::OutputCard::Skeleton) } };
    },
    Dreadwing [Continuous] {
        minion_trigger: minion(LINE_2) => MinionTriggerRuleSpec::GenesisStrikeAvatarUnlessDiscard;
    },
    Drowned [SummonUnderwater],
    DwarvenDiggingTeam [GrantsKeywords] {
        digging_grant: minion(TEXT).clauses(&[("Static/1", book::DwarvenDiggingTeam::LINE_2)]) => DiggingGrant::AlliedOnSites { diagonal: true };
    },
    EarlOfTheIvoryTowers [DamageModifier, DamagePreventer] {
        minion_rule: minion(TEXT) => ProtectionFromOrdinary;
    },
    EastWestDragon [Registered] {
        minion_passive: minion(TEXT) => MinionPassiveSpec::FreeSidewaysMovement;
    },
    ElthamTownsfolk [],
    EnragedFamiliar [GrantsPower] {
        minion_condition: minion(TEXT) => MinionConditionSpec::PowerIfLostLifeThisTurn { bonus: 2 };
    },
    Entombed [SummonUnderground],
    EscyllionCyclops [Registered] {
        combat: minion(TEXT) => CombatRuleSpec::NoDefensiveStrike;
    },
    EstrangedLoner [Continuous] {
        minion_deathrite: minion(TEXT) => MinionDeathriteSpec::DeathriteMaySummonFromCollection;
    },
    EvilTwin [] {
        entry_copy: minion(TEXT) => EntryCopySpec::EnemyMinion;
    },
    FailedMutation [MagicProtected],
    FaithIncarnate [GrantsPower] {
        layers: minion(TEXT) => Ward(RealmPower(2));
    },
    FallenAngel [GrantsPower] {
        grant_line_2: instruction(LINE_2) => Grant { scope: Nearby, other: false, allies: true, tribe: Some(Demon), max_power: None, effect: Power(1) };
    },
    FarEastAssassin [Continuous, Ability] {
        unit_action: minion(TEXT).clauses(&[("Activated/1", book::FarEastAssassin::LINE_2)]) => UnitAction::TapThrowForCost { diagonal: false };
    },
    FelbogFrogMen [Registered] {
        minion_condition: minion(TEXT) => MinionConditionSpec::LeapOverAdjacentSites;
    },
    FenvaleMuse [Continuous, OnSpellCast] {
        cast_reaction: minion(TEXT).clauses(&[("SpellCast/0", book::FenvaleMuse::LINE_2)]) => CastReaction::MayRepeatRiverGenesis { diagonal: true };
    },
    FeyChangeling [Program(Genesis, &[BounceUnit])] {
        prompted_genesis: minion(LINE_2) => Select {
            reach: Here,
            select: Choose(Minion),
            optional: true,
            outcome: ReturnToHand,
        };
    },
    FieldLaborers [Ability] {
        unit_rule_abilities: minion(TEXT) => UnitRuleAbilitySpec { once_per_turn: false, effect: UnitRuleAbilityEffectSpec::TapGainMana { amount: 2 } };
    },
    FineCourser [Registered],
    Finwife [Registered] {
        minion_rule: minion(TEXT) => ManaPerNearbyEnemyAvatar { amount: 2 };
    },
    FishermansFamily [Provides(&[Water])],
    Flagellant [Registered] {
        combat: minion(TEXT) => CombatRuleSpec::HealControllerOnDamage { amount: 1 };
    },
    FlamingSkull [],
    Flayer [] {
        unit_genesis: minion(TEXT) => UnitGenesisSpec::DamageOtherUnits {
            area: UnitAreaSpec::Nearby,
            amount: 1,
        };
    },
    FootSoldierEnglish [],
    FootSoldierSaracen [],
    FootSoldier1 [],
    FootSoldier2 [],
    FootSoldier3 [],
    FootSoldiers [],
    Forsaken [Registered] {
        cast_line_2: instruction(LINE_2) => &[OuterColumn] as &[CastRule];
    },
    FowlBones [Registered] {
        minion_condition: minion(TEXT) => MinionConditionSpec::SacrificeSkeletonToSummonFromCemetery { mana_cost: 1, use_skeleton_region: false };
    },
    FriskyRedSquirrel [Continuous] {
        reveal_genesis: minion(TEXT).clauses(&[("Genesis/0", book::FriskyRedSquirrel::TEXT)]) => RevealGenesis::HideCarriableUnderSite { diagonal: true };
    },
    Frog [],
    FrogBlue [],
    FrogGreen [],
    FrogRed [],
    FrontierSettlers [Continuous, Ability] {
        genesis_zone: minion(TEXT) => GenesisZoneRuleSpec::TapPlayTopSiteMoveLoseAbility;
    },
    FrozenHorror [Ability] {
        unit_activated: minion(LINE_2) => UnitActivatedSpec { once_per_turn: false, effect: UnitActivatedEffectSpec::BreakStealthDisableNearby { other: true } };
    },
    Gargantula [Continuous] {
        resolutions: instruction(TEXT) => Meet(Contact {
            select: Choose(AdjacentMinion),
            travel: PullHere,
            optional: true,
            then: Cocoon,
        });
    },
    GhostShip [Continuous, OnEntry] {
        unit_response: minion(TEXT).clauses(&[("Triggered/1", book::GhostShip::LINE_2)]) => UnitResponse::FromVoidMaySummonSpirit {
            either_cemetery: true,
        };
    },
    Ghoul [],
    GiantKiller [Program(Genesis, &[KillUnit])] {
        prompted_genesis: minion(TEXT) => Select {
            reach: Nearby,
            select: Target(Giant),
            optional: false,
            outcome: Kill,
        };
    },
    GiantShark [Continuous, OnEntry] {
        water_pursuit: minion(TEXT).clauses(&[(
            "SiteMovement/0",
            "Submerge, Waterbound Whenever another unit enters or moves between sites in this body of water, Giant Shark moves to that unit to fight it.",
        )]) => WaterPursuit::FightOnArrival {
            enemies_only: false,
        };
    },
    GibbousNightgaunts [],
    GloamToads [Continuous, Ability] {
        unit_activated: minion(LINE_2) => UnitActivatedSpec { once_per_turn: false, effect: UnitActivatedEffectSpec::TapDragAdjacent { may_strike: true } };
    },
    GnarledWendigo [Registered] {
        payments: minion(TEXT).clauses(&[("Cast/0", book::GnarledWendigo::TEXT)]) => Offer {
            zones: &[Realm],
            select: AtDestination,
            fate: Sacrifice,
            less: 2,
            limit: 3,
            copy: false,
        };
    },
    GneissgnathGnomes [Continuous] {
        end_turn_policy => (
            "Minion",
            TurnText::line(book::GneissgnathGnomes::LINE_2),
            EndTurnPolicySpec::MayBurrow,
        );
    },
    GoatForAzazel [DamageModifier] {
        redirections: minion(TEXT) => Redirect {protected:Protected::Ally,reach:Reach::Anywhere,optional:false};
    },
    Golgor [Ability] {
        unit_rule_abilities: minion(TEXT) => UnitRuleAbilitySpec { once_per_turn: true, effect: UnitRuleAbilityEffectSpec::BanishWeakMinionsAtAdjacent { max_power: 2 } };
    },
    GossamerGhost [Registered] {
        minion_passive: minion(TEXT) => MinionPassiveSpec::ImmuneToImmobilizeAndDisable;
    },
    GrainSparrow [Program(Genesis, &[GainLife(2, Controller)])] {
        genesis => minion(book::GrainSparrow::LINE_2)
        .at(Genesis)
        .perform(&[GainLife(2, Controller)]);
    },
    GranaryRats [Registered] {
        combat: minion(TEXT) => CombatRuleSpec::SuppressSiteThreshold;
    },
    GrandOldBoar [GrantsKeywords] {
        minion_passive: minion(TEXT) => MinionPassiveSpec::ChargeIfDeadSqueakers;
    },
    GrandmasterWizard [Program(Genesis, &[DrawSpellbook(3)])] {
        genesis => minion(book::GrandmasterWizard::LINE_2)
        .at(Genesis)
        .perform(&[DrawSpellbook(3)]);
    },
    Gravedigger [] {
        prompted_genesis: minion(TEXT) => Select {
            reach: Adjacent,
            select: Target(Undead),
            optional: false,
            outcome: Burrow,
        };
    },
    GreatOldOne [] {
        genesis: minion(TEXT) => &Operand::RealmFlood;
    },
    GreaterBloodDemon [Program(Genesis, &[LoseLife(4, Controller)])] {
        genesis => minion(book::GreaterBloodDemon::TEXT)
        .at(Genesis)
        .perform(&[LoseLife(4, Controller)]);
    },
    GreyWolves [GrantsPower] {
        unlimited_spells => named(book::GreyWolves::NAME).apply(book::GreyWolves::LINE_1);
        layers: minion(LINE_2) => NearbyCopies("Grey Wolves", false);
    },
    GriefLarvae [Program(End, &[Damage(1)])] {
        damage_site => EndTurnSiteDamage {
            card: book::GriefLarvae::NAME,
            ordinal: 0,
            amount: 1,
            scenario: "printed_damage::printed_site_damage_uses_site_control_and_ward_without_a_death_blow",
        };
    },
    GrigoriRasputin [Continuous] {
        inheritance: minion(TEXT).clauses(&[(
            "Activated/0",
            "Spellcaster Banish an Evil ally → Cast Rasputin from your cemetery to there. He adds their power and abilities to his own until he dies again.",
        )]) => Inheritance::BanishAllyToCastHereWithPowerAndAbilities { evil_only: true };
    },
    GrimReaper [OnWouldDie] {
        mortality: minion(TEXT).clauses(&[(
            "Kill/0",
            "Lethal Whenever Grim Reaper kills a minion, banish that minion and all copies. Search its owner's cemetery, hand, and spellbook and banish any copies. They shuffle.",
        )]) => Mortality::BanishKilledMinionAndCopies { search_owner: true };
    },
    GrössePoltergeist [Continuous, Ability] {
        animation_rule: minion(TEXT).clauses(&[("Activated/0", book::GrössePoltergeist::TEXT)]) => AnimationRule::TapToControlAndAnimateAtCost { diagonal: true };
    },
    GuardianAngel [] {
        resolutions: instruction(LINE_2) => Meet(Contact {
            select: Choose(WeakerAllyInRegion),
            travel: FlyTo,
            optional: false,
            then: GiveWard,
        });
    },
    GuileSirens [Continuous] {
        start_turn_policy => (
            "Minion",
            TurnText {
                line: book::GuileSirens::LINE_2,
                clause: concat!(
                    "Submerge ",
                    "At the start of your turn, force target nearby enemy minion to take a step toward Guile Sirens."
                ),
            },
            StartTurnPolicySpec::PullNearbyEnemyOneStep,
        );
    },
    GyreHippogriffs [],
    HaastEagle [Registered] {
        unit_transports: minion(TEXT) => UnitTransportSpec::OneWeakerAlliedMinion;
    },
    HarassingRuffians [CantBeDefended],
    HauntlessHead [Continuous] {
        random_event: minion(TEXT).clauses(&[("StartTrigger/0", book::HauntlessHead::LINE_2)]) => RandomEvent::StartTeleport { include_void: true };
    },
    HeadlessHaunt [Continuous] {
        random_event: minion(TEXT).clauses(&[("StartTrigger/0", book::HeadlessHaunt::LINE_2)]) => RandomEvent::StartTeleport { include_void: true };
    },
    HearkeningKraken [SummonUnderwater] {
        cast_line_2: instruction(LINE_2) => &[Discount(EnemiesInWaterBody, 1)] as &[CastRule];
    },
    Hellhounds [],
    Hellstar [CantAttackSites, CantDefendEver] {
        battle_rule: minion(TEXT) => ForbidAttackAndDefense;
        burst: minion(TEXT).clauses(&[(
            "StartOfTurn/2",
            "At the start of your turn, each other unit at affected locations takes damage:",
        )]) => Burst::StartDamageOthers {
            grid: Grid {
                rows: &[&[3, 5, 3], &[5, 7, 5], &[3, 5, 3]],
                origin: (1, 1),
            },
        };
    },
    HelpfulHob [Program(Genesis, &[UntapUnit(ChosenUnit)])] {
        resolutions: instruction(TEXT) => choose(Adjacent, TappedAlly, Untap);
    },
    Hemogoblin [] {
        hook_deathrite: minion(TEXT) => GenesisAndDeathrite(SetPlayersMaxLifeToCurrent);
    },
    HereticsOfSeth [Continuous] {
        resolutions: instruction(TEXT) => choose(Nearby, Warded, TransferWard);
    },
    HighlandClansmen [],
    HighlandFalconer [Continuous] {
        resolutions: instruction(TEXT) => Find(
            find(Beast { airborne: true, max_cost: 2 }, &[Hand, SpellbookOnRequest]).summon(Here)
        );
    },
    HighlandPrincess [Continuous] {
        search: minion(TEXT) => SearchRuleSpec::CheapArtifact;
    },
    HillockBasilisk [Registered] {
        interaction: minion(TEXT).clauses(&[("Static/0", book::HillockBasilisk::TEXT)]) => Interaction::RestingDisable {
            here: true,
            forward: true,
        };
    },
    HollowOne [Registered] {
        minion_condition: minion(TEXT) => MinionConditionSpec::DisabledUntilNearbyMortalOrBeastDies;
    },
    HolyWarrior [],
    HorribleHybrids [],
    Hotwheel [Continuous] {
        resolutions: instruction(TEXT) => ForwardStrike { steps: 2 };
    },
    HoundsOfOndaros [Registered],
    HouseArnBannerman [GrantsPower] {
        grant_text: instruction(TEXT) => Grant { scope: Nearby, other: true, allies: true, tribe: None, max_power: None, effect: Power(1) };
    },
    HuntingParty [Registered] {
        layers: minion(LINE_2) => Loss(NearbyEnemyStealth);
    },
    Hyperparasite [GrantsKeywords] {
        unit_transports: minion(TEXT) => UnitTransportSpec::OneAnyMinion;
    },
    HyterSprites [Continuous] {
        entry_choice: minion(TEXT).clauses(&[("Genesis/0", book::HyterSprites::TEXT)]) => EntryChoice::ProhibitSpellUntilNextTurn {
            include_minions: true,
        };
    },
    IgnisRex [Ability, DamageModifier, DamagePreventer] {
        prevent => ("Minion", "Immune to fire damage", Unit(ImmuneToFireDamage));
        minion_passive: minion(LINE_2) => MinionPassiveSpec::ActivateDiscardFireBlast { damage: 3 };
    },
    Ignited [] {
        hook_end_of_turn: minion(LINE_2) => HookEndOfTurn::KillSelf;
    },
    InfernalLegion [] {
        end_turn_area => EndTurnAreaDamage {
            card: book::InfernalLegion::NAME,
            ordinal: 0,
            amount: 3,
            subject: crate::operand::Subject::OtherAdjacentUnits,
            scenario: "printed_damage::infernal_legion_waits_for_damage_choices_before_the_next_end_trigger",
        };
    },
    InstigatorImp [Continuous] {
        encounter_genesis: minion(TEXT).clauses(&[("Genesis/0", book::InstigatorImp::TEXT)]) => EncounterGenesis::FightTwoEnemyMinions { diagonal: true };
    },
    IntrepidHero [Registered] {
        combat: minion(TEXT) => CombatRuleSpec::LethalToEvil;
    },
    JackTheRipper [Continuous] {
        ambush: minion(TEXT).clauses(&[(
            "Cast/0",
            "Stealth May be cast to any Mortal, silencing then killing them, without breaking Stealth.",
        )]) => Ambush::KillMortal {
            silence_first: true,
        };
    },
    KarkemishChimera [Continuous] {
        battle_rule: minion(TEXT) => AttackUnits { limit: 3 };
    },
    KeeningBanshee [Registered] {
        minion_condition: minion(TEXT) => MinionConditionSpec::FreeCastIfAlliedMortalDiedThisTurn;
    },
    KettletopLeprechaun [],
    KhamaseenMummy [Continuous, OnEntry] {
        on_unburrow: minion(TEXT).clauses(&[(
            "Trigger/0",
            "Burrowing Whenever this unburrows, you may trigger the Genesis of a nearby Desert.",
        )]) => Unburrow::MayRepeatDesertGenesis { diagonal: true };
    },
    KingArthur [] {
        minion_rule: minion(TEXT) => EnforceOwnerControl;
    },
    KingOfTheRealm [GrantsPower] {
        grant_line_1: instruction(LINE_1) => Grant { scope: All, other: true, allies: false, tribe: Some(Mortal), max_power: None, effect: Power(1) };
        grant_line_2: instruction(LINE_2) => Grant { scope: All, other: false, allies: false, tribe: Some(Mortal), max_power: None, effect: Control };
    },
    KingswoodPoachers [Continuous] {
        resolutions: instruction(LINE_2) => SearchSpellbook.banish(UpTo(3), Beasts);
    },
    KissersOfWounds [Continuous] {
        resolutions: instruction(TEXT) => Select(Choice {
            heal_instead: Some(2),
            ..selection(Nearby, WoundedMinion, Ward)
        });
    },
    KiteArcher [Continuous] {
        strike: instruction(LINE_2) => StrikePolicy::MayStepAfterRanged;
    },
    LacunaEntity [] {
        prompted_genesis: minion(LINE_2) => MoveWeakerHere {
            adjacent_site: true,
            ignore_regions: true,
            may_strike: false,
        };
    },
    LadyIseult [OnWouldDie] {
        mortality: minion(TEXT).clauses(&[("Replacement/0", book::LadyIseult::TEXT)]) => Mortality::ReturnOtherAllyInstead { diagonal: true };
    },
    LakeAfanc [],
    LandSurveyor [],
    LavaSalamander [DamageModifier, DamagePreventer] {
        prevent: minion(LINE_2) => Unit(ImmuneToFireMagic);
    },
    LegionOfGall [Continuous] {
        resolutions: instruction(LINE_2) => LookAtCollection.banish(Required(3), AnyCard);
    },
    LesserBloodDemon [Program(Genesis, &[LoseLife(2, Controller)])] {
        genesis => minion(book::LesserBloodDemon::TEXT)
        .at(Genesis)
        .perform(&[LoseLife(2, Controller)]);
    },
    Lilith [],
    LocustsOfIllyria [Continuous] {
        turn_choice: minion(LINE_2) => TurnChoiceRuleSpec::EndTurnCopyNearby;
    },
    LordOfDestruction [Registered] {
        unit_response: minion(TEXT).clauses(&[("Triggered/0", book::LordOfDestruction::TEXT)]) => UnitResponse::DestroyStruckSite {
            other_minions: true,
        };
    },
    LordOfFear [Registered] {
        combat: minion(TEXT) => CombatRuleSpec::EnemiesCannotDefendAlone;
    },
    LordOfGreed [Continuous, UnitCantDrop] {
        end_movement: minion(TEXT).clauses(&[("EndOfTurn/1", book::LordOfGreed::LINE_2)]) => EndMovement::TakeArtifact { loose_only: false };
    },
    LordOfLies [Ability] {
        borrowing: minion(TEXT) => FightPair {
            adjacent_only: false,
        };
    },
    LordOfUnland [GrantsPower] {
        combat: minion(LINE_2) => CombatRuleSpec::OtherAlliesInWaterBodyBonus { bonus: 1 };
    },
    LordOfTheVoid [Continuous] {
        end_site_removal: minion(TEXT).clauses(&[(
            "EndOfTurn/0",
            "Voidwalk At the end of your turn, Lord of the Void may banish an adjacent site, unless there's an Avatar there.",
        )]) => EndSiteRemoval::MayBanishAdjacent {
            except_avatar: true,
        };
    },
    LucidDreamers [OnEntry, GrantsKeywords] {
        special_action: minion(TEXT).clauses(&[("Static/0", book::LucidDreamers::LINE_2)]) => SpecialAction::CastMinionsToThisVoid {
            grant_voidwalk: true,
        };
    },
    LugbogCat [Registered] {
        cast_text: instruction(TEXT) => &[WaterSite] as &[CastRule];
    },
    LumberingGiant [CantDefendEver, CantIntercept],
    MageSlayer [Program(Genesis, &[KillUnit])] {
        resolutions: instruction(TEXT) => target(Nearby, SpellcasterMinion, Kill);
    },
    MaidenMotherCrone [Ability, Program(Genesis, &[GainLife(3, Controller)]), Program(Deathrite, &[LoseLife(3, Opponent)])] {
        genesis => minion(book::MaidenMotherCrone::LINE_1)
        .at(Genesis)
        .perform(&[GainLife(3, Controller)]);
        deathrite => minion(book::MaidenMotherCrone::LINE_3)
        .at(Deathrite)
        .perform(&[LoseLife(3, Opponent)]);
        unit_activated: minion(LINE_2) => UnitActivatedSpec { once_per_turn: false, effect: UnitActivatedEffectSpec::PayManaDrawSpell { mana_cost: 3, count: 1 } };
    },
    Malakhim [Program(End, &[UntapUnit(ChosenUnit)])],
    MartyrsOfTomorrow [Continuous] {
        hook_deathrite: minion(TEXT) => Deathrite(WardAlliedMinion);
    },
    MasterNecromancer [] {
        unit_genesis: minion(LINE_2) => UnitGenesisSpec::SummonTokenEachAdjacentSite {
            token: GenesisTokenSpec::Skeleton,
        };
    },
    MasterTracker [Registered] {
        layers: minion(TEXT) => Loss(RealmEnemyStealth);
    },
    MayorOfMilborne [GrantsPower] {
        grant_text: instruction(TEXT) => Grant { scope: Nearby, other: true, allies: false, tribe: Some(Mortal), max_power: None, effect: Power(1) };
    },
    MazeMinotaur [Registered] {
        encounter_rule: minion(TEXT) => ConfineNearbyEnemies;
    },
    Megalurker [Continuous] {
        encounter_rule: minion(TEXT) => PullAdjacentKiller;
    },
    Megamoeba [Registered] {
        body_shape: minion(TEXT).clauses(&[("Static/0", book::Megamoeba::TEXT)]) => BodyShape::Expand {
            void_only: false,
            power_per_location: 1,
        };
    },
    MenOfLeng [Registered] {
        minion_rule: minion(TEXT) => DiscardOnAvatarStrike { count: 1 };
    },
    Mephistopheles [Continuous, Ability] {
        cast_line_1: instruction(LINE_1) => &[ReplaceAvatar] as &[CastRule];
        cast_line_2: instruction(LINE_2) => &[SummonEvil] as &[CastRule];
    },
    Merlin [Continuous, Ability] {
        top_access: minion(TEXT).clauses(&[(
            "Static/0",
            "Spellcaster Any time during your turn, Merlin may look at your next spell and may cast it if it's a magic spell.",
        )]) => TopAccess::ReadOwnMagic {
            include_start: true,
        };
    },
    MesmerDemon [Continuous] {
        resolutions: instruction(TEXT) => target(Adjacent, EnemyMinion, TapAndPull);
    },
    MesterStoorWorm [Continuous, Ability] {
        aim: minion(LINE_2) => Tap.lethal_area(Grid {
            rows: &[&[0, 1, 0], &[1, 1, 1], &[0, 0, 0]],
            origin: (2, 1),
        });
    },
    MidlandArmy [Ability] {
        unit_rule_abilities: minion(LINE_1) => UnitRuleAbilitySpec { once_per_turn: false, effect: UnitRuleAbilityEffectSpec::TapLocationDamage { range: TargetRangeSpec::Steps(3), amount: 4, exclude_self: false, token_per_death: None } };
        unit_rule_deathrites: minion(LINE_2) => UnitRuleDeathriteSpec::SummonTokenEachAdjacent {
            token: DeathriteTokenSpec::FootSoldier,
        };
    },
    MidnightRogue [],
    Mimic [] {
        entry_copy: minion(TEXT) => EntryCopySpec::CarriableArtifact;
    },
    MiracleWorkers [Continuous] {
        minion_trigger: minion(TEXT) => MinionTriggerRuleSpec::GenesisMayReturnMinionDiedThisTurn;
    },
    MonasteryGargoyle [Continuous] {
        resolutions: instruction(TEXT) => OnTurn(StartAndEnd, ChooseFlightOrMonument);
    },
    MonksOfKobalsa [Registered] {
        layers: minion(TEXT) => Unmodifiable;
    },
    MonsterHunter [Program(Genesis, &[KillUnit])] {
        resolutions: instruction(TEXT) => choose(Nearby, Monster, Kill);
    },
    MonstrousLion [CantAttackSites],
    MoonClanWerewolf [Registered] {
        encounter_rule: minion(TEXT) => SacrificeMortalToSummonFromHand;
    },
    MoonsongTalagelum [GrantsPower] {
        layers: minion(LINE_2) => NearbyCopies("Grey Wolves", true);
    },
    MordricDruids [Registered] {
        encounter_rule: minion(TEXT) => MirrorUndefendedLoss;
    },
    MorganaLeFay [] {
        entry_hand_or_control: minion(TEXT).clauses(&[("Genesis/0", book::MorganaLeFay::LINE_2)]) => EntryCommand::PrivateHand { spells: 3 };
    },
    MossTroll [OnEntry] {
        minion_passive: minion(TEXT) => MinionPassiveSpec::LoseStealthOnMove;
    },
    MotherNature [Continuous],
    MountainGiant [Registered] {
        body_shape: minion(TEXT).clauses(&[("Static/0", book::MountainGiant::TEXT)]) => BodyShape::SquareTwoByTwo;
    },
    MoverOfMountains [Ability] {
        turn_choice: minion(LINE_2) => TurnChoiceRuleSpec::SwapNearbyEmptySites;
    },
    MuckLampreys [],
    MuddyPigs [Program(Deathrite, &[GainLife(3, Controller)])] {
        deathrite => minion(book::MuddyPigs::TEXT)
        .at(Deathrite)
        .perform(&[GainLife(3, Controller)]);
    },
    MuiridFomorians [],
    MàzujIfrit [Program(Start, &[LoseLife(2, Controller)])] {
        start => minion(book::MàzujIfrit::LINE_2)
        .at(Start)
        .perform(&[LoseLife(2, Controller)]);
    },
    NellyLongarms [Continuous, Ability] {
        shot_trigger: minion(TEXT) => DragOnHit {
            arrival: MaySubmerge,
        };
    },
    Nightmare [Continuous] {
        resolutions: instruction(TEXT) => OnTurn(End, MayPushEachEnemyHere { allow_void: true });
    },
    Nightwatchmen [] {
        unit_genesis: minion(TEXT) => UnitGenesisSpec::WardHereSite;
    },
    NimbusJinn [Continuous, Ability] {
        unit_activated: minion(LINE_2) => UnitActivatedSpec { once_per_turn: false, effect: UnitActivatedEffectSpec::DiscardSpellDamageRandomOtherHere { damage: 3 } };
    },
    NoisomeTwosome [] {
        unit_rule_deathrites: minion(TEXT) => UnitRuleDeathriteSpec::SummonTokenHere {
            token: DeathriteTokenSpec::Skeleton,
        };
    },
    NommoMonitor [],
    Nosferatu [Program(Deathrite, &[BanishUnit])] {
        resolutions: instruction(LINE_2) => ReturnAtStart { underground: true, banish_on_repeat: true };
    },
    NoviceNecromancer [] {
        unit_genesis: minion(LINE_2) => UnitGenesisSpec::SummonTokenHere {
            token: GenesisTokenSpec::Skeleton,
            count: 1,
        };
    },
    NoxiousCorpse [],
    OgreGoons [],
    OldSaltAnchorman [Registered] {
        movement: minion(TEXT) => MovementRuleSpec::ProtectNearbyEnemyMove;
    },
    OminousOwl [Registered] {
        minion_rule: minion(TEXT) => CastMinionsHere;
    },
    OneShotWizard [Continuous] {
        encounter_rule: minion(TEXT) => ShootOrGainSpellcaster { damage: 1 };
    },
    Ophanim [],
    OrderOfThePaleWorm [Registered] {
        layers: minion(TEXT) => Loss(NearbyWard);
    },
    OrderOfTheSacredOak [Registered] {
        site_defence: minion(TEXT).clauses(&[
            ("Static/0", book::OrderOfTheSacredOak::LINE_2),
        ]) => SiteDefence::PreventEnemyDestruction { diagonal: true };
    },
    OrderOfTheWhiteWing [Registered] {
        summon_modifier: minion(TEXT).clauses(&[("Static/0", book::OrderOfTheWhiteWing::LINE_2)]) => SummonModifier::BanishUnlessHandCast { diagonal: true };
    },
    OrmInfestor [Program(End, &[Damage(1), GainLife(1, Controller)])] {
        site_drain: minion(TEXT) => &[
            Operand::DamageSite(1),
            Operand::GainLife(1, crate::operand::Recipient::Controller),
        ] as &[Operand];
    },
    OrmundHarpooneers [Continuous, Ability] {
        encounter_rule: minion(TEXT) => PullAcrossWater { damage: 1 };
    },
    OutbackStrider [Registered] {
        minion_passive: minion(TEXT) => MinionPassiveSpec::FreeUnoccupiedLandMovement;
    },
    OverbearingBailiff [GrantsPower] {
        layers: minion(TEXT) => Position(BackRowWithoutRoyalty(7));
    },
    PaladinsOfBazia [],
    PalliburrieBats [],
    PanoramaManticore [OnSpellCast, Program(End, &[UntapUnit(ChosenUnit)])] {
        end_turn_policy => (
            "Minion",
            TurnText::line(
                book::PanoramaManticore::LINE_2,
            ),
            EndTurnPolicySpec::UntapIfCastNonFireSpell,
        );
    },
    PeaceOffering [Continuous, OnEntry] {
        change_control: minion(TEXT).clauses(&[("Trigger/0", book::PeaceOffering::LINE_2)]) => ChangeControl::MayGiveToHostForNextTurnTruce {
            other_controller: true,
        };
    },
    PenitentKnight [],
    PeregrineApparition [],
    PetrosianCavalry [],
    PhantasmalShade [Registered] {
        minion_passive: minion(TEXT) => MinionPassiveSpec::DestroyWhenStruck;
    },
    PhantomSteed [Registered] {
        unit_transports: minion(TEXT) => UnitTransportSpec::OneAlliedMinion;
    },
    PhaseAssassin [OnEntry] {
        minion_passive: minion(TEXT) => MinionPassiveSpec::GainStealthOnVoidEntry;
    },
    PiedPiperOfHameln [] {
        grant_text: instruction(TEXT) => Grant { scope: All, other: false, allies: false, tribe: None, max_power: Some(1), effect: Control };
    },
    PigsOfTheSounder [],
    PirateShip [],
    PitVipers [],
    PithImp [Continuous] {
        entry_choice: minion(TEXT).clauses(&[("Genesis/0", book::PithImp::LINE_2)]) => EntryChoice::StealRandomSpellUntilDeparture { opponent: true };
    },
    PlagueRat [],
    PlumedPegasus [],
    PolarBears [Registered] {
        minion_rule: minion(TEXT) => WrapMovement {
            horizontal: false,
            allies_here: false,
        };
    },
    PolarExplorers [Registered] {
        minion_rule: minion(TEXT) => WrapMovement {
            horizontal: false,
            allies_here: true,
        };
    },
    Pookas [] {
        random_event: minion(TEXT).clauses(&[("Deathrite/0", book::Pookas::TEXT)]) => RandomEvent::DeathDiscard { opponent: true };
    },
    PorcupinePufferfish [],
    ProfaneRevenant [GrantsPower] {
        zero_unless_adjacent: instruction(TEXT) => Adjacent::Evil;
    },
    PudgeButcher [Continuous, Ability] {
        shot_trigger: minion(TEXT) => DragOnHit { arrival: MayFight };
    },
    PuppetMaster [] {
        change_control: minion(TEXT).clauses(&[("Genesis/0", book::PuppetMaster::LINE_2)]) => ChangeControl::ControlHereWhilePresent { tapped_only: true };
    },
    PurpleKnight [],
    PutridPresence [Registered] {
        minion_rule: minion(TEXT) => AttackSubsurfaceNearby;
    },
    QuarrelsomeKobolds [Continuous] {
        hook_end_of_turn: minion(TEXT) => HookEndOfTurn::StrikeSelfOrAdjacent;
    },
    QueenGuinevere [Ability] {
        unit_activated: minion(TEXT) => UnitActivatedSpec { once_per_turn: true, effect: UnitActivatedEffectSpec::UntapAlliedMinion };
    },
    QueenOfMidland [Continuous] {
        encounter_rule: minion(TEXT) => MayDrawWhenBehind;
    },
    QuestingBeast [Continuous] {
        hook_end_of_turn: minion(LINE_2) => HookEndOfTurn::MayStep;
    },
    RaalDromedary [],
    RatKing [Continuous] {
        resolutions: instruction(TEXT) => DeployAdjacent {
            top: 6,
            eligible: ordinary_named(&["Rat", "Rats"]),
            also_on_death: true,
        };
    },
    RavenousWerewolf [],
    Rebecks [GrantsKeywords] {
        layers: minion(TEXT) => Charge(NearbyAlliedGiants);
    },
    RecklessSquire [],
    RecurringSpecter [CastFromCemetery, CantDefendEver],
    RedbreastRobin [] {
        end_turn_area => EndTurnAreaDamage {
            card: book::RedbreastRobin::NAME,
            ordinal: 0,
            amount: 1,
            subject: crate::operand::Subject::OtherUnitsHere,
            scenario: "printed_damage::redbreast_robin_hits_other_units_at_its_location_through_shared_prevention",
        };
    },
    RedcapPowries [Program(End, &[KillUnit])] {
        turn_event: minion(TEXT).clauses(&[("EndOfTurn/0", book::RedcapPowries::LINE_2)]) => TurnEvent::EndDieUnlessAttacked {
            unless_fought: false,
        };
    },
    RedmaneHyena [Continuous] {
        minion_trigger: minion(TEXT) => MinionTriggerRuleSpec::GenesisBanishBecomeDemon { count: 3, power_bonus: 2 };
    },
    Regurgitator [Continuous] {
        turn_choice: minion(TEXT) => TurnChoiceRuleSpec::EndTurnEatOrShoot;
    },
    RelentlessCrowd [GrantsPower] {
        unlimited_spells => named(book::RelentlessCrowd::NAME).apply(book::RelentlessCrowd::LINE_1);
        layers: minion(LINE_2) => NearbyCopies("Relentless Crowd", false);
    },
    RenatusTrueblood [Registered] {
        strike: instruction(LINE_2) => StrikePolicy::HealControllerByDealtDamage;
    },
    ReturnedKing [GrantsPower] {
        grant_line_1: instruction(LINE_1) => Grant { scope: All, other: true, allies: false, tribe: Some(Undead), max_power: None, effect: Power(1) };
        grant_line_2: instruction(LINE_2) => Grant { scope: All, other: false, allies: false, tribe: Some(Undead), max_power: None, effect: Control };
    },
    ReveredRevenant [GrantsPower] {
        zero_unless_adjacent: instruction(TEXT) => Adjacent::Ward;
    },
    RhittaGawrOfSnowdonia [Registered] {
        unit_trait: minion(TEXT).clauses(&[("Static/0", book::RhittaGawrOfSnowdonia::TEXT)]) => UnitTrait::PreventMinionUntap {
            exclude_source: true,
        };
    },
    RibbleBoggart [Continuous] {
        random_event: minion(TEXT).clauses(&[("StartTrigger/0", book::RibbleBoggart::TEXT)]) => RandomEvent::StartMutation {
            airborne: true,
            ranged: true,
            lethal: true,
            power: 3,
        };
    },
    RiddleSphinx [Continuous] {
        resolutions: instruction(LINE_2) => Order(&[MayBottom, OpponentMayExchange, Draw(1)]);
    },
    RimlandNomads [DamageModifier, DamagePreventer] {
        prevent: minion(LINE_2) => Unit(ImmuneToDeserts);
    },
    RoamingMonster [Registered] {
        minion_passive: minion(TEXT) => MinionPassiveSpec::SummonToAnySite;
    },
    RootSpider [Registered] {
        layers: minion(LINE_2) => DisableAboveWhenBurrowed;
    },
    RowdyBoys [Registered] {
        minion_passive: minion(TEXT) => MinionPassiveSpec::UntapAfterStrikingUndead;
    },
    RoyalBodyguard [Registered] {
        redirections: minion(TEXT) => Redirect {protected:Protected::AvatarOrRoyalty,reach:Reach::Nearby,optional:true};
    },
    RulerOfThul [GrantsPower],
    SacredScarabs [] {
        hook_deathrite: minion(LINE_2) => Deathrite(DamageUnitsHere { amount: 3 });
    },
    SacredStag [Continuous] {
        hook_deathrite: minion(LINE_2) => Deathrite(WardHereSite);
    },
    SaintOfRedemption [Registered] {
        layers: minion(LINE_2) => RemoveEvil;
    },
    SalmonOfKnowledge [Continuous] {
        random_event: minion(TEXT).clauses(&[("Ability/0", book::SalmonOfKnowledge::LINE_2)]) => RandomEvent::TapOtherHereD20 {
            minimum: 14,
            draw: 3,
        };
    },
    SandWorm [],
    SaracenRaiders [Registered] {
        minion_passive: minion(TEXT) => MinionPassiveSpec::CastAnySiteWithoutEnemies;
    },
    SaracenScout [Registered] {
        minion_passive: minion(TEXT) => MinionPassiveSpec::CastAnySiteWithoutEnemies;
    },
    Sawbones [Registered] {
        minion_passive: minion(TEXT) => MinionPassiveSpec::HealNearbyAlliesSurvivingDamage;
    },
    ScavengingFiend [Continuous] {
        encounter_rule: minion(TEXT) => ConjureBrokenArtifact;
    },
    ScentHounds [Registered] {
        layers: minion(TEXT) => Loss(NearbyEnemyStealth);
    },
    ScourgeZombies [Continuous] {
        resolutions: instruction(TEXT) => RiseOnAllyDeath { mortal_only: true, land_only: true, tapped: true };
    },
    Screamer [Continuous] {
        minion_entry: minion(TEXT) => MinionEntryRuleSpec::GenesisTapAdjacentEnemyStepAway;
    },
    SeaRaider [Registered] {
        plunder_rule: minion(TEXT).clauses(&[
            (
                "Kill/0",
                "Whenever Sea Raider attacks and kills an enemy, its controller discards their topmost spell.",
            ),
            (
                "Kill/1",
                "You may cast that spell once this turn, ignoring threshold.",
            ),
        ]) => PlunderRule::OnEnemyAttackKill { spells: 1 };
    },
    SeaSerpent [],
    SeaWitch [],
    SearchParty [GrantsPower] {
        layers: minion(TEXT) => BuriedCopies("Search Party");
    },
    SeasonedSellsword [Continuous] {
        change_control: minion(TEXT).clauses(&[("Static/0", book::SeasonedSellsword::TEXT)]) => ChangeControl::AvatarDiscardToControl { diagonal: true };
    },
    SedgeCrabs [Registered] {
        minion_passive: minion(TEXT) => MinionPassiveSpec::RestrictSelf(Direction::Horizontal);
    },
    SeelieCourt [] {
        start_turn_policy => (
            "Minion",
            TurnText::line(
                book::SeelieCourt::TEXT,
            ),
            StartTurnPolicySpec::EachPlayerDrawPerFaerie,
        );
    },
    SeirawanHydra [Registered] {
        mortality: minion(TEXT).clauses(&[("Static/0", book::SeirawanHydra::TEXT)]) => Mortality::HealSurvivingDamage { fully: true };
    },
    SelfsameSimulacrum [Continuous] {
        entry_copy: minion(TEXT) => EntryCopySpec::NearbyMinion;
    },
    Seraphim [Continuous] {
        resolutions: instruction(LINE_2) => OnTurn(
            End,
            MayTransferWard {
                reach: Nearby,
                include_sites: true,
            },
        );
    },
    SeravaTownsfolk [],
    SewerRats [Registered] {
        cast_line_1: instruction(LINE_1) => &[UnderAnySite] as &[CastRule];
    },
    ShackledDemon [] {
        zone_plan: minion(TEXT) => BindUntilSpellcaster { on_entry: true };
    },
    ShamelessSquire [] {
        minion_entry: minion(LINE_2) => MinionEntryRuleSpec::GenesisTapNearbyEnemyDropAll;
    },
    Shellycoat [Registered] {
        prevent: minion(LINE_2) => Unit(Reduce(1));
    },
    SherwoodHuntress [],
    ShieldMaidens [Registered] {
        prevent: minion(TEXT) => Unit(ReduceNearbyAllied(1));
    },
    Shoggoth [],
    SiegeGiant [Continuous, Ability] {
        encounter_rule: minion(TEXT) => ThrowWeakerAllyOnce;
    },
    SilverValkyries [],
    Sinterfee [] {
        minion_entry: minion(TEXT) => MinionEntryRuleSpec::GenesisSilenceAdjacentSite;
    },
    SirAgravaine [Registered] {
        encounter_rule: minion(TEXT) => StrikeAfterAdjacentAttack;
    },
    SirBalin [Registered] {
        encounter_rule: minion(TEXT) => DestroySiteAndBurrowOnAvatarStrike;
    },
    SirBedivere [] {
        turn_event: minion(TEXT).clauses(&[("StartOfTurn/0", book::SirBedivere::TEXT)]) => TurnEvent::StartDrawIfEquipped { cards: 1 };
    },
    SirBorsTheYounger [Registered] {
        layers: minion(LINE_2) => Loss(RealmEnemyStealth);
    },
    SirGaheris [],
    SirGalahad [DamageModifier, DamagePreventer] {
        prevent: minion(LINE_2) => Unit(NearbyAlliesImmuneToUnits { source: Tribes, faeries_only: false });
        strike: instruction(LINE_1) => StrikePolicy::HealControllerByDealtDamage;
    },
    SirGareth [Continuous] {
        minion_trigger: minion(TEXT) => MinionTriggerRuleSpec::RevealTransformAlliedMortal;
    },
    SirGawain [DamageModifier] {
        redirections => minion("Sir Gawain takes damage for other adjacent allies.")
        .apply(Redirect {protected:Protected::Ally,reach:Reach::Adjacent,optional:false});
    },
    SirIronside [GrantsPower] {
        minion_passive: minion(TEXT) => MinionPassiveSpec::OpponentTurnPowerBonus { bonus: 3 };
    },
    SirKay [Registered] {
        strike: instruction(TEXT) => StrikePolicy::UntapAgainstWeaker;
    },
    SirLamorak [] {
        hook_deathrite: minion(TEXT) => Deathrite(StrikeEachNearbyEnemy);
    },
    SirLancelot [Registered] {
        minion_passive: minion(TEXT) => MinionPassiveSpec::UntapOnFirstFightEachTurn;
    },
    SirMordred [Continuous] {
        hook_deathrite: minion(TEXT) => GenesisAndDeathrite(KillAdjacentEnemyMinion);
    },
    SirMorien [] {
        minion_passive: minion(TEXT) => MinionPassiveSpec::GenesisSummonAndBlockProjectiles;
        unit_genesis: minion(LINE_1) => UnitGenesisSpec::SummonTokenHere {
            token: GenesisTokenSpec::FootSoldier,
            count: 2,
        };
    },
    SirPelleas [Registered] {
        minion_passive: minion(TEXT) => MinionPassiveSpec::FreeWaterMovement;
    },
    SirPellinore [Continuous] {
        encounter_rule: minion(TEXT) => DrawOnStrongestKill;
    },
    SirPerceval [Continuous, OnEntry] {
        encounter_rule: minion(TEXT) => QuestSite {
            opponent_chooses: true,
        };
    },
    SirPriamus [Registered] {
        prevent: minion(LINE_2) => ProtectAlliesFromLethal;
    },
    SirTomThumb [Program(Deathrite, &[BounceUnit])] {
        carried_by_beast => ("Minion", book::SirTomThumb::LINE_1);
        hook_deathrite: minion(LINE_2) => Deathrite(ReturnSelfToHand);
    },
    SirTristan [Ability] {
        unit_activated: minion(TEXT) => UnitActivatedSpec { once_per_turn: true, effect: UnitActivatedEffectSpec::TapNearbyEnemySkipUntap };
    },
    SirYvain [GrantsPower] {
        encounter_rule: minion(TEXT) => BeastCompanion { adjacent_power: 2 };
    },
    SirianTemplar [DamageModifier, DamagePreventer] {
        prevent: minion(TEXT) => Unit(ImmuneToUnits(Tribes));
    },
    SiroccoScorpions [],
    SisterStefánia [Registered] {
        minion_rule: minion(TEXT) => SilenceOtherMinions { nearby: true };
    },
    SistersOfAvalon [Continuous] {
        minion_entry: minion(LINE_2) => MinionEntryRuleSpec::GenesisDiscardSpellDrawSpell;
    },
    SistersOfSilence [Registered] {
        layers: minion(TEXT) => SilenceOthersByTimestamp;
    },
    Skeleton [CantDefend],
    SkeletonMage [Continuous] {
        entry_choice: minion(TEXT).clauses(&[(
            "Genesis/0",
            "Spellcaster Genesis → May cast an Ordinary magic from a cemetery, banishing it afterward.",
        )]) => EntryChoice::CastOrdinaryMagicAndBanish {
            either_cemetery: true,
        };
    },
    SkirmishersOfMu [Continuous, OnEntry] {
        interaction: minion(TEXT).clauses(&[(
            "Static/0",
            "Ranged During basic movement, Skirmishers of Mu may perform a ranged strike from any location along their path.",
        )]) => Interaction::RangedDuringBasicMove {
            include_origin: true,
        };
    },
    SkyBaron [Registered] {
        layers: minion(LINE_2) => GroundOthers;
    },
    SlimyMutants [Continuous] {
        minion_entry: minion(LINE_2) => MinionEntryRuleSpec::TransformAllyWithSubmerge { mana_cost: 3 };
    },
    SlingPixies [DamageModifier, DamagePreventer] {
        prevent: minion(LINE_2) => Unit(ImmuneToUnits(PowerAtLeast(4)));
    },
    Slobbermaw [Continuous] {
        minion_entry: minion(TEXT) => MinionEntryRuleSpec::GenesisSacrificeMinionOrDamage { damage: 4 };
    },
    SlumberingGiantess [] {
        unit_genesis: minion(TEXT) => UnitGenesisSpec::FallAsleep;
    },
    SlyFox [],
    Snallygaster [],
    SneakThief [Continuous, Ability] {
        encounter_rule: minion(TEXT) => StealWithoutBreakingStealth;
    },
    SnowLeopard [],
    Spearmarshal [Ability] {
        unit_activated: minion(TEXT) => UnitActivatedSpec { once_per_turn: true, effect: UnitActivatedEffectSpec::AcquireLanceToken };
    },
    SpectralStalker [],
    SpireLich [GrantsPower] {
        layers: minion(TEXT) => Position(AtopTower(2));
    },
    Squeakers [],
    SquirmingMass [Registered] {
        minion_rule: minion(TEXT) => GainDeadMinionPower;
    },
    Stagecoach [Registered] {
        unit_transports: minion(TEXT) => UnitTransportSpec::AnyMinions;
    },
    Stargazer [] {
        genesis_counted_draw => GenesisCountedDraw {
            kind: "Minion",
            instruction: book::Stargazer::TEXT,
            rule: crate::operand::Draw::SpellPerVoidMinion,
        };
    },
    StaticServant [] {
        unit_genesis: minion(TEXT) => UnitGenesisSpec::DamageOtherUnits {
            area: UnitAreaSpec::Here,
            amount: 1,
        };
    },
    StitchedAbomination [Continuous] {
        entry_choice: minion(TEXT).clauses(&[("Genesis/0", book::StitchedAbomination::TEXT)]) => EntryChoice::StitchFromOneCemetery { limit: 3 };
    },
    StoneGazeGorgons [Registered] {
        minion_passive: minion(TEXT) => MinionPassiveSpec::DisableAdjacentRestingMinions;
    },
    Sturmgeist [Continuous, OnSpellCast] {
        cast_reaction: minion(TEXT).clauses(&[("SpellCast/0", book::Sturmgeist::LINE_2)]) => CastReaction::EnemyMagicApproachStrike {
            diagonal_strike: false,
        };
    },
    StygianArchers [Registered] {
        minion_entry: minion(LINE_2) => MinionEntryRuleSpec::SummonSkeletonOnKill;
    },
    SugarplumPixies [Continuous] {
        hook_end_of_turn: minion(LINE_2) => HookEndOfTurn::UntapOtherAlly { scope: EndTurnScope::Nearby };
    },
    SurvivorsOfSerava [],
    SwampBuffalo [],
    SwanMaidens [],
    SwindlerTroupe [] {
        entry_choice: minion(TEXT).clauses(&[("Genesis/0", book::SwindlerTroupe::TEXT)]) => EntryChoice::StealthNearbyAlly {
            optional: false,
            other_only: true,
        };
    },
    SwivenScout [] {
        encounter_rule: minion(TEXT) => RevealHandInMovementRange;
    },
    TalamhDreig [GrantsPower, Immovable] {
        layers: minion(LINE_2) => Terrain(AdjacentSites);
    },
    Tawny [CantDefendEver],
    TaxCollector [] {
        minion_entry: minion(TEXT) => MinionEntryRuleSpec::GenesisTaxOpponentSpells { amount: 1 };
    },
    TenTonneSlug [],
    ThanklessSquire [],
    TheDoomOfDilmun [OnWouldDie] {
        layers: minion(TEXT) => Unmodifiable;
        minion_passive: minion(TEXT) => MinionPassiveSpec::ImmuneToBanishDestroyModify;
    },
    TheFaerieQueene [DamageModifier, DamagePreventer] {
        prevent: minion(LINE_2) => Unit(NearbyAlliesImmuneToUnits { source: PowerAtLeast(4), faeries_only: true });
    },
    TheGreenKnight [Continuous] {
        minion_trigger: minion(LINE_1) => MinionTriggerRuleSpec::CompelEnemyAttack;
        minion_deathrite: minion(TEXT) => MinionDeathriteSpec::DeathriteStrikeNearbyEnemy;
    },
    TheHexhamHaunts [CastFromCemetery, SummonUnderground],
    TheInquisition [Continuous] {
        reveal_genesis: minion(TEXT).clauses(&[("Genesis/0", book::TheInquisition::LINE_2)]) => RevealGenesis::RevealOpponentHand { may_banish: true };
        summon_when_seen: minion(TEXT).clauses(&[("Trigger/0", book::TheInquisition::LINE_1)]) => SightTrigger::OpponentSees {
            hand: true,
            book: true,
        };
    },
    TheLadyOfTheLake [Continuous] {
        encounter_rule: minion(TEXT) => RaiseMortalOrArtifactThenShuffleSelf;
    },
    TheNinthLegion [Program(Deathrite, &[BounceUnit])] {
        cast_line_1: instruction(LINE_1) => &[Corner] as &[CastRule];
    },
    TheWildHunt [GrantsKeywords] {
        layers: minion(LINE_2) => Charge(OtherNearbySpiritsAndFaeries);
    },
    ThievingMagpie [StealsCarried] {
        equipment_permission: minion(TEXT).clauses(&[("Static/0", book::ThievingMagpie::LINE_2)]) => EquipmentPermission::PickUpCarried { maximum_cost: 1 };
    },
    ThingInTheIce [MagicProtected] {
        encounter_rule: minion(TEXT) => Frozen { turns: 3 };
    },
    ThoseWhoLinger [] {
        resolutions: instruction(TEXT) => FromCollectionOnDeath { summon: Summoned::Ghoul, death_token: Summoned::Skeleton };
    },
    ThunderingGiant [Continuous, Ability] {
        unit_activated: minion(LINE_2) => UnitActivatedSpec { once_per_turn: true, effect: UnitActivatedEffectSpec::TeleportNearbyAndTapOthers };
    },
    TideNaiads [OnEntry] {
        minion_passive: minion(TEXT) => MinionPassiveSpec::FloodOccupiedSite;
    },
    ToothFaeries [Continuous] {
        start_turn_policy => (
            "Minion",
            TurnText::line(book::ToothFaeries::LINE_2),
            StartTurnPolicySpec::TapNearbyEnemy,
        );
    },
    TownPriest [Program(Genesis, &[BounceUnit])] {
        minion_entry: minion(TEXT) => MinionEntryRuleSpec::GenesisBounceAdjacentEvilMinion;
    },
    TragedyWorrywart [DamageModifier, DamagePreventer] {
        prevent: minion(TEXT) => Unit(NearbyImmuneToMagic);
    },
    TringhConstrictor [Continuous, Ability] {
        interaction: minion(TEXT).clauses(&[("Activated/0", book::TringhConstrictor::TEXT)]) => Interaction::ConstrictUntilUntapKill { may_step: true };
    },
    TuftedTurtles [DamageModifier, DamagePreventer] {
        prevent: minion(TEXT) => Unit(PreventFirstDamageEachTurn);
    },
    TvinnaxBerserker [Registered] {
        minion_entry: minion(LINE_2) => MinionEntryRuleSpec::UntapOnAttackKill;
        minion_trigger: minion(LINE_1) => MinionTriggerRuleSpec::MustAttackUnit;
    },
    UltimateHorror [Continuous] {
        encounter_rule: minion(TEXT) => RaiseNearbyVoidwalkers;
    },
    Undesirables [Registered] {
        minion_rule: minion(TEXT) => BlockAlliedEntry;
    },
    UnlandAngler [Continuous] {
        resolutions: instruction(LINE_2) => OnTurn(
            Start,
            PullAdjacentEnemies {
                require_submerged: true,
            },
        );
    },
    UnlandEel [Continuous, OnEntry] {
        movement: minion(LINE_2) => MovementRuleSpec::DragOnSubmerge;
    },
    UnseelieCourt [Continuous] {
        start_turn_policy => (
            "Minion",
            TurnText::line(
                book::UnseelieCourt::TEXT,
            ),
            StartTurnPolicySpec::EachPlayerDiscardPerFaerie,
        );
    },
    VampireBats [Registered] {
        strike: instruction(LINE_2) => StrikePolicy::HealControllerByDealtDamage;
    },
    VandalImp [Continuous] {
        genesis: minion(TEXT) => &Operand::DestroyRandomArtifact;
    },
    VanguardKnights [GrantsPower] {
        layers: minion(TEXT) => Position(FurthestForward(2));
    },
    VaristusTheEvictor [OnEntry] {
        minion_passive: minion(TEXT) => MinionPassiveSpec::KillEnemiesOnVoidEntry;
    },
    VatnDraconis [Continuous] {
        hook_end_of_turn: minion(LINE_2) => HookEndOfTurn::MaySubmerge { scope: EndTurnScope::Here };
    },
    VengefulHeir [Continuous] {
        payments: minion(TEXT).clauses(&[
            (
                "Cast/1",
                "If you do, Vengeful Heir is summoned as a copy of that minion.",
            ),
            (
                "Cast/0",
                "As an additional cost to cast this, you may banish a dead Knight, Sir, or Dame.",
            ),
        ]) => Offer {
            zones: &[EitherCemetery],
            select: KnightSirOrDame,
            fate: Banish,
            less: 0,
            limit: 1,
            copy: true,
        };
    },
    VerdantKnight [],
    VesperSwarm [Continuous, Ability] {
        unit_activated: minion(LINE_2) => UnitActivatedSpec { once_per_turn: true, effect: UnitActivatedEffectSpec::FlyToWoundedMinion };
    },
    Vikings [Ability] {
        unit_rule_abilities: minion(TEXT) => UnitRuleAbilitySpec { once_per_turn: false, effect: UnitRuleAbilityEffectSpec::TapLocationDamage { range: TargetRangeSpec::Adjacent, amount: 2, exclude_self: false, token_per_death: None } };
    },
    VileImp [Program(Genesis, &[Damage(2)])] {
        minion_trigger: minion(TEXT) => MinionTriggerRuleSpec::GenesisMayDamageAdjacent { damage: 2 };
    },
    VirginInPrayer [] {
        prompted_genesis: minion(TEXT) => Select {
            reach: Anywhere,
            select: Choose(AlliedMinion),
            optional: false,
            outcome: Ward,
        };
    },
    VivienTheEnchantress [Continuous, OnSpellCast] {
        borrowing: minion(TEXT) => PrintedInRealm {
            avatars: true,
            spellcasters: true,
        };
    },
    VrilRevenant [Ability] {
        unit_activated: minion(LINE_2) => UnitActivatedSpec { once_per_turn: false, effect: UnitActivatedEffectSpec::PayManaGainTempPower { mana_cost: 1, bonus: 1 } };
    },
    WarHorse [Registered],
    WayfaringPilgrim [Continuous, OnEntry] {
        minion_passive: minion(TEXT) => MinionPassiveSpec::DrawOnFirstCornerEntry;
    },
    WeatheredTrunks [Registered] {
        minion_passive: minion(TEXT) => MinionPassiveSpec::CastAlliedSiteWithEnemy;
    },
    WeightlessSquire [],
    WhiteHart [Registered] {
        minion_rule: minion(TEXT) => PreventNearbyAttacks {
            minions: true,
            locations: true,
        };
    },
    WhiteKnight [Registered] {
        minion_passive: minion(TEXT) => MinionPassiveSpec::LifeCompareCastDiscount { discount: 2, more_life: false };
    },
    WickedWitch [GrantsPower] {
        grant_line_2: instruction(LINE_2) => Grant { scope: Nearby, other: true, allies: false, tribe: None, max_power: None, effect: Power(-2) };
    },
    WildBoars [],
    WildFanatic [],
    WillingTribute [Ability] {
        unit_activated: minion(TEXT) => UnitActivatedSpec { once_per_turn: false, effect: UnitActivatedEffectSpec::SacrificeUntapAdjacentEvilAlly };
    },
    WillsOTheWisp [Continuous] {
        battle_rule: minion(TEXT) => TeleportWhenAttackedNearby;
    },
    WindSylph [Continuous, OnSpellCast] {
        resolutions: instruction(LINE_2) => MayPushHereAfterMagic { include_caster: true, allow_void: false };
    },
    WinterNymph [Registered] {
        minion_entry: minion(LINE_2) => MinionEntryRuleSpec::TapNearbySummon;
    },
    WitherwingHero [Continuous] {
        resolutions: instruction(LINE_2) => MayReturnAttackedAllyHere { weaker_only: true, other: true };
    },
    Wolpertinger [GrantsPower] {
        minion_passive: minion(TEXT) => MinionPassiveSpec::PowerPerDeadBeast { per_beast: 1 };
    },
    WraetannisTitan [] {
        unit_genesis: minion(TEXT) => UnitGenesisSpec::StrikeEachEnemyHere;
    },
    Wyvern [],
    XeraphineKonrul [Continuous] {
        minion_trigger: minion(LINE_2) => MinionTriggerRuleSpec::EndTurnBanishTwoReturnOneFromThree;
    },
    YellowKnight [],
    YogSothoth [] {
        permanent_rule: minion(TEXT) => OccupyAll {
            minimum_voids: 5,
            ignore_sites: true,
        };
    },
    YokaiKappas [Continuous, Ability] {
        unit_activated: minion(TEXT) => UnitActivatedSpec { once_per_turn: true, effect: UnitActivatedEffectSpec::DiscardWaterSiteUntapSelf };
    },
    YoungMasterDamion [OnWouldDie] {
        minion_entry: minion(TEXT) => MinionEntryRuleSpec::GenesisSummonUndyingGhouls { count: 2 };
    },
    YourkeCrossbowmen [DamageModifier, DamagePreventer] {
        prevent: minion(LINE_2) => Unit(ImmuneToUnits(RangedStrike));
    },
    ZephyranneAirship [Registered] {
        unit_transports: minion(TEXT) => UnitTransportSpec::AlliedMinions;
    },
    ZeppelinOfZealots [Registered] {
        minion_passive: minion(TEXT) => MinionPassiveSpec::AirborneWhileWarded;
    },
    ZombieBruiser [Registered] {
        minion_condition: minion(TEXT) => MinionConditionSpec::SacrificeSkeletonToSummonFromCemetery { mana_cost: 4, use_skeleton_region: true };
    },
    ZombieHorde [CantDefend],
    ÄlvalinneDryads [Registered] {
        mana: minion(TEXT) => Income::Controller(1);
    },
    TheWhiteDeath [Registered] {
        conditional_keywords => instruction(book::TheWhiteDeath::LINE_2)
        .when(Condition::Stealthed)
        .grant(Keyword::Lethal);
    },
    AriaWraith [Ability] {
        unit_activated: minion(LINE_2) => UnitActivatedSpec { once_per_turn: false, effect: UnitActivatedEffectSpec::BreakStealthDestroyNearby { artifacts: true, disabled_minions: true } };
    },
    LavaElemental [Program(Genesis, &[Damage(2)])] {
        resolutions: instruction(LINE_2) => target(Adjacent, AnyUnit, Damage(2));
    },
    FrostElemental [] {
        prompted_genesis: minion(LINE_2) => Select {
            reach: Adjacent,
            select: Target(AnyUnit),
            optional: false,
            outcome: Disable,
        };
    },
    LoneWolf [Registered] {
        cast_line_2: instruction(LINE_2) => &[WithoutNearbyAllies] as &[CastRule];
    },
    NamiraCheetah [],
    SouthpawDyrodor [Ability] {
        unit_activated: minion(TEXT) => UnitActivatedSpec {
            once_per_turn: false,
            effect: UnitActivatedEffectSpec::TapFacingGrid {
                grid: Grid {
                    rows: &[&[3, 2, 1], &[4, 0, 0]],
                    origin: (1, 1),
                },
            },
        };
    },
    PassPlugSerpent [Continuous, OnEntry] {
        special_action: minion(TEXT).clauses(&[("Trigger/0", book::PassPlugSerpent::LINE_2)]) => SpecialAction::MayUnburrowOnEnemyEntry { allied_site: true };
    },
    SnapjawRaptor [],
    FlatRealmSociety [Registered] {
        edge_rule: minion(TEXT).clauses(&[("Static/1", book::FlatRealmSociety::LINE_2)]) => EdgeRule::Forbid {
            crossing: true,
            shifting: true,
        };
    },
    StiffPitchWitch [Continuous, Ability] {
        unit_activated: minion(TEXT) => UnitActivatedSpec { once_per_turn: false, effect: UnitActivatedEffectSpec::TapBanishDeadMinionDamageLocation { range: 3, damage: 2 } };
    },
    EmberleafDryad [Continuous] {
        genesis_zone: minion(TEXT) => GenesisZoneRuleSpec::GenesisPlayTopSiteToAdjacentRubble;
    },
    ArcticFox [Continuous] {
        entry_constraint: minion(LINE_1) => ImmuneToDisable;
        special_action: minion(TEXT).clauses(&[("Activated/0", book::ArcticFox::LINE_2)]) => SpecialAction::BanishFromCemeteryForStealthAndDisableImmunity { mana: 1 };
    },
    AYetiSoShy [Registered] {
        entry_constraint: minion(TEXT) => Outerbound;
    },
    Bearserker [Continuous] {
        special_action: minion(TEXT).clauses(&[("Activated/0", book::Bearserker::TEXT)]) => SpecialAction::TransformMortalOrBearFromHand {
            water: 2,
            untap: true,
        };
    },
    DustDevil [DamageModifier, DamagePreventer] {
        combat: minion(LINE_2) => CombatRuleSpec::NoDamageWhileAttacking;
    },
    FlametongueNewt [Continuous, Ability] {
        aim: minion(TEXT) => OncePerTurn.projectile(1);
    },
    FullTiltGoliaths [] {
        unit_genesis: minion(LINE_2) => UnitGenesisSpec::CoverNearbySitesWithSilencingSnow;
    },
    GnarledLaborers [Registered] {
        minion_rule: minion(TEXT) => UntapOnFirstDamage;
    },
    Hailstriker [] {
        prompted_genesis: minion(LINE_2) => AdjacentArea {
            damage: 1,
            disable: true,
        };
    },
    HibernalLegion [] {
        turn_choice: minion(TEXT) => TurnChoiceRuleSpec::EndTurnFreezeHere;
    },
    HighgateGuide [Registered] {
        minion_rule: minion(TEXT) => ProtectAlliesFromSites { nearby: true };
    },
    Jormungand [Registered] {
        layers: minion(TEXT) => Unmodifiable;
        body_shape: minion(TEXT).companion() => BodyShape::OuterRing;
    },
    JussiPuffins [Registered] {
        minion_rule: minion(TEXT) => WrapMovement {
            horizontal: true,
            allies_here: false,
        };
    },
    KingKrakalak [Program(Genesis, &[DestroySite])] {
        burst: minion(TEXT).clauses(&[("Genesis/0", book::KingKrakalak::TEXT)]) => Burst::SacrificeSiteOnEntry {
            grid: Grid {
                rows: &[&[3, 3, 3], &[3, 5, 3], &[3, 3, 3]],
                origin: (1, 1),
            },
        };
    },
    Myrmidons [GrantsPower] {
        layers: minion(LINE_2) => Terrain(SpanOfLand);
    },
    Nanurluk [Registered] {
        conditional_keywords => instruction(book::Nanurluk::TEXT)
        .when(Condition::BearOrSiteInCemetery)
        .grant(Keyword::Charge);
    },
    ReedCordMeasurer [Continuous] {
        genesis_zone: minion(TEXT) => GenesisZoneRuleSpec::GenesisPlayOrDrawSite;
    },
    Runeling [] {
        turn_choice: minion(LINE_2) => TurnChoiceRuleSpec::GenesisDrawPrivateSpell;
    },
    SissiMarksmen [Registered] {
        minion_rule: minion(TEXT) => WrapVerticalShots;
    },
    SlagSlug [OnEntry] {
        minion_rule: minion(TEXT) => DamageOnDeparture { amount: 2 };
    },
    StompingMammoth [Registered] {
        minion_passive: minion(TEXT) => MinionPassiveSpec::AttackExcessDamageToSite;
    },
    SunspearTribe [Continuous, Ability] {
        aim: minion(TEXT) => OncePerGame.projectile(1);
    },
    SwealandLongship [Continuous, Ability] {
        unit_rule_abilities: minion(TEXT) => UnitRuleAbilitySpec { once_per_turn: true, effect: UnitRuleAbilityEffectSpec::MoveToAdjacentWaterSite };
    },
    TusslinTrolls [Continuous] {
        minion_entry: minion(TEXT) => MinionEntryRuleSpec::EndTurnStrikeAdjacent;
    },
    KrampusCrew [] {
        payments: minion(TEXT).clauses(&[
            (
                "Cast/0",
                "You may sacrifice treasures, to lighten their due.",
            ),
            ("Cast/1", "Save two mana for each, Why not give up a few?"),
        ]) => Offer {
            zones: &[Artifacts],
            select: CarriedTreasure,
            fate: Sacrifice,
            less: 2,
            limit: 4,
            copy: false,
        };
    },
    LootGoblin [] {
        permanent_rule: minion(TEXT) => OpponentStepsLeavingTreasure { steps: 5 };
    },
    Pirates [Continuous] {
        permanent_rule: minion(TEXT) => ConjureTreasureOnEnemySite;
    },
    Sindbad [] {
        permanent_rule: minion(TEXT) => TreasureOnResummon {
            count: 5,
            escape_on_death: true,
        };
    },
    FootSoldier [],
    Spirit [],
}
