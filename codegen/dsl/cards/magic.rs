use super::*;

printings! { Magic;
    AbyssalAssault [Continuous] {
        allocations: instruction(TEXT) => DividePower {
            allied: Monster,
            per_point: 1,
        };
    },
    Accusation [Continuous] {
        zone_plan: magic(TEXT) => RevealAndBanish {
            caster_chooses_if_evil: true,
        };
    },
    AllMortalsGone [] {
        magic: instruction(TEXT).untargeted() => KillAllMinionsByType { tribe: Mortal };
    },
    ApplyAlkahest [Target(Domain::Site)] {
        magic: instruction(TEXT).target(Target::NearbySite) => DestroyAllAtTargetSite;
    },
    ArcLightning [Target(Domain::Unit), Program(Cast, &[Damage(4)])] {
        casts: magic(TEXT) => Cast::Damage(4, Target::NearbyUnit, false);
    },
    ArcaneBarrage [Continuous] {
        shot_rule: magic(TEXT) => Volley {
            count: None,
            damage: 1,
            range: None,
            redirect: false,
            banish_recast: false,
        };
    },
    Armageddon [] {
        magic: instruction(TEXT).untargeted() => DestroyEverything;
    },
    AssortedAnimals [Continuous] {
        search: magic(TEXT) => SearchRuleSpec::DistinctBeastsUpToCostX;
    },
    AttackByNight [] {
        targeted: instruction(TEXT).target(Target::None)
        .cast_by(Normal) => DisarmEnemies { strike_first: true };
    },
    Backstab [] {
        sequence => spell! { Backstab {
            let (mover, victim) = target_minion_and_tapped_minion();
            mover.approach(victim);
            mover.strike_if_together(victim);
        }};
    },
    BallLightning [Continuous] {
        shot_rule: magic(TEXT) => Bounce { damage: [4, 2, 1] };
    },
    Baptize [Target(Domain::Site)] {
        magic: instruction(TEXT).target(Target::WaterSite) => WardAlliesAtTargetSite;
    },
    Begone [Program(Cast, &[BanishUnit])] {
        cast => magic(book::Begone::TEXT)
        .at(Cast)
        .perform(&[BanishUnit]);
        target_overrides: magic(TEXT) => Target::EvilMinion;
    },
    Betrayal [] {
        targeted: instruction(TEXT).target(Target::EnemyMinion)
        .cast_by(Normal) => ControlThisTurn { untap: true };
    },
    BindEvil [] {
        zone_plan: magic(TEXT) => BindUntilSpellcaster { on_entry: false };
    },
    BlackMass [Continuous] {
        zone_plan: magic(TEXT) => DrawDistinctEvilMinions { top: 7, up_to: 3 };
    },
    Blasphemy [Continuous] {
        targeted: instruction(TEXT).target(Target::None)
        .cast_by(Normal) => MinionsDamageSites {
            amount: 1,
            skip_untap: true,
        };
    },
    Blaze [Target(Domain::Unit)] {
        travel: magic(TEXT).clauses(&[
            ("Cast/0", "This turn, give an ally Movement +2,"),
            ("Cast/1", "it can't be intercepted,"),
            (
                "Cast/3",
                "When it stops, each unit along the trail takes 2 damage.",
            ),
            (
                "Cast/2",
                "and it leaves a trail of fire at departed locations.",
            ),
        ]) => Travel::TrailThisTurn {
            movement: 2,
            prevent_interception: true,
            damage: 2,
        };
    },
    BlazeOfGlory [Continuous, Target(Domain::Unit)] {
        special_action: magic(TEXT).clauses(&[
            (
                "Cast/0",
                "An ally fights each enemy near it, one at a time.",
            ),
            ("Cast/1", "It doesn't die until it's done."),
        ]) => SpecialAction::Fight {
            each_nearby: true,
            defer_death: true,
        };
    },
    Bless [Continuous] {
        targeted: instruction(TEXT).target(Target::Bless)
        .cast_by(Normal) => WardTarget;
    },
    Blink [Target(Domain::Unit)] {
        relocation: magic(TEXT).clauses(&[
            ("Cast/0", "An ally teleports to a location it’s nearby."),
            ("Cast/1", "Draw a card."),
        ]) => RelocationSpell::TeleportAllyThenDraw {
            diagonal: true,
            draw: 1,
        };
    },
    BloodMana [] {
        payments: magic(TEXT).clauses(&[("Cast/0", book::BloodMana::TEXT)]) => NextSpellThisTurn { life_per_mana: 1 };
    },
    Boil [Target(Domain::Site)] {
        magic: instruction(TEXT).target(Target::Boil) => KillMinionsAtTargetWaterSite;
    },
    BoneSpear [Continuous] {
        unit_projectile: magic(TEXT) => UnitProjectileRuleSpec::SacrificeUndeadShoot { damage: 3 };
    },
    BorderMilitia [] {
        entry_spell: magic(TEXT).clauses(&[("Cast/0", book::BorderMilitia::TEXT)]) => EntrySpell::TokensAtBorders { token: crate::catalog::OutputCard::FootSoldier, diagonal: false };
    },
    Browse [Continuous] {
        look: instruction(TEXT) => spell().look(YourSpellbook, 7)
            .take_one_into(YourHand)
            .bottom_rest_in_any_order();
    },
    BuriedAlive [] {
        targeted: instruction(TEXT).target(Target::AdjacentMinion)
        .cast_by(AnyAlly) => BurrowTarget;
    },
    BurningHands [Continuous] {
        directions => instruction("Choose two different cardinal directions and deal damage to each unit at locations in the area of effect:")
        .apply(Pattern::new(Shape::Grid(&BURNING_HANDS)).twice());
    },
    Bury [] {
        depth_casts: magic(TEXT) => (
            Target::MinionOrArtifact,
            &Operand::DepthTarget(Region::Underground),
        );
    },
    CallOfTheSea [Target(Domain::Site)] {
        relocation: magic(TEXT).clauses(&[
            (
                "Cast/0",
                "Minions adjacent to target Water site step towards it.",
            ),
            ("Cast/1", "Then submerge all minions there."),
        ]) => RelocationSpell::StepToWaterThenSubmerge { diagonal: false };
    },
    CallToWar [Continuous] {
        search: magic(TEXT) => SearchRuleSpec::ExceptionalMortal;
    },
    Carrionette [Continuous] {
        allocations: instruction(TEXT) => SummonNearby { dead: Undead };
    },
    CastIntoExile [] {
        magic: instruction(TEXT).target(Target::CastIntoExile) => ShuffleTargetMinionIntoSpellbook;
    },
    CaveIn [Target(Domain::Site)] {
        depth_casts: magic(TEXT) => (Target::LandSite, &Operand::DepthSite(Region::Underground));
    },
    ChainLightning [Continuous, Target(Domain::Unit)] {
        payments: magic(TEXT).clauses(&[
            ("Cast/0", "Deal 2 damage to target unit nearby."),
            (
                "Cast/1",
                "Any number of times, you may spend ② to additionally target a new unit nearby the previous one.",
            ),
        ]) => NearbyChain {
            damage: 2,
            mana_each: 2,
            max: u8::MAX,
        };
    },
    ChaosTwister [Continuous] {
        targeted: instruction(TEXT).target(Target::AnyMinion)
        .cast_by(Normal) => RandomLanding { include_self: true };
    },
    Chaoswish [Continuous] {
        spell_sequence: magic(TEXT).clauses(&[("Cast/0", book::Chaoswish::TEXT)]) => SpellSequence::RandomFreeCopyThenOffer {
            magic_only: false,
            next_player: true,
        };
    },
    Charge [Target(Domain::Unit), Program(Cast, &[GrantKeyword(Cow::Borrowed("CHARGE"), EndOfTurn, ChosenUnit)])] {
        targeted: instruction(TEXT).target(Target::AllyUnit)
        .cast_by(Normal) => Boost {
            keyword: GrantCharge,
            power: 0,
            heal: 0,
            draw: 0,
        };
    },
    ChorusOfCondemnation [Continuous] {
        allocations: instruction(TEXT) => EachDiscards { caster_first: true };
    },
    CommonSense [Continuous] {
        casts: magic(TEXT) => Cast::Search;
    },
    ConeOfFlame [Continuous] {
        directions: instruction(TEXT) => Pattern::new(Shape::Grid(&CONE_OF_FLAME));
    },
    Consecrate [Continuous, Target(Domain::Unit)] {
        immediate_magic => instruction(book::Consecrate::TEXT)
        .target(Target::AllyUnit)
        .immediate(ImmediateMagicRuleSpec::WardAndTransformSite { form: book::ConsecratedGround::NAME });
    },
    CorpseExplosion [Continuous] {
        sequence => spell! { CorpseExplosion {
            let corpses = deal_dead_minions();
        } then {
            corpses.damage_each_site(PrintedPower, Everyone);
        }};
    },
    Craterize [Target(Domain::Site), Program(Cast, &[DestroySite])] {
        burst: magic(TEXT).clauses(&[
            (
                "Cast/0",
                "As an additional cost to cast Craterize, discard a site.",
            ),
            (
                "Cast/1",
                "Destroy target site and deal damage to each unit above or below a site in the area of effect:",
            ),
        ]) => Burst::DiscardSiteForBlast {
            grid: Grid {
                rows: &[
                    &[1, 2, 4, 2, 1],
                    &[2, 4, 7, 4, 2],
                    &[4, 7, 10, 7, 4],
                    &[2, 4, 7, 4, 2],
                    &[1, 2, 4, 2, 1],
                ],
                origin: (2, 2),
            },
            destroy: true,
        };
    },
    CriticalStrike [] {
        immediate_magic => instruction(book::CriticalStrike::TEXT)
        .target(Target::None)
        .immediate(ImmediateMagicRuleSpec::NextStrikeDamageBonus { stacks: 1 });
    },
    DayOfJudgment [Continuous, Target(Domain::Square)] {
        allocations: instruction(TEXT) => Grid {
            aim: PlaceAndRotate,
            cells: &CROSS,
            banish_evil: true,
            ward_centre: false,
            minions_only: false,
        };
    },
    Deathwish [] {
        targeted: instruction(TEXT).target(Target::None)
        .cast_by(Normal) => DivideMaxLife { divisor: 2 };
    },
    Degradation [] {
        targeted: instruction(TEXT).target(Target::MortalMinion)
        .cast_by(Normal) => Transform { form: Soldier };
    },
    Deliverance [] {
        magic: instruction(TEXT).untargeted() => BanishNearbyEvil;
    },
    DemonicContract [Continuous] {
        payments: magic(TEXT).clauses(&[
            ("Cast/0", book::DemonicContract::LINE_1),
            (
                "Cast/1",
                "You may only search for a spell that has rarity lower or equal to a Demon minion that you control.",
            ),
            (
                "Cast/2",
                "As an additional cost to cast Demonic Contract you must pay 4 life, or reach another accord with said demon by sacrificing a coin, egg, frog, gem, goat, rune, treasure, or Mortal soul.",
            ),
        ]) => LifeOrSacrificeThenSearch {
            life: 4,
            zones: &[Realm, Artifacts],
            select: AccordOrMortal,
            cap: Demon,
        };
    },
    Desecrate [Continuous, Target(Domain::Unit)] {
        immediate_magic => instruction(book::Desecrate::TEXT)
        .target(Target::EvilAllyUnit)
        .immediate(ImmediateMagicRuleSpec::StrikeAndTransformSite { form: book::DesecratedGround::NAME });
    },
    Detonate [Continuous] {
        spell_plan: magic(TEXT).clauses(&[
            ("Cast/0", "Destroy a minion or artifact you own or control."),
            (
                "Cast/1",
                "It explodes, dealing 3 damage to each unit at its location.",
            ),
        ]) => SpellPlan::DestroyOwnedOrControlledThenExplode { damage: 3 };
    },
    DholChants [Continuous] {
        targeted: instruction(TEXT).target(Target::None)
        .cast_by(Normal) => TapAlliesToRevealAndCast;
    },
    Disenchant [Target(Domain::Square)] {
        casts: magic(TEXT) => Cast::Dispel;
    },
    Disintegrate [] {
        target_overrides: magic(TEXT) => Target::NearbyMinion;
        targeted: instruction(TEXT).target(Target::NearbyMinion)
        .cast_by(Normal) => Banish {
            include_carried: true,
        };
    },
    Dispel [Target(Domain::Square)],
    Displace [Continuous] {
        relocation: magic(TEXT).clauses(&[("Cast/0", book::Displace::TEXT)]) => RelocationSpell::DiagonalTeleport {
            minions: true,
            artifacts: true,
            auras: true,
        };
    },
    DivineHealing [Program(Cast, &[GainLife(7, Controller)])] {
        casts: magic(TEXT) => Cast::Heal(7);
    },
    DivineIntervention [] {
        magic: instruction(TEXT).untargeted() => ReturnFromDeathsDoor { life: 1 };
    },
    DivineLance [Continuous, Target(Domain::Site)] {
        allocations: instruction(TEXT) => BreakWards {
            initial: 1,
            per_ward: 1,
        };
    },
    DodgeRoll [Continuous] {
        battle_rule: magic(TEXT) => MoveAttackedAllyAdjacent;
    },
    DreamQuest [Continuous, Target(Domain::Unit)] {
        sleep: instruction(TEXT) => {
            let caster = spell().choose(Allied(Spellcaster));
            let find_card = search(YourSpellbook).take_one_into(YourHand).shuffle_after_pick();
            caster.apply(Sleep.until(Hurt).on_applied(
                at(StartOfYourNextTurn)
                    .when(caster.asleep())
                    .may(caster.wake().then(find_card)),
            ))
        };
    },
    Dredge [Target(Domain::Site)] {
        targeted: instruction(TEXT).target(Target::WaterSite)
        .cast_by(Normal) => SurfaceAll {
            from: Underwater,
            token: Bone,
            count: 2,
        };
    },
    Drown [] {
        depth_casts: magic(TEXT) => (
            Target::MinionOrArtifact,
            &Operand::DepthTarget(Region::Underwater),
        );
    },
    Duel [Target(Domain::Unit)] {
        special_action: magic(TEXT).clauses(&[("Cast/0", book::Duel::TEXT)]) => SpecialAction::Fight {
            each_nearby: false,
            defer_death: false,
        };
    },
    Earthquake [Continuous] {
        spell_sequence: magic(TEXT).clauses(&[
            (
                "Cast/0",
                "You may rearrange sites within a two-by-two area, carrying along everything of normal size.",
            ),
            (
                "Cast/1",
                "Then burrow all minions and artifacts on those sites.",
            ),
        ]) => SpellSequence::RearrangeTwoByTwo { burrow: true };
    },
    EnduringFaith [] {
        spell_plan: magic(TEXT).clauses(&[
            (
                "Cast/1",
                "Until your next turn, it takes damage for its nearby allies instead.",
            ),
            ("Cast/0", "Ward an allied minion."),
        ]) => SpellPlan::RedirectNearbyAlliesUntilNextTurn { ward: true };
    },
    Exhume [Target(Domain::Site)] {
        targeted: instruction(TEXT).target(Target::LandSite)
        .cast_by(Normal) => SurfaceAll {
            from: Underground,
            token: Bone,
            count: 2,
        };
    },
    Exorcism [Target(Domain::Square)] {
        magic: instruction(TEXT).target(Target::LocationWithinTwoSteps) => RemoveAtLocation {
            tribe: DemonOrUndead,
            banish: true,
            destroy_artifacts: false,
        };
    },
    Extinguish [Target(Domain::Site)] {
        magic: instruction(TEXT).target(Target::Extinguish) => BanishFireMinionsAndAurasAtTarget;
    },
    Fade [] {
        targeted: instruction(TEXT).target(Target::AllyMinion)
        .cast_by(Normal) => Stealth {
            draw_on_enemy_site: true,
        };
    },
    Fatality [Program(Cast, &[KillUnit])] {
        targeted: instruction(TEXT).target(Target::WoundedMinion)
        .cast_by(Normal) => KillTarget;
    },
    FeastForCrows [Continuous] {
        zone_plan: magic(TEXT) => BanishNamedSpellFromOpponentZones;
    },
    FeignDeath [] {
        immediate_magic => instruction(book::FeignDeath::TEXT)
        .target(Target::AllyMinion)
        .immediate(ImmediateMagicRuleSpec::TriggerDeathriteStealthAndDraw { draw: 1 });
    },
    FireHarpoons [Program(Cast, &[Damage(1)])] {
        immediate_magic => instruction(book::FireHarpoons::TEXT)
        .target(Target::FireHarpoons)
        .immediate(ImmediateMagicRuleSpec::DamagePullAndDraw { damage: 1, draw: 1 });
    },
    Fireball [Continuous] {
        shot_rule: magic(TEXT) => Explode {
            center: 4,
            adjacent: 2,
        };
    },
    Firebolts [] {
        shot_rule: magic(TEXT) => Volley {
            count: Some(3),
            damage: 1,
            range: None,
            redirect: false,
            banish_recast: false,
        };
    },
    Firebreathing [Continuous] {
        directions => instruction("Choose a cardinal direction and deal damage to each unit at a location in the area of effect:")
        .apply(Pattern::new(Shape::Grid(&FIREBREATHING)));
    },
    FlameStrike [Continuous] {
        directions: instruction(TEXT) => Pattern::new(Shape::Grid(&FLAME_STRIKE));
    },
    FlameWave [Continuous] {
        directions: instruction(TEXT) => Pattern::new(Shape::Edge(&FLAME_WAVE));
    },
    FlankingManeuver [Continuous, Target(Domain::Square)] {
        sequence => spell! { FlankingManeuver {
            teleport_allies([1, 2]);
        } then {
            draw(1);
        }};
    },
    FontOfLife [] {
        magic: instruction(TEXT).untargeted() => HealAlliesByWaterBodySize;
    },
    FourFatFrogs [Target(Domain::Site)] {
        targeted: instruction(TEXT).target(Target::AlliedSite)
        .cast_by(Normal) => Summon {
            at: AtSquare,
            token: Frog,
            count: 4,
            draw: 0,
        };
    },
    Freeze [] {
        magic: instruction(TEXT).target(Target::NearbyMinion) => FreezeTargetMinion;
    },
    FrostNova [] {
        magic: instruction(TEXT).untargeted() => FreezeNearbyEnemies;
    },
    Geyser [Target(Domain::Site)] {
        targeted: instruction(TEXT).target(Target::Site)
        .cast_by(Normal) => FloodAndDraw { airborne: true };
    },
    Ghostfire [Continuous, CastFromCemetery] {
        shot_rule: magic(TEXT) => Volley {
            count: Some(1),
            damage: 1,
            range: None,
            redirect: false,
            banish_recast: true,
        };
    },
    GiftOfTheFrog [] {
        targeted: instruction(TEXT).target(Target::AllyMinion)
        .cast_by(Normal) => Summon {
            at: AtUnit,
            token: Frog,
            count: 1,
            draw: 1,
        };
    },
    GiftOfTheRaven [] {
        immediate_magic => instruction(book::GiftOfTheRaven::TEXT)
        .target(Target::AllyMinion)
        .immediate(ImmediateMagicRuleSpec::NextStrikeHealsAndDraw { draw: 1 });
    },
    GiftOfTheSerpent [Program(Cast, &[GrantKeyword(Cow::Borrowed("LETHAL"), EndOfTurn, ChosenUnit)])] {
        targeted: instruction(TEXT).target(Target::AllyMinion)
        .cast_by(Normal) => Boost {
            keyword: GrantLethal,
            power: 0,
            heal: 0,
            draw: 1,
        };
    },
    GiftOfTheWolf [Program(Cast, &[ModifyPower(2, EndOfTurn)])] {
        targeted: instruction(TEXT).target(Target::AllyMinion)
        .cast_by(Normal) => Boost {
            keyword: NoKeyword,
            power: 2,
            heal: 0,
            draw: 1,
        };
    },
    Gigantism [Target(Domain::Unit), Program(Cast, &[ModifyPower(6, EndOfTurn)])] {
        targeted: instruction(TEXT).target(Target::AllyUnit)
        .cast_by(Normal) => Boost {
            keyword: NoKeyword,
            power: 6,
            heal: 0,
            draw: 0,
        };
    },
    GoldenDawn [] {
        entry_spell: magic(TEXT).clauses(&[
            (
                "Cast/0",
                "Deal out your top spells, one to each site in your back row. Summon any that are minions and put the rest at the bottom of your spellbook.",
            ),
            ("Cast/1", "If you're on Death's Door, they gain Charge."),
        ]) => EntrySpell::DealMinionsToRow {
            back: true,
            charge_at_deaths_door: true,
        };
    },
    GrappleShot [Continuous, Target(Domain::Unit)] {
        travel: magic(TEXT).clauses(&[
            ("Cast/0", "An ally shoots a projectile."),
            (
                "Cast/1",
                "If it hits a unit, the ally is dragged to that location,",
            ),
            ("Cast/2", "and may strike the hit unit when it arrives."),
        ]) => Travel::AllyFires {
            move_shooter: true,
            arrival: OnArrival::MayStrike,
        };
    },
    GraspingGround [Continuous] {
        sequence => spell! { GraspingGround {
            each_burrowed_ally_may_drag_target_above();
        }};
    },
    GrievousInsult [] {
        targeted: instruction(TEXT).target(Target::NearbyMinion)
        .cast_by(AnyAlly) => SilenceThisTurn { tap: true, draw: 1 };
    },
    Guards [] {
        magic: instruction(TEXT).untargeted() => Summon {
            token: FootSoldier,
            sites: NearAvatar,
        };
    },
    HarpyonUrge [Target(Domain::Unit)] {
        sequence => spell! { HarpyonUrge {
            let (ally, victim) = target_pair(WeakerMinion);
            ally.fly_to(victim);
            ally.strike_if_together(victim);
        }};
    },
    HarvestFestival [Target(Domain::Site)] {
        targeted: instruction(TEXT).target(Target::AlliedSite)
        .cast_by(Normal) => SummonCollectionPair {
            first: Eltham,
            second: Serava,
        };
    },
    HeatRay [] {
        shot_rule: magic(TEXT) => PierceAll { damage: 2 };
    },
    Hellfire [] {
        magic: instruction(TEXT).untargeted() => Damage {
            area: SurfaceMinions,
            amount: 2,
            before: DestroyBelow,
        };
    },
    HolyNova [Continuous] {
        area_damage: magic(TEXT).clauses(&[("Cast/0", book::HolyNova::TEXT)]) => AreaDamage::EnemiesFromCasterOrWard {
            centre: 3,
            side: 2,
            corner: 1,
        };
    },
    HowlFromBeyond [] {
        immediate_magic => instruction(book::HowlFromBeyond::TEXT)
        .target(Target::None)
        .immediate(ImmediateMagicRuleSpec::DealOuterVoidSpellsKeepVoidwalkOrMonster);
    },
    IceLance [] {
        shot_rule: magic(TEXT) => PierceOptional { damage: [3, 2, 1] };
    },
    IceShards [Continuous] {
        shot_rule: magic(TEXT) => Volley {
            count: Some(3),
            damage: 1,
            range: Some(2),
            redirect: true,
            banish_recast: false,
        };
    },
    Immolation [Program(Cast, &[Damage(7)])] {
        casts: magic(TEXT) => Cast::Damage(7, Target::NearbyMinion, false);
    },
    Incinerate [Target(Domain::Square)] {
        magic: instruction(TEXT).target(Target::Incinerate) => Damage {
            area: OthersAtTarget,
            amount: 4,
            before: NoChange,
        };
    },
    Infiltrate [] {
        immediate_magic => instruction(book::Infiltrate::TEXT)
        .target(Target::EnemyMinion)
        .immediate(ImmediateMagicRuleSpec::StealMinionWhileStealthed);
    },
    IntoTheAbyss [Continuous] {
        immediate_magic => instruction(book::IntoTheAbyss::TEXT)
        .target(Target::IntoTheAbyss)
        .immediate(ImmediateMagicRuleSpec::SubmergeOrPullToVoid);
    },
    Invigorate [Target(Domain::Unit), Program(Cast, &[GainLife(3, Controller), ModifyPower(3, EndOfTurn)])] {
        targeted: instruction(TEXT).target(Target::AllyUnit)
        .cast_by(Normal) => Boost {
            keyword: NoKeyword,
            power: 3,
            heal: 3,
            draw: 0,
        };
    },
    Joust [Target(Domain::Unit)] {
        sequence => spell! { Joust {
            let (ally, enemy) = target_pair(AdjacentDisjointEnemy);
            ally.swap_steps(enemy);
        } then {
            ally.fight_if_passed(enemy);
        }};
    },
    KingsCouncil [] {
        magic: instruction(TEXT).untargeted() => DrawPerUniqueAlly;
    },
    KissOfDeath [Program(Cast, &[KillUnit])] {
        targeted: instruction(TEXT).target(Target::MinionAtCaster)
        .cast_by(SpiritOrUndead) => KillTarget;
    },
    KissOfJudas [] {
        immediate_magic => instruction(book::KissOfJudas::TEXT)
        .target(Target::AnyAvatar)
        .immediate(ImmediateMagicRuleSpec::AvatarUndefendableAndDrawOnAttack);
    },
    Knighthood [Continuous] {
        sequence => spell! { Knighthood {
            let mortal = choose(OrdinaryMortal);
            may_summon_from_hand(KnightSirDame);
            mortal.summon_here();
        }};
    },
    Landmass [Continuous] {
        atlas_spell: magic(TEXT).clauses(&[("Cast/0", book::Landmass::TEXT)]) => AtlasSpell::DrawThenMayPlay {
            draw: 1,
            water: false,
        };
    },
    Lash [Program(Cast, &[Damage(1)])] {
        targeted: instruction(TEXT).target(Target::NearbyMinion)
        .cast_by(Normal) => DamageUnit {
            amount: 1,
            untap: true,
        };
    },
    LavaFlow [Continuous] {
        directions: instruction(TEXT) => Pattern::new(Shape::Grid(&LAVA_FLOW)).other_at_sites();
    },
    LeapAttack [Continuous, Target(Domain::Unit)] {
        sequence => spell! { LeapAttack {
            let ally = choose(AnyAlly);
            ally.may_step();
            ally.strike_each_here(Enemies);
        }};
    },
    LedAstray [Continuous, Target(Domain::Square)] {
        sequence => spell! { LedAstray {
            let enemies = choose_any_at_target(Enemies);
        } then {
            enemies.step_together();
        }};
    },
    Lifewish [] {
        magic: instruction(TEXT).untargeted() => FullyHealBothAvatars;
    },
    LightningBolt [Continuous, Target(Domain::Square), Program(Cast, &[Damage(3)])] {
        random_event: magic(TEXT).clauses(&[("Cast/0", book::LightningBolt::TEXT)]) => RandomEvent::DamageUnitAtLocation { amount: 3 };
    },
    Lure [Continuous, Target(Domain::Unit)] {
        sequence => spell! { Lure {
            let (ally, enemy) = choose_pair(NearbyEnemyAtSite);
            enemy.step_toward(ally);
        }};
    },
    MadDash [Target(Domain::Unit)] {
        targeted: instruction(TEXT).target(Target::AllyUnit)
        .cast_by(Normal) => MovementAndDraw { steps: 1 };
    },
    MagicMissiles [],
    MajorExplosion [Target(Domain::Square)] {
        allocations: instruction(TEXT) => Grid {
            aim: WithinTwo,
            cells: &EXPLOSION,
            banish_evil: false,
            ward_centre: false,
            minions_only: false,
        };
    },
    MarineVoyage [Continuous] {
        zone_plan: magic(TEXT) => LinkContiguousSites { water: true };
    },
    Mesmerism [] {
        casts: magic(TEXT) => Cast::Control;
    },
    MeteorShower [Target(Domain::Site)] {
        payments: magic(TEXT).clauses(&[
            ("Cast/2", "Target three sites that share no borders."),
            ("Cast/0", "Target three sites that share no borders."),
            (
                "Cast/1",
                "Deal damage to each unit atop sites in each area of effect:",
            ),
        ]) => NonBorderingSites {
            atop: &[
                &[&[3, 5, 3], &[5, 7, 5], &[3, 5, 3]],
                &[&[0, 2, 0], &[2, 4, 2], &[0, 2, 0]],
                &[&[3]],
            ],
        };
    },
    MinecartMadness [Continuous] {
        zone_plan: magic(TEXT) => LinkContiguousSites { water: false };
    },
    MinorExplosion [Target(Domain::Square)] {
        area_damage: magic(TEXT).clauses(&[("Cast/0", book::MinorExplosion::TEXT)]) => AreaDamage::LocationWithinTwoSteps { damage: 3 };
    },
    Monstermorphosis [Continuous] {
        zone_plan: magic(TEXT) => DisableThenMayTransformAtStart { form: crate::catalog::OutputCard::HorribleHybrids };
    },
    Mortality [Target(Domain::Square)] {
        magic: instruction(TEXT).target(Target::LocationWithinTwoSteps) => RemoveAtLocation {
            tribe: Mortal,
            banish: false,
            destroy_artifacts: false,
        };
    },
    MurderOfCrows [CastFromCemetery] {
        spell_plan: magic(TEXT).clauses(&[
            (
                "Cast/0",
                "Deal 1 damage to all enemy minions on the surface.",
            ),
            ("Cast/1", book::Ghostfire::LINE_2),
        ]) => SpellPlan::EnemySurfaceMinions {
            damage: 1,
            cemetery_then_banish: true,
        };
    },
    Necronomiconcert [] {
        immediate_magic => instruction(book::Necronomiconcert::TEXT)
        .target(Target::None)
        .immediate(ImmediateMagicRuleSpec::DrawPerDistinctNearbyUndeadOrInstrument);
    },
    Necropotence [Program(Cast, &[ModifyPower(3, EndOfTurn)])] {
        targeted: instruction(TEXT).target(Target::NearbyAlliedUndead)
        .cast_by(Normal) => Boost {
            keyword: NoKeyword,
            power: 3,
            heal: 0,
            draw: 0,
        };
    },
    OccultRitual [] {
        magic: instruction(TEXT).untargeted() => GainManaPerAlliedSpellcasterHere { mana_per_caster: 2 };
    },
    Onslaught [] {
        immediate_magic => instruction(book::Onslaught::TEXT)
        .target(Target::None)
        .immediate(ImmediateMagicRuleSpec::EmpowerAlliesThisTurn { power: 1 });
    },
    Overflow [Continuous] {
        atlas_spell: magic(TEXT).clauses(&[
            ("Cast/0", "Draw a site."),
            ("Cast/1", "You may play a water site."),
        ]) => AtlasSpell::DrawThenMayPlay {
            draw: 1,
            water: true,
        };
    },
    Overpower [Target(Domain::Unit), Program(Cast, &[ModifyPower(2, EndOfTurn)])] {
        spell_plan: magic(TEXT).clauses(&[("Cast/0", book::Overpower::TEXT)]) => SpellPlan::AllyPowerThisTurn { power: 2 };
    },
    PactWithTheDevil [Continuous] {
        spell_sequence: magic(TEXT).clauses(&[("Cast/0", book::PactWithTheDevil::TEXT)]) => SpellSequence::SacrificeCasterOrLoseHalf {
            round_up: true,
            draw: 3,
        };
    },
    PeasantRevolt [] {
        magic: instruction(TEXT).untargeted() => DestroyUniqueOrElite;
    },
    PendragonLegacy [Continuous] {
        zone_plan: magic(TEXT) => RecycleUniques.then_draw();
    },
    PlagueOfFrogs [Continuous] {
        targeted: instruction(TEXT).target(Target::None)
        .cast_by(Normal) => Summon {
            at: AtCaster,
            token: Frog,
            count: 7,
            draw: 0,
        };
    },
    PoisonNova [] {
        area_damage: magic(TEXT).clauses(&[(
            "Cast/0",
            "Lethal Deal 1 damage to each other nearby minion.",
        )]) => AreaDamage::OtherNearbyMinionsLethal { damage: 1 };
    },
    Pollimorph [] {
        casts: magic(TEXT) => Cast::Transform("Frog (Blue)");
    },
    PowerOfFlight [Program(Cast, &[GrantKeyword(Cow::Borrowed("AIRBORNE"), Permanent, ChosenUnit)])] {
        targeted: instruction(TEXT).target(Target::AllyMinion)
        .cast_by(Normal) => AirborneUntilStart { draw: 1 };
    },
    Powerwish [] {
        targeted: instruction(TEXT).target(Target::None)
        .cast_by(Normal) => SacrificeMinions { power_each: 1 };
    },
    PsionicBlast [] {
        magic: instruction(TEXT).untargeted() => Damage {
            area: MinionsHere,
            amount: 1,
            before: DisableHere,
        };
    },
    RainOfArrows [],
    RaiseDead [Continuous] {
        resurrection: magic(TEXT).clauses(&[("Cast/0", book::RaiseDead::TEXT)]) => Resurrection::RandomDeadMinion {
            banish_if_no_location: true,
        };
    },
    RaiseMilitia [] {
        magic: instruction(TEXT).untargeted() => Summon {
            token: Skeleton,
            sites: BorderingEnemy,
        };
    },
    Raze [Target(Domain::Unit)] {
        targeted: instruction(TEXT).target(Target::AllyUnit)
        .cast_by(Normal) => DestroyOccupiedSiteAndArtifacts;
    },
    Recall [Continuous] {
        allocations: instruction(TEXT) => TeleportAllies {
            include_avatar: false,
        };
    },
    ReleaseTheHounds [] {
        collection_access: magic(TEXT).clauses(&[
            (
                "Cast/0",
                "Summon two Hellhounds from your collection to your Avatar's location.",
            ),
            ("Cast/1", "They gain Charge this turn."),
        ]) => CollectionAccessRule::SummonAtAvatar {
            minion: crate::catalog::OutputCard::Hellhounds,
            count: 2,
            charge: true,
        };
    },
    Replication [Continuous] {
        artifact_copy: magic(TEXT).clauses(&[("Cast/0", book::Replication::TEXT)]) => ArtifactCopy::ConjureCarriedCopy {
            allow_void: true,
            enter_tapped: false,
        };
    },
    Rescue [Continuous] {
        targeted: instruction(TEXT).target(Target::CemeteryMinion)
        .cast_by(Normal) => RecoverDeadMinion;
    },
    ReturnToNature [Continuous] {
        allocations: instruction(TEXT) => BottomFromOneCemetery { limit: 3, draw: 1 };
    },
    Riptide [Continuous, Target(Domain::Site)] {
        zone_plan: magic(TEXT) => PullIntoWater.then_draw();
    },
    SatanicPanic [] {
        targeted: instruction(TEXT).target(Target::OtherMinion)
        .cast_by(Normal) => KillTribeAndTarget { tribe: Demons };
    },
    Scatter [Continuous, Target(Domain::Square)] {
        sequence => spell! { Scatter {
            push_each_at_target(Everyone);
        }};
    },
    ScorchedEarth [Continuous] {
        zone_plan: magic(TEXT) => DestroyChosenAlliedSitesAndContents;
    },
    SearingTruth [Continuous] {
        immediate_magic => instruction(book::SearingTruth::TEXT)
        .target(Target::PlayerAvatar)
        .immediate(ImmediateMagicRuleSpec::TargetDrawsAndTakesMaxCost { draw: 2 });
    },
    SecondWind [Continuous, CastFromCemetery] {
        spell_plan: magic(TEXT).clauses(&[
            ("Cast/0", book::SecondWind::LINE_1),
            ("Cast/1", book::Ghostfire::LINE_2),
        ]) => SpellPlan::StepAlliedMinion {
            cemetery_then_banish: true,
        };
    },
    Shapeshift [Continuous] {
        zone_plan: magic(TEXT) => MayTransformFromTop { look: 5 };
    },
    ShatterStrike [Continuous, Target(Domain::Unit)] {
        sequence => spell! { ShatterStrike {
            let (ally, enemy) = target_pair(AdjacentEnemy);
            enemy.destroy_carried_artifact();
            ally.strike(enemy);
        }};
    },
    ShieldWall [] {
        immediate_magic => instruction(book::ShieldWall::TEXT)
        .target(Target::None)
        .immediate(ImmediateMagicRuleSpec::PreventPerNearbyAlly { reduction: 1 });
    },
    Shrink [Target(Domain::Unit)] {
        casts: magic(TEXT) => Cast::Shrink;
    },
    Sjaelström [] {
        magic: instruction(TEXT).untargeted() => BanishNearbySpiritsAndAurasDrawEach;
    },
    Sleep [] {
        magic: instruction(TEXT).target(Target::Sleep) => SleepTargetMinion;
    },
    Smite [Target(Domain::Unit), Program(Cast, &[BanishUnit])] {
        spell_plan: magic(TEXT).clauses(&[
            ("Cast/1", "Strike target adjacent enemy."),
            ("Cast/2", "If it's Evil, banish it instead."),
            ("Cast/0", book::BuriedAlive::LINE_1),
        ]) => SpellPlan::StrikeAdjacentEnemy {
            any_ally: true,
            banish_evil: true,
        };
    },
    Snowball [Continuous] {
        allocations: instruction(TEXT) => Carry {
            from: Projectile,
            damage: ArrivalCount,
            disable: false,
        };
    },
    SpinAttack [Target(Domain::Unit)] {
        immediate_magic => instruction(book::SpinAttack::TEXT)
        .target(Target::AllyUnit)
        .immediate(ImmediateMagicRuleSpec::AllyStrikesEachEnemyHere);
    },
    StarSeedsOfUhr [Continuous] {
        allocations: instruction(TEXT) => FillVoids { limit: 13 };
    },
    StoneRain [Target(Domain::Site)] {
        targeted: instruction(TEXT).target(Target::SiteWithinTwoSteps)
        .cast_by(Normal) => DamageSurface {
            base: 1,
            per_site: 1,
        };
    },
    StormySeas [Target(Domain::Site)] {
        depth_casts: magic(TEXT) => (Target::WaterSite, &Operand::DepthSite(Region::Underwater));
    },
    Swap [Continuous] {
        relocation: magic(TEXT).clauses(&[("Cast/0", book::Swap::TEXT)]) => RelocationSpell::ExchangeLocations {
            minions: true,
            artifacts: true,
        };
    },
    SymmetricSuffering [Continuous] {
        zone_plan: magic(TEXT) => MatchSacrificesByType;
    },
    TacticalMove [Continuous] {
        sequence => spell! { TacticalMove {
            each_ally_may_walk(2);
        }};
    },
    Telekinesis [Target(Domain::Artifact)] {
        immediate_magic => instruction(book::Telekinesis::TEXT)
        .target(Target::Telekinesis)
        .immediate(ImmediateMagicRuleSpec::SnatchNearbyArtifact);
    },
    Teleport [Target(Domain::Unit)] {
        targeted: instruction(TEXT).target(Target::Teleport)
        .cast_by(Normal) => TeleportToSurface;
    },
    TheFlood [Continuous] {
        spell_sequence: magic(TEXT).clauses(&[
            (
                "Cast/0",
                "Permanently flood the entire realm, including voids.",
            ),
            (
                "Cast/1",
                "Submerge everything except one minion of each type.",
            ),
        ]) => SpellSequence::FloodRealmAndSubmerge {
            spare_one_per_type: true,
        };
    },
    Tithe [Program(Cast, &[DrawAtlas(3)])] {
        cast => magic(book::Tithe::TEXT).at(Cast).perform(&[DrawAtlas(3)]);
    },
    TrialByFire [Program(Cast, &[Damage(3)])] {
        spell_plan: magic(TEXT).clauses(&[("Cast/0", book::BuriedAlive::LINE_1)]) => SpellPlan::DamageNearbyMinion {
            damage: 3,
            any_ally: true,
        };
    },
    TrialByWater [Target(Domain::Unit)] {
        immediate_magic => instruction(book::TrialByWater::TEXT)
        .target(Target::TrialByWater)
        .immediate(ImmediateMagicRuleSpec::SubmergeTargetMinion);
    },
    TwistOfFate [] {
        immediate_magic => instruction(book::TwistOfFate::TEXT)
        .target(Target::Opponent)
        .immediate(ImmediateMagicRuleSpec::ExchangeLifeTotals);
    },
    UndeadAmbush [Target(Domain::Unit)] {
        targeted: instruction(TEXT).target(Target::EnemyUnit)
        .cast_by(Normal) => SummonAdjacent {
            token: Bone,
            count: 1,
        };
    },
    UnlikelyAlliance [] {
        magic: instruction(TEXT).untargeted() => DrawPerAlliedMinionRarity;
    },
    Unravel [Target(Domain::Square)] {
        magic: instruction(TEXT).choose(Target::LocationWithinTwoSteps) => RemoveAtLocation {
            tribe: Undead,
            banish: false,
            destroy_artifacts: true,
        };
    },
    Upwelling [Target(Domain::Site)] {
        magic: instruction(TEXT).target(Target::NearbySite) => BounceMinionsAndArtifactsAtTargetSite;
    },
    Valor [Continuous] {
        battle_rule: magic(TEXT) => BoostDefender { power: 4 };
    },
    Vanishment [] {
        spell_plan: magic(TEXT).clauses(&[
            ("Cast/0", "Give all allied minions Stealth."),
            ("Cast/1", "Draw a spell."),
        ]) => SpellPlan::StealthAlliedMinions { draw: 1 };
    },
    WarpSpasm [] {
        end_turn_policy => (
            "Magic",
            TurnText {
                line: concat!(
                    "This turn, double an allied minion's power, and whenever it attacks and kills a unit, it untaps. ",
                    "At the end of the turn, it dies."
                ),
                clause: "At the end of the turn, it dies.",
            },
            EndTurnPolicySpec::DelayedDestroyTarget,
        );
        kill_trigger_policy => magic("and whenever it attacks and kills a unit, it untaps.")
        .apply(KillTriggerPolicySpec::UntapAttacker);
        layers: magic(TEXT) => MultiplyThisTurn(2);
    },
    WaveOfEviction [Continuous, Target(Domain::Site)] {
        relocation: magic(TEXT).clauses(&[("Cast/0", book::WaveOfEviction::TEXT)]) => RelocationSpell::FloodLineFromAlliedWater { enemies_only: true };
    },
    WaypointPortal [Continuous] {
        zone_plan: magic(TEXT) => LinkTwoSites;
    },
    WhirlingBlades [Continuous, Target(Domain::Unit)] {
        sequence => spell! { WhirlingBlades {
            ally_may_walk_then_strike_along_path(2, Enemies);
        }};
    },
    Whirlwind [Continuous] {
        relocation: magic(TEXT).clauses(&[
            ("Cast/0", "Choose clockwise or counterclockwise."),
            (
                "Cast/1",
                "Each unit and artifact atop sites in a two-by-two area is pushed one step in that direction.",
            ),
        ]) => RelocationSpell::RotateSurfaceSquare {
            artifacts: true,
            auras: false,
        };
    },
    Windblast [Continuous] {
        relocation: magic(TEXT).clauses(&[("Cast/0", book::Windblast::TEXT)]) => RelocationSpell::PushSurfaceCardinal {
            artifacts: true,
            auras: true,
        };
    },
    WitchingHour [] {
        magic: instruction(TEXT).untargeted() => BuffEvilSpellcasterSpiritAllies { power_bonus: 1 };
    },
    WrathOfTheSea [] {
        special_casts: magic(TEXT) => &Operand::WrathOfTheSea;
    },
    WreathedInRighteousness [Target(Domain::Square)] {
        allocations: instruction(TEXT) => Grid {
            aim: Location,
            cells: &WREATHED,
            banish_evil: false,
            ward_centre: true,
            minions_only: true,
        };
    },
    Zap [Target(Domain::Unit), Program(Cast, &[Damage(1)])] {
        casts: magic(TEXT) => Cast::Damage(1, Target::UnitInRegion, false);
    },
    Frostbolt [Continuous] {
        shot_rule: magic(TEXT) => DisableAdjacent { damage: 3 };
    },
    GroundSlam [Continuous, Target(Domain::Unit)] {
        immediate_magic => instruction(book::GroundSlam::TEXT)
        .target(Target::AllyUnit)
        .immediate(ImmediateMagicRuleSpec::StrikeSiteAndDamageNearby { damage: 2 });
    },
    Shatter [Program(Cast, &[KillUnit])] {
        targeted: instruction(TEXT).target(Target::NearbyArtifactOrDisabledMinion)
        .cast_by(Normal) => DestroyArtifactOrDisabledMinion;
    },
    PolarShift [Continuous] {
        allocations: instruction(TEXT) => WrapColumns { draw: 1 };
    },
    AshOfEffort [Continuous] {
        targeted: instruction(TEXT).target(Target::AlliedSite)
        .cast_by(Normal) => SacrificeSite { draw_sites: 3 };
    },
    Chart [Program(Cast, &[DrawAtlas(2)])] {
        cast => magic(book::Chart::TEXT).at(Cast).perform(&[DrawAtlas(2)]);
    },
    FrostBreath [Continuous] {
        directions => instruction("Each unit at affected locations takes damage and is disabled until your next turn.")
        .apply(Pattern::new(Shape::Grid(&FROST_BREATH)).disable());
    },
    Research [Program(Cast, &[DrawSpellbook(2)])] {
        cast => magic(book::Research::TEXT)
        .at(Cast)
        .perform(&[DrawSpellbook(2)]);
    },
    Slide [Continuous, Target(Domain::Unit)] {
        allocations: instruction(TEXT) => SlideToLimit { draw: 1 };
    },
    Terraform [] {
        atlas_replacement: magic(TEXT).clauses(&[("Cast/0", book::Terraform::TEXT)]) => AtlasReplacement::ColumnFromControllers {
            start_at_home: true,
        };
    },
    WhenThePeaksFell [Continuous] {
        allocations: instruction(TEXT) => Carry {
            from: AlliedSites,
            damage: Fixed(3),
            disable: true,
        };
    },
}
