use super::*;

printings! { Magic;
    /// For each point of its power, an allied Monster may deal 1 damage to a unit in a square near it.
    AbyssalAssault {
        allocations: instruction => DividePower {
            allied: Monster,
            per_point: 1,
        };
    },
    /// Target opponent reveals their hand and banishes a card. If any of their cards or allies are Evil, you may choose which.
    Accusation {
        zone_plan => RevealAndBanish {
            caster_chooses_if_evil: true,
        };
    },
    /// Kill all Mortals.
    AllMortalsGone {
        magic: instruction.untargeted() => KillAllMinionsByType { tribe: Mortal };
    },
    /// Destroy all minions, artifacts, and auras at target nearby site.
    ApplyAlkahest {
        magic: instruction.target(Target::NearbySite) => DestroyAllAtTargetSite;
    },
    /// Deal 4 damage to target nearby unit.
    ArcLightning {
        casts => Cast::Damage(4, Target::NearbyUnit, false);
    },
    /// Shoot X projectiles in the same direction, one at a time. Each deals 1 damage.
    ArcaneBarrage {
        shot_rule => Volley {
            count: None,
            damage: 1,
            range: None,
            redirect: false,
            banish_recast: false,
        };
    },
    /// Destroy everything.
    Armageddon {
        magic: instruction.untargeted() => DestroyEverything;
    },
    /// Search your spellbook for different Beasts with a combined mana cost of X or less, reveal them, and put them in your hand. Shuffle your spellbook.
    AssortedAnimals {
        search => SearchRuleSpec::DistinctBeastsUpToCostX;
    },
    /// Enemies drop their artifacts. Allied units strike first this turn.
    AttackByNight {
        targeted: instruction.untargeted()
        .cast_by(Normal) => DisarmEnemies { strike_first: true };
    },
    /// Target minion moves to an adjacent location, if needed, to strike another target tapped minion there.
    Backstab {
        sequence => steps!({
            let (mover, victim) = target_minion_and_tapped_minion();
            mover.approach(victim);
            mover.strike_if_together(victim);
        });
    },
    /// Shoot a projectile. It deals 4 damage on impact, then changes direction. Its next impact deals 2, then it changes direction. Its final impact deals 1.
    BallLightning {
        shot_rule => Bounce { damage: [4, 2, 1] };
    },
    /// Ward each allied minion at target water site.
    Baptize {
        magic: instruction.target(Target::WaterSite) => WardAlliesAtTargetSite;
    },
    /// Banish an Evil minion anywhere in the realm.
    Begone {
        cast: hook.at(Cast) => &[BanishUnit];
        target_overrides => Target::EvilMinion;
    },
    /// Gain control of target enemy minion this turn and untap it.
    Betrayal {
        targeted: instruction.target(Target::EnemyMinion)
        .cast_by(Normal) => ControlThisTurn { untap: true };
    },
    /// Disable target nearby Evil minion until an adjacent Spellcaster taps to release it.
    BindEvil {
        zone_plan => BindUntilSpellcaster { on_entry: false };
    },
    /// Search your top seven spells. You may reveal and draw three different Evil minions from among them. Put the rest at the bottom of your spellbook.
    BlackMass {
        zone_plan => DrawDistinctEvilMinions { top: 7, up_to: 3 };
    },
    /// Each minion deals 1 damage to its site, destroys an artifact there, then taps. They don't untap the next time they would.
    Blasphemy {
        targeted: instruction.untargeted()
        .cast_by(Normal) => MinionsDamageSites {
            amount: 1,
            skip_untap: true,
        };
    },
    /// This turn, give an ally Movement +2, it can't be intercepted, and it leaves a trail of fire at departed locations. When it stops, each unit along the trail takes 2 damage.
    Blaze {
        travel.clauses(&["Cast/0", "Cast/1", "Cast/3", "Cast/2"]) => Travel::TrailThisTurn {
            movement: 2,
            prevent_interception: true,
            damage: 2,
        };
    },
    /// An ally fights each enemy near it, one at a time. It doesn't die until it's done.
    BlazeOfGlory {
        special_action.clauses(&["Cast/0", "Cast/1"]) => SpecialAction::Fight {
            each_nearby: true,
            defer_death: true,
        };
    },
    /// Ward a nearby minion or site.
    Bless {
        targeted: instruction.target(Target::Bless)
        .cast_by(Normal) => WardTarget;
    },
    /// An ally teleports to a location it’s nearby. Draw a card.
    Blink {
        relocation.clauses(&["Cast/0", "Cast/1"]) => RelocationSpell::TeleportAllyThenDraw {
            diagonal: true,
            draw: 1,
        };
    },
    /// The next spell you cast this turn costs life instead of mana.
    BloodMana {
        payments.clauses(&["Cast/0"]) => NextSpellThisTurn { life_per_mana: 1 };
    },
    /// Destroy all minions occupying target water site up to two steps away.
    Boil {
        magic: instruction.target(Target::Boil) => KillMinionsAtTargetWaterSite;
    },
    /// Sacrifice an Undead to shoot a projectile from its location that deals 3 damage.
    BoneSpear {
        unit_projectile => UnitProjectileRuleSpec::SacrificeUndeadShoot { damage: 3 };
    },
    /// Summon a Foot Soldier token to each site you control that borders an enemy site.
    BorderMilitia {
        entry_spell => EntrySpell::TokensAtBorders { token: crate::catalog::OutputCard::FootSoldier, diagonal: false };
    },
    /// Look at your next seven spells. Put one in your hand and the rest on the bottom of your spellbook in any order.
    Browse {
        look: instruction => spell().look(YourSpellbook, 7)
            .take_one_into(YourHand)
            .bottom_rest_in_any_order();
    },
    /// May be cast by any ally.
    ///
    /// Burrow target adjacent minion.
    BuriedAlive {
        targeted: instruction.target(Target::AdjacentMinion)
        .cast_by(AnyAlly) => BurrowTarget;
    },
    /// May be cast by an allied Mortal. Choose two different cardinal directions and deal damage to each unit at locations in the area of effect:
    BurningHands {
        directions: instruction(second_sentence) => Pattern::new(Shape::Grid(&BURNING_HANDS)).twice();
    },
    /// Burrow target minion or artifact, if able.
    Bury {
        depth_casts => (
            Target::MinionOrArtifact,
            &Operand::DepthTarget(Region::Underground),
        );
    },
    /// Minions adjacent to target Water site step towards it. Then submerge all minions there.
    CallOfTheSea {
        relocation.clauses(&["Cast/0", "Cast/1"]) => RelocationSpell::StepToWaterThenSubmerge { diagonal: false };
    },
    /// Search your spellbook for an Exceptional Mortal, reveal it, and put it into your hand. Shuffle your spellbook.
    CallToWar {
        search => SearchRuleSpec::ExceptionalMortal;
    },
    /// Summon an Undead from a cemetery to a nearby location.
    Carrionette {
        allocations: instruction => SummonNearby { dead: Undead };
    },
    /// Shuffle target minion occupying an allied site into its owner's spellbook.
    CastIntoExile {
        magic: instruction.target(Target::CastIntoExile) => ShuffleTargetMinionIntoSpellbook;
    },
    /// Burrow all minions and artifacts occupying target land site.
    CaveIn {
        depth_casts => (Target::LandSite, &Operand::DepthSite(Region::Underground));
    },
    /// Deal 2 damage to target unit nearby. Any number of times, you may spend ② to additionally target a new unit nearby the previous one.
    ChainLightning {
        payments.clauses(&["Cast/0", "Cast/1"]) => NearbyChain {
            damage: 2,
            mana_each: 2,
            max: u8::MAX,
        };
    },
    /// Place target minion on the back of your hand, then blow it off from a height of at least one foot. Deal damage equal to its power to each unit atop the site it lands on, including itself.
    ChaosTwister {
        targeted: instruction.target(Target::AnyMinion)
        .cast_by(Normal) => RandomLanding { include_self: true };
    },
    /// Cast a copy of a random spell for free, ignoring threshold, then the next player may copy Chaoswish.
    Chaoswish {
        spell_sequence => SpellSequence::RandomFreeCopyThenOffer {
            magic_only: false,
            next_player: true,
        };
    },
    /// Give an ally Charge this turn.
    Charge {
        targeted: instruction.target(Target::AllyUnit)
        .cast_by(Normal) => Boost {
            keyword: GrantCharge,
            power: 0,
            heal: 0,
            draw: 0,
        };
    },
    /// Each player chooses another to discard a card.
    ChorusOfCondemnation {
        allocations: instruction => EachDiscards { caster_first: true };
    },
    /// Search your spellbook for an Ordinary card, reveal it, and put it into your hand. Shuffle your spellbook.
    CommonSense {
        casts => Cast::Search;
    },
    /// Choose a direction from the caster. Deal damage to each unit at a location in the area of effect:
    ConeOfFlame {
        directions: instruction => Pattern::new(Shape::Grid(&CONE_OF_FLAME));
    },
    /// An ally Wards its site, then may transform it into a Consecrated Ground from your collection.
    Consecrate {
        immediate_magic.target(Target::AllyUnit) => ImmediateMagicRuleSpec::WardAndTransformSite { form: book::ConsecratedGround::NAME };
    },
    /// Deal a dead minion to each site in a two-by-two area. Deal damage equal to each corpse's power to units there, then banish the corpses.
    CorpseExplosion {
        sequence => steps!({
            let corpses = deal_dead_minions();
        } then {
            corpses.damage_each_site(PrintedPower, Everyone);
        });
    },
    /// As an additional cost to cast Craterize, discard a site. Destroy target site and deal damage to each unit above or below a site in the area of effect:
    Craterize {
        burst.clauses(&["Cast/0", "Cast/1"]) => Burst::DiscardSiteForBlast {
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
    /// The next time an ally strikes a unit this turn, it deals double damage.
    CriticalStrike {
        immediate_magic.untargeted() => ImmediateMagicRuleSpec::NextStrikeDamageBonus { stacks: 1 };
    },
    /// Place the cross anywhere in the realm. Banish Evil and damage units occupying affected squares.
    DayOfJudgment {
        allocations: instruction => Grid {
            aim: PlaceAndRotate,
            cells: &CROSS,
            banish_evil: true,
            ward_centre: false,
            minions_only: false,
        };
    },
    /// Halve each Avatar's maximum life.
    Deathwish {
        targeted: instruction.untargeted()
        .cast_by(Normal) => DivideMaxLife { divisor: 2 };
    },
    /// Transform a Mortal into a Foot Soldier token.
    Degradation {
        targeted: instruction.target(Target::MortalMinion)
        .cast_by(Normal) => Transform { form: Soldier };
    },
    /// Banish all nearby Evil.
    Deliverance {
        magic: instruction.untargeted() => BanishNearbyEvil;
    },
    /// Search your spellbook for any card, reveal it, put it into your hand, then shuffle afterward.
    /// You may only search for a spell that has rarity lower or equal to a Demon minion that you control. As an additional cost to cast Demonic Contract you must pay 4 life, or reach another accord with said demon by sacrificing a coin, egg, frog, gem, goat, rune, treasure, or Mortal soul.
    DemonicContract {
        payments.clauses(&["Cast/0", "Cast/1", "Cast/2"]) => LifeOrSacrificeThenSearch {
            life: 4,
            zones: &[Realm, Artifacts],
            select: AccordOrMortal,
            cap: Demon,
        };
    },
    /// An Evil ally strikes its site, then may transform it into a Desecrated Ground from your collection.
    Desecrate {
        immediate_magic.target(Target::EvilAllyUnit) => ImmediateMagicRuleSpec::StrikeAndTransformSite { form: book::DesecratedGround::NAME };
    },
    /// Destroy a minion or artifact you own or control. It explodes, dealing 3 damage to each unit at its location.
    Detonate {
        spell_plan.clauses(&["Cast/0", "Cast/1"]) => SpellPlan::DestroyOwnedOrControlledThenExplode { damage: 3 };
    },
    /// Tap any number of nearby allies. Reveal that many spells from the top of your spellbook and cast one for free. Put the rest at the bottom of your spellbook.
    DholChants {
        targeted: instruction.untargeted()
        .cast_by(Normal) => TapAlliesToRevealAndCast;
    },
    /// Destroy all auras and artifacts at target location up to two steps away.
    Disenchant {
        casts => Cast::Dispel;
    },
    /// Banish target minion nearby, and everything it carries.
    Disintegrate {
        target_overrides => Target::NearbyMinion;
        targeted: instruction.target(Target::NearbyMinion)
        .cast_by(Normal) => Banish {
            include_carried: true,
        };
    },
    /// Destroy all auras and artifacts at target location up to two steps away.
    Dispel = shared(Disenchant),
    /// Teleport target minion, artifact, or aura one diagonal step.
    Displace {
        relocation => RelocationSpell::DiagonalTeleport {
            minions: true,
            artifacts: true,
            auras: true,
        };
    },
    /// You gain 7 life.
    DivineHealing {
        casts => Cast::Heal(7);
    },
    /// Return from Death's Door to 1 life.
    DivineIntervention {
        magic: instruction.untargeted() => ReturnFromDeathsDoor { life: 1 };
    },
    /// Deal 1 damage to each minion at target site. You may break any number of allied Wards to increase the damage by 1 for each.
    DivineLance {
        allocations: instruction => BreakWards {
            initial: 1,
            per_ward: 1,
        };
    },
    /// May be cast when an ally is attacked.
    ///
    /// An attacked ally may move to another adjacent location to evade the attack.
    DodgeRoll {
        battle_rule => MoveAttackedAllyAdjacent;
    },
    /// An allied Spellcaster falls asleep and is disabled until hurt. At the start of your next turn, if it's still asleep, you may wake it up to search your spellbook for a card and put it into your hand. Shuffle if needed.
    DreamQuest {
        sleep: instruction => {
            let caster = spell().choose(Allied(Spellcaster));
            let find_card = search(YourSpellbook).take_one_into(YourHand).shuffle_after_pick();
            caster.apply(Sleep.until(Hurt).on_applied(
                at(StartOfYourNextTurn)
                    .when(caster.asleep())
                    .may(caster.wake().then(find_card)),
            ))
        };
    },
    /// Surface everything at target water site and summon two Skeleton tokens there.
    Dredge {
        targeted: instruction.target(Target::WaterSite)
        .cast_by(Normal) => SurfaceAll {
            from: Underwater,
            token: Bone,
            count: 2,
        };
    },
    /// Submerge target minion or artifact, if able.
    Drown {
        depth_casts => (
            Target::MinionOrArtifact,
            &Operand::DepthTarget(Region::Underwater),
        );
    },
    /// An ally fights target enemy adjacent to it.
    Duel {
        special_action.clauses(&["Cast/0"]) => SpecialAction::Fight {
            each_nearby: false,
            defer_death: false,
        };
    },
    /// You may rearrange sites within a two-by-two area, carrying along everything of normal size. Then burrow all minions and artifacts on those sites.
    Earthquake {
        spell_sequence.clauses(&["Cast/0", "Cast/1"]) => SpellSequence::RearrangeTwoByTwo { burrow: true };
    },
    /// Ward an allied minion. Until your next turn, it takes damage for its nearby allies instead.
    EnduringFaith {
        spell_plan.clauses(&["Cast/1", "Cast/0"]) => SpellPlan::RedirectNearbyAlliesUntilNextTurn { ward: true };
    },
    /// Unburrow everything at target land site and summon two Skeleton tokens there.
    Exhume {
        targeted: instruction.target(Target::LandSite)
        .cast_by(Normal) => SurfaceAll {
            from: Underground,
            token: Bone,
            count: 2,
        };
    },
    /// Banish all Demon and Undead minions at target location up to two steps away.
    Exorcism {
        magic: instruction.target(Target::LocationWithinTwoSteps) => RemoveAtLocation {
            tribe: DemonOrUndead,
            banish: true,
            destroy_artifacts: false,
        };
    },
    /// Banish all fire minions and fire auras occupying target site up to two steps away.
    Extinguish {
        magic: instruction.target(Target::Extinguish) => BanishFireMinionsAndAurasAtTarget;
    },
    /// Give an allied minion Stealth. If it occupies an enemy site, draw a card.
    Fade {
        targeted: instruction.target(Target::AllyMinion)
        .cast_by(Normal) => Stealth {
            draw_on_enemy_site: true,
        };
    },
    /// Kill target wounded minion.
    Fatality {
        targeted: instruction.target(Target::WoundedMinion)
        .cast_by(Normal) => KillTarget;
    },
    /// Name a spell. Search an opponent's hand, spellbook and cemetery for cards with that name, and banish them. They shuffle.
    FeastForCrows {
        zone_plan => BanishNamedSpellFromOpponentZones;
    },
    /// Trigger an allied minion's Deathrite. It gains Stealth. Draw a spell.
    FeignDeath {
        immediate_magic.target(Target::AllyMinion) => ImmediateMagicRuleSpec::TriggerDeathriteStealthAndDraw { draw: 1 };
    },
    /// Deal 1 damage to target minion above or below an adjacent Water site and pull it to the caster's location. Draw a card.
    FireHarpoons {
        immediate_magic.target(Target::FireHarpoons) => ImmediateMagicRuleSpec::DamagePullAndDraw { damage: 1, draw: 1 };
    },
    /// Shoot a projectile. It explodes on impact, dealing damage to each unit at affected locations: 4 at the location it hits, and 2 at each location orthogonally adjacent to it (plus-shaped pattern).
    Fireball {
        shot_rule => Explode {
            center: 4,
            adjacent: 2,
        };
    },
    /// Shoot three projectiles in the same direction, one at a time. Each deals 1 damage.
    Firebolts {
        shot_rule => Volley {
            count: Some(3),
            damage: 1,
            range: None,
            redirect: false,
            banish_recast: false,
        };
    },
    /// May be cast by an allied Beast or Dragon. Choose a cardinal direction and deal damage to each unit at a location in the area of effect:
    Firebreathing {
        directions: instruction(second_sentence) => Pattern::new(Shape::Grid(&FIREBREATHING));
    },
    /// Choose a cardinal direction from the caster. Deal damage to each unit at affected locations:
    FlameStrike {
        directions: instruction => Pattern::new(Shape::Grid(&FLAME_STRIKE));
    },
    /// Flame Wave flows horizontally, from one edge of the realm to the other. Deal damage to each unit atop sites in the area of effect:
    FlameWave {
        directions: instruction => Pattern::new(Shape::Edge(&FLAME_WAVE));
    },
    /// Teleport any number of allies at one location to another location a chess knight's move away. Draw a card.
    FlankingManeuver {
        sequence => steps!({
            teleport_allies([1, 2]);
        } then {
            draw(1);
        });
    },
    /// Each ally heals an amount equal to the number of sites in its body of water.
    FontOfLife {
        magic: instruction.untargeted() => HealAlliesByWaterBodySize;
    },
    /// Summon four Frog tokens to an allied site.
    FourFatFrogs {
        targeted: instruction.target(Target::AlliedSite)
        .cast_by(Normal) => Summon {
            at: AtSquare,
            token: Frog,
            count: 4,
            draw: 0,
        };
    },
    /// Disable target nearby minion until your next turn.
    Freeze {
        magic: instruction.target(Target::NearbyMinion) => FreezeTargetMinion;
    },
    /// Freeze nearby enemy minions. They're disabled until your next turn.
    FrostNova {
        magic: instruction.untargeted() => FreezeNearbyEnemies;
    },
    /// This turn, flood target site and give each minion there Airborne. Draw a card.
    Geyser {
        targeted: instruction.target(Target::Site)
        .cast_by(Normal) => FloodAndDraw { airborne: true };
    },
    /// Shoot a 1-damage projectile.
    ///
    /// You may cast this spell from your cemetery, banishing it afterward.
    Ghostfire {
        shot_rule => Volley {
            count: Some(1),
            damage: 1,
            range: None,
            redirect: false,
            banish_recast: true,
        };
    },
    /// Summon a Frog token to an allied minion. Draw a spell.
    GiftOfTheFrog {
        targeted: instruction.target(Target::AllyMinion)
        .cast_by(Normal) => Summon {
            at: AtUnit,
            token: Frog,
            count: 1,
            draw: 1,
        };
    },
    /// Choose an allied minion. The next time they strike a unit this turn, the damage heals you. Draw a spell.
    GiftOfTheRaven {
        immediate_magic.target(Target::AllyMinion) => ImmediateMagicRuleSpec::NextStrikeHealsAndDraw { draw: 1 };
    },
    /// Give an allied minion Lethal this turn. Draw a spell.
    GiftOfTheSerpent {
        targeted: instruction.target(Target::AllyMinion)
        .cast_by(Normal) => Boost {
            keyword: GrantLethal,
            power: 0,
            heal: 0,
            draw: 1,
        };
    },
    /// Give an allied minion +2 power this turn. Draw a spell.
    GiftOfTheWolf {
        targeted: instruction.target(Target::AllyMinion)
        .cast_by(Normal) => Boost {
            keyword: NoKeyword,
            power: 2,
            heal: 0,
            draw: 1,
        };
    },
    /// Give an allied unit +6 power this turn.
    Gigantism {
        targeted: instruction.target(Target::AllyUnit)
        .cast_by(Normal) => Boost {
            keyword: NoKeyword,
            power: 6,
            heal: 0,
            draw: 0,
        };
    },
    /// Deal out your top spells, one to each site in your back row. Summon any that are minions and put the rest at the bottom of your spellbook. If you're on Death's Door, they gain Charge.
    GoldenDawn {
        entry_spell.clauses(&["Cast/0", "Cast/1"]) => EntrySpell::DealMinionsToRow {
            back: true,
            charge_at_deaths_door: true,
        };
    },
    /// An ally shoots a projectile. If it hits a unit, the ally is dragged to that location, and may strike the hit unit when it arrives.
    GrappleShot {
        travel.clauses(&["Cast/0", "Cast/1", "Cast/2"]) => Travel::AllyFires {
            move_shooter: true,
            arrival: OnArrival::MayStrike,
        };
    },
    /// Each burrowed ally may drag down a target minion or artifact above them.
    GraspingGround {
        sequence => steps!({
            each_burrowed_ally_may_drag_target_above();
        });
    },
    /// May be cast by any ally. Silence target nearby minion this turn and tap it. Draw a spell.
    GrievousInsult {
        targeted: instruction.target(Target::NearbyMinion)
        .cast_by(AnyAlly) => SilenceThisTurn { tap: true, draw: 1 };
    },
    /// Summon a Foot Soldier token to each site near your Avatar.
    Guards {
        magic: instruction.untargeted() => Summon {
            token: FootSoldier,
            sites: NearAvatar,
        };
    },
    /// An ally flies to target weaker minion and strikes it upon arrival.
    HarpyonUrge {
        sequence => steps!({
            let (ally, victim) = target_pair(WeakerMinion);
            ally.fly_to(victim);
            ally.strike_if_together(victim);
        });
    },
    /// Summon Eltham and Serava Townsfolk from your collection to an allied site.
    HarvestFestival {
        targeted: instruction.target(Target::AlliedSite)
        .cast_by(Normal) => SummonCollectionPair {
            first: Eltham,
            second: Serava,
        };
    },
    /// Shoot a piercing projectile. Deal 2 damage to each hit unit.
    HeatRay {
        shot_rule => PierceAll { damage: 2 };
    },
    /// Destroy everything below sites, then deal 2 damage to each minion above.
    Hellfire {
        magic: instruction.untargeted() => Damage {
            area: SurfaceMinions,
            amount: 2,
            before: DestroyBelow,
        };
    },
    /// Deal damage to each enemy at affected locations. You may break an allied Ward to center this spell on that location instead of the caster's.
    HolyNova {
        area_damage => AreaDamage::EnemiesFromCasterOrWard {
            centre: 3,
            side: 2,
            corner: 1,
        };
    },
    /// Deal out your top spells, one to each void in the outer columns. Draw any minions with Voidwalk or Monsters from among them and banish the rest.
    HowlFromBeyond {
        immediate_magic.untargeted() => ImmediateMagicRuleSpec::DealOuterVoidSpellsKeepVoidwalkOrMonster;
    },
    /// Shoot a piercing projectile. Deal 3, then 2, then 1 damage to up to one hit unit at each of the first three locations along its path.
    IceLance {
        shot_rule => PierceOptional { damage: [3, 2, 1] };
    },
    /// Shoot three projectiles, one at a time. Each deals 1 damage but melts before the third step.
    IceShards {
        shot_rule => Volley {
            count: Some(3),
            damage: 1,
            range: Some(2),
            redirect: true,
            banish_recast: false,
        };
    },
    /// Deal 7 damage to target minion nearby.
    Immolation {
        casts => Cast::Damage(7, Target::NearbyMinion, false);
    },
    /// Deal 4 damage to each other unit at target location near the caster or an allied Dragon.
    Incinerate {
        magic: instruction.target(Target::Incinerate) => Damage {
            area: OthersAtTarget,
            amount: 4,
            before: NoChange,
        };
    },
    /// Target enemy minion gains Stealth and taps. You control it until it no longer has Stealth.
    Infiltrate {
        immediate_magic.target(Target::EnemyMinion) => ImmediateMagicRuleSpec::StealMinionWhileStealthed;
    },
    /// Submerge target minion, or pull it into a void it's adjacent to.
    IntoTheAbyss {
        immediate_magic.target(Target::IntoTheAbyss) => ImmediateMagicRuleSpec::SubmergeOrPullToVoid;
    },
    /// An ally gains +3 power this turn and you heal 3.
    Invigorate {
        targeted: instruction.target(Target::AllyUnit)
        .cast_by(Normal) => Boost {
            keyword: NoKeyword,
            power: 3,
            heal: 3,
            draw: 0,
        };
    },
    /// An ally targets an enemy they’re adjacent to, then they both take a step to swap places. If they pass each other, they fight.
    Joust {
        sequence => steps!({
            let (ally, enemy) = target_pair(AdjacentDisjointEnemy);
            ally.swap_steps(enemy);
        } then {
            ally.fight_if_passed(enemy);
        });
    },
    /// Draw a card for each Unique ally.
    KingsCouncil {
        magic: instruction.untargeted() => DrawPerUniqueAlly;
    },
    /// May be cast by Spirits and Undead.
    ///
    /// Kill target minion here.
    KissOfDeath {
        targeted: instruction.target(Target::MinionAtCaster)
        .cast_by(SpiritOrUndead) => KillTarget;
    },
    /// This turn, attacks against target Avatar can't be defended and you draw a card whenever they are attacked.
    KissOfJudas {
        immediate_magic.target(Target::AnyAvatar) => ImmediateMagicRuleSpec::AvatarUndefendableAndDrawOnAttack;
    },
    /// If you control an Ordinary Mortal, you may summon a Knight, Sir, or Dame from your hand to their location.
    Knighthood {
        sequence => steps!({
            let mortal = choose(OrdinaryMortal);
            may_summon_from_hand(KnightSirDame);
            mortal.summon_here();
        });
    },
    /// Draw a site. You may play a land site.
    Landmass {
        atlas_spell => AtlasSpell::DrawThenMayPlay {
            draw: 1,
            water: false,
        };
    },
    /// Deal 1 damage to target nearby minion and untap it.
    Lash {
        targeted: instruction.target(Target::NearbyMinion)
        .cast_by(Normal) => DamageUnit {
            amount: 1,
            untap: true,
        };
    },
    /// Lava flows from the caster's site in a cardinal direction. Deal damage to each other unit occupying a site in the area of effect:
    LavaFlow {
        directions: instruction => Pattern::new(Shape::Grid(&LAVA_FLOW)).other_at_sites();
    },
    /// An ally may take a step, and then it strikes each enemy at its location.
    LeapAttack {
        sequence => steps!({
            let ally = choose(AnyAlly);
            ally.may_step();
            ally.strike_each_here(Enemies);
        });
    },
    /// Choose any number of enemies at target location. They take a step together to another location they're adjacent to.
    LedAstray {
        sequence => steps!({
            let enemies = choose_any_at_target(Enemies);
        } then {
            enemies.step_together();
        });
    },
    /// Fully heal each Avatar.
    Lifewish {
        magic: instruction.untargeted() => FullyHealBothAvatars;
    },
    /// Deal 3 damage to a random unit at target location.
    LightningBolt {
        random_event.clauses(&["Cast/0"]) => RandomEvent::DamageUnitAtLocation { amount: 3 };
    },
    /// An ally tempts an enemy minion at a nearby site into taking a step closer.
    Lure {
        sequence => steps!({
            let (ally, enemy) = choose_pair(NearbyEnemyAtSite);
            enemy.step_toward(ally);
        });
    },
    /// Draw a card, then give an ally Movement +1 this turn.
    MadDash {
        targeted: instruction.target(Target::AllyUnit)
        .cast_by(Normal) => MovementAndDraw { steps: 1 };
    },
    /// Shoot three projectiles in the same direction, one at a time. Each deals 1 damage.
    MagicMissiles = shared(Firebolts),
    /// Target a location up to two steps away.
    ///
    /// Deal damage to each unit at locations in the area of effect:
    MajorExplosion {
        allocations: instruction => Grid {
            aim: WithinTwo,
            cells: &EXPLOSION,
            banish_evil: false,
            ward_centre: false,
            minions_only: false,
        };
    },
    /// This turn, your units can move between any sites in a chosen body of water as if they were adjacent.
    MarineVoyage {
        zone_plan => LinkContiguousSites { water: true };
    },
    /// Gain control of target nearby minion.
    Mesmerism {
        casts => Cast::Control;
    },
    /// Target three sites that share no borders. Deal damage to each unit atop sites in each area of effect:
    MeteorShower {
        payments.clauses(&["Cast/2", "Cast/0", "Cast/1"]) => NonBorderingSites {
            atop: &[
                &[&[3, 5, 3], &[5, 7, 5], &[3, 5, 3]],
                &[&[0, 2, 0], &[2, 4, 2], &[0, 2, 0]],
                &[&[3]],
            ],
        };
    },
    /// This turn, your units can move between any sites in a chosen span of land as if they were adjacent.
    MinecartMadness {
        zone_plan => LinkContiguousSites { water: false };
    },
    /// Deal 3 damage to each unit at target location up to two steps away.
    MinorExplosion {
        area_damage => AreaDamage::LocationWithinTwoSteps { damage: 3 };
    },
    /// Disable target nearby minion until your next turn. At the start of that turn, you may transform it into a Monster from your hand or a Horrible Hybrids from your collection.
    Monstermorphosis {
        zone_plan => DisableThenMayTransformAtStart { form: crate::catalog::OutputCard::HorribleHybrids };
    },
    /// Kill all Mortal minions at target location up to two steps away.
    Mortality {
        magic: instruction.target(Target::LocationWithinTwoSteps) => RemoveAtLocation {
            tribe: Mortal,
            banish: false,
            destroy_artifacts: false,
        };
    },
    /// Deal 1 damage to all enemy minions on the surface. You may cast this spell from your cemetery, banishing it afterward.
    MurderOfCrows {
        spell_plan.clauses(&["Cast/0", "Cast/1"]) => SpellPlan::EnemySurfaceMinions {
            damage: 1,
            cemetery_then_banish: true,
        };
    },
    /// Each differently named Undead and Instrument nearby joins the band to play. Draw a card for each.
    Necronomiconcert {
        immediate_magic.untargeted() => ImmediateMagicRuleSpec::DrawPerDistinctNearbyUndeadOrInstrument;
    },
    /// Give a nearby allied Undead +3 power this turn.
    Necropotence {
        targeted: instruction.target(Target::NearbyAlliedUndead)
        .cast_by(Normal) => Boost {
            keyword: NoKeyword,
            power: 3,
            heal: 0,
            draw: 0,
        };
    },
    /// Gain ② this turn for each allied Spellcaster here.
    OccultRitual {
        magic: instruction.untargeted() => GainManaPerAlliedSpellcasterHere { mana_per_caster: 2 };
    },
    /// This turn, allies gain +1 power, Charge, and can't be immobilized, silenced, or disabled.
    Onslaught {
        immediate_magic.untargeted() => ImmediateMagicRuleSpec::EmpowerAlliesThisTurn { power: 1 };
    },
    /// Draw a site. You may play a water site.
    Overflow {
        atlas_spell.clauses(&["Cast/0", "Cast/1"]) => AtlasSpell::DrawThenMayPlay {
            draw: 1,
            water: true,
        };
    },
    /// Give an ally +2 power this turn.
    Overpower {
        spell_plan => SpellPlan::AllyPowerThisTurn { power: 2 };
    },
    /// Sacrifice the caster or lose half your life, rounding up. If you do, draw three cards.
    PactWithTheDevil {
        spell_sequence => SpellSequence::SacrificeCasterOrLoseHalf {
            round_up: true,
            draw: 3,
        };
    },
    /// Destroy everything Unique or Elite in the realm.
    PeasantRevolt {
        magic: instruction.untargeted() => DestroyUniqueOrElite;
    },
    /// Shuffle any number of Unique cards from your cemetery into your decks. Draw a card.
    PendragonLegacy {
        zone_plan => RecycleUniques.then_draw();
    },
    /// Summon seven Frog tokens.
    PlagueOfFrogs {
        targeted: instruction.untargeted()
        .cast_by(Normal) => Summon {
            at: AtCaster,
            token: Frog,
            count: 7,
            draw: 0,
        };
    },
    /// Lethal
    ///
    /// Deal 1 damage to each other nearby minion.
    PoisonNova {
        keywords [Lethal];
        area_damage.clauses(&["Cast/0"]) => AreaDamage::OtherNearbyMinionsLethal { damage: 1 };
    },
    /// Transform target nearby minion into a Frog token.
    Pollimorph {
        casts => Cast::Transform(crate::dsl::book::FrogBlue::NAME);
    },
    /// Give an allied minion Airborne until your next turn. Draw a spell.
    PowerOfFlight {
        targeted: instruction.target(Target::AllyMinion)
        .cast_by(Normal) => AirborneUntilStart { draw: 1 };
    },
    /// Each Avatar sacrifices all of their minions, permanently gaining +1 power for each.
    Powerwish {
        targeted: instruction.untargeted()
        .cast_by(Normal) => SacrificeMinions { power_each: 1 };
    },
    /// Deal 1 damage to each minion here. They're disabled until your next turn.
    PsionicBlast {
        magic: instruction.untargeted() => Damage {
            area: MinionsHere,
            amount: 1,
            before: DisableHere,
        };
    },
    /// Deal 1 damage to each aboveground minion.
    RainOfArrows = from_text,
    /// Summon a random dead minion.
    RaiseDead {
        resurrection.clauses(&["Cast/0"]) => Resurrection::RandomDeadMinion {
            banish_if_no_location: true,
        };
    },
    /// Summon a Skeleton token to each allied site that borders an enemy site.
    RaiseMilitia {
        magic: instruction.untargeted() => Summon {
            token: Skeleton,
            sites: BorderingEnemy,
        };
    },
    /// An ally destroys its site and all artifacts there.
    Raze {
        targeted: instruction.target(Target::AllyUnit)
        .cast_by(Normal) => DestroyOccupiedSiteAndArtifacts;
    },
    /// Teleport any number of allied minions to the caster’s location.
    Recall {
        allocations: instruction => TeleportAllies {
            include_avatar: false,
        };
    },
    /// Summon two Hellhounds from your collection to your Avatar's location. They gain Charge this turn.
    ReleaseTheHounds {
        collection_access.clauses(&["Cast/0", "Cast/1"]) => CollectionAccessRule::SummonAtAvatar {
            minion: crate::catalog::OutputCard::Hellhounds,
            count: 2,
            charge: true,
        };
    },
    /// Conjure a copy of an artifact carried by the caster.
    Replication {
        artifact_copy => ArtifactCopy::ConjureCarriedCopy {
            allow_void: true,
            enter_tapped: false,
        };
    },
    /// Return a minion from your cemetery to your hand.
    Rescue {
        targeted: instruction.target(Target::CemeteryMinion)
        .cast_by(Normal) => RecoverDeadMinion;
    },
    /// Return up to three cards from a cemetery to the bottom of their decks. Draw a spell.
    ReturnToNature {
        allocations: instruction => BottomFromOneCemetery { limit: 3, draw: 1 };
    },
    /// Target water site pulls in an aboveground unit it's adjacent to. Draw a card.
    Riptide {
        zone_plan => target(WaterSite).pull_adjacent(AbovegroundUnit).then_draw();
    },
    /// Kill all Demons, and one other target minion.
    SatanicPanic {
        targeted: instruction.target(Target::OtherMinion)
        .cast_by(Normal) => KillTribeAndTarget { tribe: Demons };
    },
    /// Push everything at target location one step, one at a time.
    Scatter {
        sequence => steps!({
            push_each_at_target(Everyone);
        });
    },
    /// Choose any number of sites you control. Destroy each of those sites and everything there.
    ScorchedEarth {
        zone_plan => DestroyChosenAlliedSitesAndContents;
    },
    /// Target player draws and reveals two spells, then takes damage equal to the higher mana cost.
    SearingTruth {
        immediate_magic.target(Target::PlayerAvatar) => ImmediateMagicRuleSpec::TargetDrawsAndTakesMaxCost { draw: 2 };
    },
    /// An allied minion takes a step.
    ///
    /// You may cast this spell from your cemetery, banishing it afterward.
    SecondWind {
        spell_plan.clauses(&["Cast/0", "Cast/1"]) => SpellPlan::StepAlliedMinion {
            cemetery_then_banish: true,
        };
    },
    /// An allied minion tries to transform. Look at your next five spells: you may choose a minion among them to be the new form. Put the rest on the bottom in a random order.
    Shapeshift {
        zone_plan => MayTransformFromTop { look: 5 };
    },
    /// An ally targets an enemy adjacent to them, destroying an artifact they're carrying and then striking them.
    ShatterStrike {
        sequence => steps!({
            let (ally, enemy) = target_pair(AdjacentEnemy);
            enemy.destroy_carried_artifact();
            ally.strike(enemy);
        });
    },
    /// Until your next turn, each ally takes 1 less damage for each other ally it's nearby.
    ShieldWall {
        immediate_magic.untargeted() => ImmediateMagicRuleSpec::PreventPerNearbyAlly { reduction: 1 };
    },
    /// Set the base power of target nearby unit to 0 until your next turn.
    Shrink {
        casts => Cast::Shrink;
    },
    /// Banish all nearby Spirits and auras. Draw a spell for each.
    Sjaelström {
        magic: instruction.untargeted() => BanishNearbySpiritsAndAurasDrawEach;
    },
    /// Target minion at a location up to two steps away falls asleep. It's disabled until it takes damage.
    Sleep {
        magic: instruction.target(Target::Sleep) => SleepTargetMinion;
    },
    /// May be cast by any ally.
    ///
    /// Strike target adjacent enemy. If it's Evil, banish it instead.
    Smite {
        spell_plan.clauses(&["Cast/1", "Cast/2", "Cast/0"]) => SpellPlan::StrikeAdjacentEnemy {
            any_ally: true,
            banish_evil: true,
        };
    },
    /// Shoot a piercing projectile. It picks up all other units along its path and carries them with it. When it stops, units there take damage equal to the number of units in the snowball.
    Snowball {
        allocations: instruction => Carry {
            from: Projectile,
            damage: ArrivalCount,
            disable: false,
        };
    },
    /// An ally strikes each enemy at its location.
    SpinAttack {
        immediate_magic.target(Target::AllyUnit) => ImmediateMagicRuleSpec::AllyStrikesEachEnemyHere;
    },
    /// Fill up to thirteen voids with Rubble.
    StarSeedsOfUhr {
        allocations: instruction => FillVoids { limit: 13 };
    },
    /// Target a site up to two steps away. Deal 1 damage to everything atop it, repeating for each site in your hand.
    StoneRain {
        targeted: instruction.target(Target::SiteWithinTwoSteps)
        .cast_by(Normal) => DamageSurface {
            base: 1,
            per_site: 1,
        };
    },
    /// Submerge all minions and artifacts occupying target water site.
    StormySeas {
        depth_casts => (Target::WaterSite, &Operand::DepthSite(Region::Underwater));
    },
    /// Swap the location of target minion or artifact with another target minion or artifact.
    Swap {
        relocation => RelocationSpell::ExchangeLocations {
            minions: true,
            artifacts: true,
        };
    },
    /// Sacrifice up to one minion, artifact, and aura. Your opponent must sacrifice the same.
    SymmetricSuffering {
        zone_plan => MatchSacrificesByType;
    },
    /// One at a time, each ally takes up to two steps.
    TacticalMove {
        sequence => steps!({
            each_ally_may_walk(2);
        });
    },
    /// Caster snatches and picks up target nearby artifact they can carry.
    Telekinesis {
        immediate_magic.target(Target::Telekinesis) => ImmediateMagicRuleSpec::SnatchNearbyArtifact;
    },
    /// Teleport an ally to the surface of target site.
    Teleport {
        targeted: instruction.target(Target::Teleport)
        .cast_by(Normal) => TeleportToSurface;
    },
    /// Permanently flood the entire realm, including voids. Submerge everything except one minion of each type.
    TheFlood {
        spell_sequence.clauses(&["Cast/0", "Cast/1"]) => SpellSequence::FloodRealmAndSubmerge {
            spare_one_per_type: true,
        };
    },
    /// Draw three sites.
    Tithe {
        cast: hook.at(Cast) => &[DrawAtlas(3)];
    },
    /// May be cast by any ally.
    ///
    /// Deal 3 damage to target minion nearby.
    TrialByFire {
        spell_plan.clauses(&["Cast/0"]) => SpellPlan::DamageNearbyMinion {
            damage: 3,
            any_ally: true,
        };
    },
    /// An ally submerges target minion it's nearby.
    TrialByWater {
        immediate_magic.target(Target::TrialByWater) => ImmediateMagicRuleSpec::SubmergeTargetMinion;
    },
    /// Exchange life totals with target opponent. (X) is the difference between your life totals.
    TwistOfFate {
        immediate_magic.target(Target::Opponent) => ImmediateMagicRuleSpec::ExchangeLifeTotals;
    },
    /// Summon a Skeleton token to each other site adjacent to target enemy.
    UndeadAmbush {
        targeted: instruction.target(Target::EnemyUnit)
        .cast_by(Normal) => SummonAdjacent {
            token: Bone,
            count: 1,
        };
    },
    /// Draw a card for each rarity among allied minions.
    UnlikelyAlliance {
        magic: instruction.untargeted() => DrawPerAlliedMinionRarity;
    },
    /// Destroy all artifacts and Undead minions at a location up to two steps away.
    Unravel {
        magic: instruction.choose(Target::LocationWithinTwoSteps) => RemoveAtLocation {
            tribe: Undead,
            banish: false,
            destroy_artifacts: true,
        };
    },
    /// Target a nearby site. Return each artifact and minion there to its owner's hand.
    Upwelling {
        magic: instruction.target(Target::NearbySite) => BounceMinionsAndArtifactsAtTargetSite;
    },
    /// May be cast when an ally defends a site or another unit. The ally gains +4 power this turn.
    Valor {
        battle_rule => BoostDefender { power: 4 };
    },
    /// Give all allied minions Stealth. Draw a spell.
    Vanishment {
        spell_plan.clauses(&["Cast/0", "Cast/1"]) => SpellPlan::StealthAlliedMinions { draw: 1 };
    },
    /// This turn, double an allied minion's power, and whenever it attacks and kills a unit, it untaps. At the end of the turn, it dies.
    WarpSpasm {
        end_turn_policy: turn.occurrence("EndOfTurn/0") => EndTurnPolicySpec::DelayedDestroyTarget;
        kill_trigger_policy: first_sentence.and_clause()
            => KillTriggerPolicySpec::UntapAttacker;
        layers => MultiplyThisTurn(2);
    },
    /// An allied water site overflows in a cardinal direction, flooding sites there this turn and carrying away enemies one step at a time.
    WaveOfEviction {
        relocation => RelocationSpell::FloodLineFromAlliedWater { enemies_only: true };
    },
    /// Choose two different sites. This turn, units can move between them as if they were adjacent.
    WaypointPortal {
        zone_plan => LinkTwoSites;
    },
    /// An ally may take up to two steps, and then strikes each enemy along their entire path.
    WhirlingBlades {
        sequence => steps!({
            ally_may_walk_then_strike_along_path(2, Enemies);
        });
    },
    /// Choose clockwise or counterclockwise. Each unit and artifact atop sites in a two-by-two area is pushed one step in that direction.
    Whirlwind {
        relocation.clauses(&["Cast/0", "Cast/1"]) => RelocationSpell::RotateSurfaceSquare {
            artifacts: true,
            auras: false,
        };
    },
    /// Push everything atop sites one step in a cardinal direction.
    Windblast {
        relocation => RelocationSpell::PushSurfaceCardinal {
            artifacts: true,
            auras: true,
        };
    },
    /// Your Evil, Spellcaster, and Spirit allies gain Airborne and +1 power this turn.
    WitchingHour {
        magic: instruction.untargeted() => BuffEvilSpellcasterSpiritAllies { power_bonus: 1 };
    },
    /// Flood all sites adjacent to a body of water this turn. Then submerge all minions and artifacts on water.
    WrathOfTheSea {
        special_casts => &Operand::WrathOfTheSea;
    },
    /// Ward all minions at target location. Then deal damage to minions at affected locations:
    WreathedInRighteousness {
        allocations: instruction => Grid {
            aim: Location,
            cells: &WREATHED,
            banish_evil: false,
            ward_centre: true,
            minions_only: true,
        };
    },
    /// Deal 1 damage to target unit.
    Zap {
        casts => Cast::Damage(1, Target::UnitInRegion, false);
    },
    /// Shoot a 3-damage projectile. On impact, all adjacent units are disabled until your next turn.
    Frostbolt {
        shot_rule => DisableAdjacent { damage: 3 };
    },
    /// An ally strikes its site. Deal 2 damage to other units at nearby sites.
    GroundSlam {
        immediate_magic.target(Target::AllyUnit) => ImmediateMagicRuleSpec::StrikeSiteAndDamageNearby { damage: 2 };
    },
    /// Destroy a nearby target artifact or disabled minion.
    Shatter {
        targeted: instruction.target(Target::NearbyArtifactOrDisabledMinion)
        .cast_by(Normal) => DestroyArtifactOrDisabledMinion;
    },
    /// Shift the realm north or south, moving all sites one step as if the top and bottom edges were connected. Draw a spell.
    PolarShift {
        allocations: instruction => WrapColumns { draw: 1 };
    },
    /// Sacrifice a site to draw three sites.
    AshOfEffort {
        targeted: instruction.target(Target::AlliedSite)
        .cast_by(Normal) => SacrificeSite { draw_sites: 3 };
    },
    /// Draw two sites.
    Chart {
        cast: hook.at(Cast) => &[DrawAtlas(2)];
    },
    /// May be cast by a Beast or Spirit. Each unit at affected locations takes damage and is disabled until your next turn.
    FrostBreath {
        directions: instruction(second_sentence) => Pattern::new(Shape::Grid(&FROST_BREATH)).disable();
    },
    /// Draw two spells.
    Research {
        cast: hook.at(Cast) => &[DrawSpellbook(2)];
    },
    /// Slide an ally or disabled enemy as far as possible in a cardinal direction. Draw a spell.
    Slide {
        allocations: instruction => SlideToLimit { draw: 1 };
    },
    /// Replace sites in this column with ones from the top of their controller's atlas, starting at your back row going forwards.
    Terraform {
        atlas_replacement => AtlasReplacement::ColumnFromControllers {
            start_at_home: true,
        };
    },
    /// Choose any number of allied sites. Snow rolls forward from them, picking up surface units in its path and carrying them as far as possible. When it stops, they take 3 damage and are disabled until your next turn.
    WhenThePeaksFell {
        allocations: instruction => Carry {
            from: AlliedSites,
            damage: Fixed(3),
            disable: true,
        };
    },
}
