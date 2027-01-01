//! Local spell effects. Each alternative is conditioned on successful settlement.
//! Death and arrival reactions are linked by events, not inlined recursively.
use super::super::magic::ops::{DamageArea, MagicRule as M, Prelude, Sites};
use super::*;

pub(super) fn ward(t: &mut Vec<Term>) {
    t.extend([
        read(Selected, R::Ward, Observe),
        write(Selected, R::Ward, Clear)
            .when("hostile ward replaces the effect")
            .branch(Branch::Alternative),
    ]);
}

/// Destruction of a site, aura or artifact does not settle a minion death.
pub(super) fn destroy_nonunits(t: &mut Vec<Term>, scope: Scope, filter: &str) {
    departure(t, Each, scope, filter, R::Cemetery);
}

pub(super) fn remove(t: &mut Vec<Term>, scope: Scope, filter: &str, destination: R) {
    departure(t, Each, scope, filter, destination);
    if destination == R::Cemetery {
        t.push(emit(Each, E::Death).when("minion death settles")
            .at(scope).when(filter).branch(Branch::PerItem));
    }
}

/// Destroys the one card a player chose, which may be a minion.
pub(super) fn destroy_chosen(t: &mut Vec<Term>, scope: Scope, filter: &str) {
    departure(t, Selected, scope, filter, R::Cemetery);
    t.push(emit(Selected, E::Death).when("minion death settles").at(scope).when(filter));
}

fn departure(t: &mut Vec<Term>, who: Role, scope: Scope, filter: &str, destination: R) {
    let branch = if who == Each { Branch::PerItem } else { Branch::Always };
    let item = |x: Term| x.at(scope).when(filter).branch(branch);
    t.extend(
        [
            read(who, R::Location, Observe),
            read(who, R::Type, Observe),
            write(who, R::Existence, Remove),
            read(who, R::Owner, Observe),
            transfer(Owner, R::Realm, destination, 1).when("non-token"),
        ]
        .map(item),
    );
    if destination == R::Cemetery {
        t.push(item(emit(who, E::Destroy)));
    }
}

#[test]
fn only_destruction_with_minion_subjects_can_announce_death() {
    let mut t = vec![];
    destroy_nonunits(&mut t, Scope::AtDestination, "artifacts");
    assert!(t.iter().any(|x| x.op == Op::Emit(E::Destroy)));
    assert!(!t.iter().any(|x| x.op == Op::Emit(E::Death)));
    remove(&mut t, Scope::AtDestination, "minions", R::Hand);
    assert!(!t.iter().any(|x| x.op == Op::Emit(E::Death)));
    remove(&mut t, Scope::AtDestination, "minions", R::Cemetery);
    assert_eq!(t.iter().filter(|x| x.op == Op::Emit(E::Death)).count(), 1);
}

fn draw_per_item(t: &mut Vec<Term>, condition: &str) {
    t.extend(zones::pile_choice(1).map(|x| x.branch(Branch::PerItem).when(condition)));
}

pub(super) fn spell(
    t: &mut Vec<Term>,
    selector: Option<crate::dsl::selection::Selection<crate::declarations::Target>>,
    rule: M,
) {
    if let Some(selection) = selector {
        if selection.targeted() {
            select(t, Selected);
        } else {
            t.push(choice(Controller));
        }
        let target = selection.subject();
        t.push(read(Selected, R::Location, Observe).when(format!("legal {target:?}")));
        if super::super::magic::targets_ground(selector) {
            t.extend([
                read(Location, R::Ward, Observe).at(Scope::AtDestination),
                write(Location, R::Ward, Clear)
                    .at(Scope::AtDestination)
                    .when("hostile site Ward protects site or location")
                    .branch(Branch::Alternative),
            ]);
        }
    }
    let dest = Scope::AtDestination;
    match rule {
        M::Damage {
            area,
            amount,
            before,
        } => {
            match before {
                Prelude::NoChange => {}
                Prelude::DestroyBelow => remove(t, Scope::Realm, "below sites", R::Cemetery),
                Prelude::DisableHere => t.push(
                    write(Each, R::Disabled, Set)
                        .when("modifiable minions")
                        .at(Scope::Here)
                        .until(Lifetime::NextTurn),
                ),
            }
            let (scope, filter) = match area {
                DamageArea::OthersAtTarget => (dest, "other units near caster or allied Dragon"),
                DamageArea::SurfaceMinions => (Scope::Realm, "minions above sites"),
                DamageArea::MinionsHere => (Scope::Here, "minions"),
            };
            t.extend(
                damage(Each, amount.into())
                    .map(|x| x.at(scope).when(filter).branch(Branch::PerItem)),
            );
        }
        M::Summon { token, sites } => {
            let (scope, guard) = match sites {
                Sites::NearAvatar => (Scope::Nearby, "site near allied Avatar"),
                Sites::BorderingEnemy => (Scope::Realm, "allied site bordering enemy site"),
            };
            t.extend([
                read(Location, R::Site, Present).at(scope),
                read(Location, R::Control, Observe).when(guard),
            ]);
            t.extend(summon(Ally).map(|x| {
                x.at(scope)
                    .when(format!("{token:?} per {guard}"))
                    .branch(Branch::PerItem)
            }));
        }
        M::DrawPerUniqueAlly | M::DrawPerAlliedMinionRarity => {
            t.push(read(Ally, R::Type, Observe).when("rarity"));
            draw_per_item(
                t,
                if rule == M::DrawPerUniqueAlly {
                    "per Unique ally"
                } else {
                    "per distinct allied minion rarity"
                },
            );
        }
        M::WardAlliesAtTargetSite => t.extend([
            read(Location, R::Water, Present),
            write(Ally, R::Ward, Set).at(dest).when("minions"),
        ]),
        M::KillMinionsAtTargetWaterSite => {
            t.push(read(Location, R::Water, Present));
            remove(t, dest, "minions occupying water site", R::Cemetery);
        }
        M::RemoveAtLocation {
            tribe,
            banish,
            destroy_artifacts,
        } => {
            remove(
                t,
                dest,
                &format!("{tribe:?} minions"),
                if banish { R::Banished } else { R::Cemetery },
            );
            if destroy_artifacts {
                destroy_nonunits(t, dest, "artifacts");
            }
        }
        M::BanishFireMinionsAndAurasAtTarget => {
            remove(t, dest, "Fire minions and auras", R::Banished)
        }
        M::DestroyAllAtTargetSite => remove(t, dest, "minions, artifacts and auras", R::Cemetery),
        M::BounceMinionsAndArtifactsAtTargetSite => {
            remove(t, dest, "minions and artifacts", R::Hand)
        }
        M::KillAllMinionsByType { tribe } => {
            remove(t, Scope::Realm, &format!("{tribe:?} minions"), R::Cemetery)
        }
        M::DestroyEverything | M::DestroyUniqueOrElite => {
            let filter = if rule == M::DestroyEverything {
                "all non-Avatar permanents"
            } else {
                "Unique or Elite permanents"
            };
            remove(t, Scope::Realm, filter, R::Cemetery);
            t.push(
                write(Location, R::Site, Replace)
                    .when(filter)
                    .when("rubble on destruction"),
            );
        }
        M::BanishNearbyEvil => remove(t, Scope::Nearby, "minions treated as Evil", R::Banished),
        M::BanishNearbySpiritsAndAurasDrawEach => {
            remove(t, Scope::Nearby, "Spirit minions and auras", R::Banished);
            t.extend(draw(Controller, 1).map(|x| {
                x.branch(Branch::PerItem).when("each successfully banished object")
            }));
        }
        M::FreezeTargetMinion | M::SleepTargetMinion => {
            ward(t);
            let disable =
                write(Selected, R::Disabled, Set).when("modifiable minion without hostile Ward");
            if rule == M::SleepTargetMinion {
                t.extend([
                    disable.until(Lifetime::UntilReplaced),
                    Term::new(Selected, Op::Listen(E::Damage)),
                    write(Selected, R::Disabled, Clear)
                        .when("damage taken ends sleep only")
                        .branch(Branch::Delayed),
                ]);
            } else {
                t.push(disable.until(Lifetime::NextTurn).at(Scope::Nearby));
            }
        }
        M::FreezeNearbyEnemies => t.push(
            write(Enemy, R::Disabled, Set)
                .at(Scope::Nearby)
                .until(Lifetime::NextTurn)
                .when("modifiable minions"),
        ),
        M::FullyHealBothAvatars => t.push(
            write(Each, R::Life, Add)
                .range(0, None)
                .when("Avatar up to maximum"),
        ),
        M::ReturnFromDeathsDoor { life } => t.extend([
            write(Controller, R::Life, Set).n(life),
            write(Controller, R::DeathsDoor, Clear).when("exit Death's Door"),
        ]),
        M::GainManaPerAlliedSpellcasterHere { mana_per_caster } => t.extend([
            read(Ally, R::Keyword, Observe).at(Scope::Here),
            write(Controller, R::Mana, Add)
                .n(mana_per_caster as i32)
                .until(Lifetime::Turn)
                .branch(Branch::PerItem)
                .when("per allied Spellcaster including Avatar here"),
        ]),
        M::HealAlliesByWaterBodySize => t.extend([
            read(Ally, R::Location, Observe),
            read(Location, R::Water, Observe),
            write(Ally, R::Life, Add)
                .range(0, None)
                .when("Avatar's water body size"),
            write(Ally, R::Damage, Remove)
                .range(0, None)
                .when("minion's water body size"),
        ]),
        M::BuffEvilSpellcasterSpiritAllies { power_bonus } => {
            t.extend([
                read(Ally, R::Type, Observe),
                read(Ally, R::Keyword, Observe),
            ]);
            t.extend(
                [
                    write(Ally, R::Keyword, Grant).when("Airborne"),
                    write(Ally, R::Power, Add).n(power_bonus),
                ]
                .map(|x| {
                    x.when("modifiable Evil, Spellcaster or Spirit ally")
                        .until(Lifetime::Turn)
                }),
            );
        }
        M::ShuffleTargetMinionIntoSpellbook => {
            ward(t);
            t.extend([
                read(Selected, R::Owner, Observe),
                write(Selected, R::Existence, Remove).when("occupies allied site, Ward passed"),
                transfer(Owner, R::Realm, R::Spellbook, 1).when("non-token"),
                write(Owner, R::DeckOrder, Reorder).when("card returned"),
            ]);
            random(t);
        }
    }
}

fn strike_site(t: &mut Vec<Term>) {
    t.extend([
        read(Ally, R::Disabled, Absent),
        read(Ally, R::Power, Observe),
        read(Location, R::Site, Present),
        write(Location, R::Ward, Clear).when("positive strike on warded site"),
        emit(Location, E::Damage)
            .range(1, None)
            .when("positive ally attack"),
        write(Any, R::Life, Remove)
            .range(0, None)
            .when("site controller after Ward and redirects"),
    ]);
}

/// A plan can span several printed instructions. Bind only the step named
/// by the occurrence, so a caster permission cannot also deal damage.
pub(super) fn plan(t: &mut Vec<Term>, key: &str, rule: SpellPlan) -> bool {
    use SpellPlan::*;
    match (rule, key) {
        (DamageNearbyMinion { any_ally, .. } | StrikeAdjacentEnemy { any_ally, .. }, "Cast/0") => {
            t.push(read(Source, R::Abilities, Present).when(if any_ally {
                "caster=AnyAlly"
            } else {
                "caster=Spellcaster"
            }));
        }
        (StrikeAdjacentEnemy { banish_evil, .. }, "Cast/1") => {
            select(t, Selected);
            ward(t);
            let condition = if banish_evil {
                "unless replaced by banishment"
            } else {
                "legal strike"
            };
            t.extend(
                [
                    read(Source, R::Power, Observe),
                    read(Enemy, R::Location, Present),
                    emit(Source, E::Strike),
                    emit(Enemy, E::Damage).range(0, None),
                    write(Enemy, R::Damage, Add).range(0, None),
                    emit(Enemy, E::Death).branch(Branch::Success),
                ]
                .map(|x| x.at(Scope::Adjacent).when(condition)),
            );
        }
        (
            StrikeAdjacentEnemy {
                banish_evil: true, ..
            },
            "Cast/2",
        ) => t.extend([
            read(Enemy, R::Type, Observe).when("Evil minion"),
            transfer(Enemy, R::Realm, R::Banished, 1)
                .branch(Branch::Alternative)
                .when("evil"),
        ]),
        (AllyPowerThisTurn { power }, "Cast/0") => t.extend([
            choice(Controller),
            write(Ally, R::Power, Add).n(power).until(Lifetime::Turn),
        ]),
        (StealthAlliedMinions { .. }, "Cast/0") => {
            t.push(write(Ally, R::Stealth, Set).branch(Branch::PerItem))
        }
        (StealthAlliedMinions { draw: n }, "Cast/1") => t.extend(draw(Controller, n.into())),
        (RedirectNearbyAlliesUntilNextTurn { ward: true }, "Cast/0") => {
            t.extend([choice(Controller), write(Ally, R::Ward, Set)])
        }
        (RedirectNearbyAlliesUntilNextTurn { .. }, "Cast/1") => t.push(
            write(Ally, R::Damage, Replace)
                .layer(Layer::Replacement)
                .at(Scope::Nearby)
                .until(Lifetime::NextTurn),
        ),
        (DestroyOwnedOrControlledThenExplode { .. }, "Cast/0") => {
            t.extend([
                choice(Controller),
                read(Selected, R::Owner, Observe),
                read(Selected, R::Control, Observe),
                read(Selected, R::Location, Observe).when("last location"),
            ]);
            destroy_chosen(t, Scope::AtDestination, "chosen owned or controlled minion or artifact");
        }
        (DestroyOwnedOrControlledThenExplode { damage: n }, "Cast/1") => {
            t.extend(damage(Each, n.into()).map(|x| {
                x.at(Scope::AtDestination)
                    .when("occupants at captured location")
            }));
        }
        (
            EnemySurfaceMinions {
                cemetery_then_banish: true,
                ..
            }
            | StepAlliedMinion {
                cemetery_then_banish: true,
            },
            "Cast/1",
        ) => t.extend([
            read(Controller, R::Cemetery, Present),
            choice(Controller).branch(Branch::Optional),
            emit(Controller, E::Cast).when("cast from cemetery"),
            transfer(Controller, R::Cemetery, R::Banished, 1).branch(Branch::Delayed),
        ]),
        (EnemySurfaceMinions { damage: n, .. }, "Cast/0") => t.extend(
            damage(Enemy, n.into()).map(|x| x.when("surface minions").branch(Branch::PerItem)),
        ),
        (StepAlliedMinion { .. }, "Cast/0") => {
            t.push(choice(Controller));
            t.extend(movement(Ally).map(|x| x.at(Scope::Adjacent).when("one legal minion step")));
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod plan_tests {
    use super::*;
    use SpellPlan::*;

    #[test]
    fn permissions_cannot_claim_later_effects() {
        for rule in [
            DamageNearbyMinion {
                any_ally: true,
                damage: 5,
            },
            StrikeAdjacentEnemy {
                any_ally: true,
                banish_evil: true,
            },
        ] {
            let mut t = vec![];
            assert!(plan(&mut t, "Cast/0", rule));
            assert_eq!(t.len(), 1);
            assert_eq!(t[0].op, read(Source, R::Abilities, Present).op);
            assert!(t[0].conditions.iter().any(|c| c == "caster=AnyAlly"));
        }
    }

    #[test]
    fn optional_steps_follow_executable_operands() {
        for enabled in [false, true] {
            let mut t = vec![];
            assert_eq!(
                plan(
                    &mut t,
                    "Cast/2",
                    StrikeAdjacentEnemy {
                        any_ally: true,
                        banish_evil: enabled
                    }
                ),
                enabled
            );
            let mut t = vec![];
            assert_eq!(
                plan(
                    &mut t,
                    "Cast/1",
                    StepAlliedMinion {
                        cemetery_then_banish: enabled
                    }
                ),
                enabled
            );
            assert_eq!(t.iter().any(|x| matches!(x.op, Op::Transfer(..))), enabled);
        }
        let mut t = vec![];
        assert!(plan(&mut t, "Cast/1", StealthAlliedMinions { draw: 4 }));
        assert_eq!(t, draw(Controller, 4));
    }
}

pub(super) fn immediate(t: &mut Vec<Term>, target: crate::declarations::Target, op: Immediate) {
    if target == crate::declarations::Target::Opponent {
        t.extend([
            read(Opponent, R::Targetable, Present),
            read(Opponent, R::Ward, Observe),
            write(Opponent, R::Ward, Clear).branch(Branch::Alternative),
        ]);
    }
    use Immediate::*;
    match op {
        WardAndTransformSite { form } | StrikeAndTransformSite { form } => {
            t.extend([
                choice(Controller),
                read(Ally, R::Location, Observe),
                read(Location, R::Site, Present),
            ]);
            if matches!(op, WardAndTransformSite { .. }) {
                t.push(write(Location, R::Ward, Set));
            } else {
                t.push(read(Ally, R::Type, Present).when("Evil"));
                strike_site(t);
            }
            let ground = form;
            t.extend([
                read(Controller, R::Collection, Present).when(ground),
                choice(Controller).when(ground).branch(Branch::Optional),
                transfer(Owner, R::Realm, R::Banished, 1)
                    .when("former physical site on transformation")
                    .branch(Branch::Success),
                transfer(Controller, R::Collection, R::Realm, 1)
                    .when(ground)
                    .branch(Branch::Success),
                write(Location, R::Form, Replace)
                    .when(ground)
                    .branch(Branch::Success),
                emit(Location, E::Transform)
                    .when(ground)
                    .branch(Branch::Success),
            ]);
        }
        NextStrikeDamageBonus { stacks } => {
            t.extend([
                Term::new(Ally, Op::Listen(E::Strike)).until(Lifetime::Turn),
                write(Ally, R::Damage, Multiply)
                    .n(1i32 << stacks.min(10))
                    .until(Lifetime::Turn)
                    .when("next unit strike batch, combined exponent capped at ten"),
            ]);
        }
        TriggerDeathriteStealthAndDraw { draw: n } => {
            t.extend([
                choice(Controller),
                read(Ally, R::Abilities, Observe).when("minion Deathrite"),
                emit(Ally, E::Deathrite),
                write(Ally, R::Stealth, Set)
                    .when("same minion still present and modifiable after Deathrite"),
            ]);
            t.extend(draw(Controller, n.into()));
        }
        DamagePullAndDraw { damage: n, draw: d } => {
            select(t, Selected);
            ward(t);
            t.push(read(Location, R::Water, Present).at(Scope::Adjacent));
            t.extend(
                damage(Selected, n.into())
                    .map(|x| x.when("minion above or below site, Ward passed")),
            );
            t.extend(movement(Selected).map(|x| {
                x.at(Scope::Here)
                    .when("legal forced relocation after damage")
            }));
            zones::declared_draw(t, d);
        }
        NextStrikeHealsAndDraw { draw: d } => {
            t.extend([
                choice(Controller),
                read(Ally, R::Existence, Present),
                Term::new(Ally, Op::Listen(E::Strike)).until(Lifetime::Turn),
                read(Secondary, R::Damage, Observe),
                write(Controller, R::Life, Add)
                    .range(0, None)
                    .when("next chosen ally strike damage")
                    .until(Lifetime::Turn)
                    .branch(Branch::Delayed),
            ]);
            t.extend(draw(Controller, d.into()));
        }
        StrikeSiteAndDamageNearby { damage: n } => {
            t.push(choice(Controller));
            strike_site(t);
            t.extend(damage(Each, n.into()).map(|x| {
                x.at(Scope::Nearby)
                    .when("other units occupying non-rubble sites, simultaneous")
                    .branch(Branch::PerItem)
            }));
        }
        DealOuterVoidSpellsKeepVoidwalkOrMonster => {
            t.extend([
                read(Location, R::Site, Absent).when("outer columns"),
                read(Controller, R::Spellbook, Present).at(Scope::Top),
                Term::new(Controller, Op::Reveal).at(Scope::Top).branch(Branch::PerItem),
                emit(Controller, E::Reveal).at(Scope::Top).branch(Branch::PerItem),
                read(Selected, R::Type, Observe),
                read(Selected, R::Keyword, Observe),
                transfer(Controller, R::Spellbook, R::Hand, 1)
                    .when("Voidwalk minion or Monster per outer void, draw allowed")
                    .branch(Branch::PerItem),
                emit(Controller, E::Draw).n(1).branch(Branch::PerItem)
                    .when("eligible spell drawn face up"),
                transfer(Controller, R::Spellbook, R::Banished, 1)
                    .when("other spell per outer void or draw prevented")
                    .branch(Branch::PerItem)
                    .branch(Branch::Alternative),
            ]);
        }
        StealMinionWhileStealthed => {
            select(t, Selected);
            ward(t);
            t.extend([
                write(Selected, R::Tapped, Set).when("unwarded enemy minion"),
                write(Selected, R::Stealth, Set).when("modifiable and unwarded"),
                read(Selected, R::Control, Observe),
                read(Selected, R::Stealth, Present),
                write(Selected, R::Control, Replace)
                    .until(Lifetime::UntilReplaced)
                    .when(
                        "modifiable and unwarded, restore previous controller on loss of Stealth",
                    ),
            ]);
        }
        SubmergeOrPullToVoid | SubmergeTargetMinion => {
            select(t, Selected);
            ward(t);
            if op == SubmergeOrPullToVoid {
                t.extend([
                    choice(Controller),
                    read(Location, R::Site, Absent)
                        .at(Scope::Adjacent)
                        .branch(Branch::Alternative),
                    write(Selected, R::Region, Replace)
                        .when("pull to adjacent void")
                        .branch(Branch::Alternative),
                ]);
            } else {
                t.push(read(Ally, R::Location, Observe).at(Scope::Nearby));
            }
            t.extend([
                read(Location, R::Water, Present),
                write(Selected, R::Region, Replace).when("underwater"),
            ]);
            let relocated = |x: Term| x.when("Ward passed and forced relocation legal");
            // Submerging keeps the minion on its square. Only the pull changes that.
            if op == SubmergeOrPullToVoid {
                t.push(relocated(write(Selected, R::Location, Replace)).branch(Branch::Alternative));
            }
            t.extend([emit(Selected, E::Move), emit(Selected, E::Entry).branch(Branch::OnArrival)].map(relocated));
        }
        AvatarUndefendableAndDrawOnAttack => {
            select(t, Selected);
            ward(t);
            t.extend([
                write(Selected, R::Defence, Prevent)
                    .until(Lifetime::Turn)
                    .when("unwarded Avatar, cannot defend attacks"),
                Term::new(Selected, Op::Listen(E::Attack)).until(Lifetime::Turn),
            ]);
            t.extend(zones::pile_choice(1).map(|x| {
                x.when("each attack on that Avatar")
                    .until(Lifetime::Turn)
                    .branch(Branch::Delayed)
            }));
        }
        DrawPerDistinctNearbyUndeadOrInstrument => {
            t.push(read(Each, R::Type, Observe).at(Scope::Nearby));
            draw_per_item(t, "per distinct nearby Undead or Instrument name");
        }
        EmpowerAlliesThisTurn { power } => {
            t.extend(
                [
                    write(Ally, R::Power, Add).n(power),
                    write(Ally, R::Keyword, Grant).when("Charge"),
                    write(Ally, R::Disabled, Prevent),
                    write(Ally, R::Abilities, Prevent).when("prevent silence"),
                    write(Ally, R::Movement, Grant).when("prevent immobilisation"),
                ]
                .map(|x| x.until(Lifetime::Turn)),
            );
        }
        TargetDrawsAndTakesMaxCost { draw: count } => {
            select(t, Selected);
            ward(t);
            t.extend([
                read(Selected, R::Control, Observe),
                Term::new(Selected, Op::Transfer(R::Spellbook, R::Hand))
                    .range(0, Some(count as i32))
                    .when("draw succeeds before deck exhaustion or draw restriction"),
                Term::new(Selected, Op::Reveal)
                    .range(0, Some(count as i32))
                    .when("drawn spells only"),
                emit(Selected, E::Reveal).range(0, Some(count as i32)),
                emit(Selected, E::Draw).range(0, Some(count as i32)),
                read(Secondary, R::CastCost, Observe)
                    .when("printed cost of each transferred spell"),
                emit(Selected, E::Damage)
                    .range(1, None)
                    .when("maximum cost if positive"),
                write(Selected, R::Damage, Add).range(0, None),
                emit(Selected, E::Death).branch(Branch::Success),
            ]);
        }
        PreventPerNearbyAlly { reduction } => t.extend([
            read(Ally, R::Location, Observe).at(Scope::Nearby),
            write(Ally, R::Damage, Prevent)
                .n(reduction)
                .branch(Branch::PerItem)
                .when("per other nearby ally of recipient")
                .until(Lifetime::NextTurn)
                .layer(Layer::Replacement),
        ]),
        AllyStrikesEachEnemyHere => t.extend([
            choice(Controller),
            read(Enemy, R::Location, Observe).at(Scope::Here),
            read(Ally, R::Power, Observe),
            emit(Ally, E::Strike)
                .at(Scope::Here)
                .branch(Branch::PerItem),
            emit(Enemy, E::Damage)
                .range(0, None)
                .branch(Branch::PerItem),
            write(Enemy, R::Damage, Add)
                .range(0, None)
                .branch(Branch::PerItem),
            emit(Enemy, E::Death).branch(Branch::Success),
        ]),
        SnatchNearbyArtifact => {
            select(t, Selected);
            t.extend([
                read(Selected, R::Type, Present)
                    .when("carryable artifact")
                    .at(Scope::Nearby),
                read(Source, R::Location, Observe),
                write(Source, R::Equipment, Set),
                write(Selected, R::Location, Replace).at(Scope::Here),
            ]);
        }
        ExchangeLifeTotals => {
            t.extend([
                read(Each, R::Life, Observe),
                read(Each, R::DeathsDoor, Observe),
                write(Each, R::Life, Replace).when("exchange without increasing life on Death's Door"),
                write(Each, R::DeathsDoor, Set).when("arrive at zero life"),
            ]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_targeted_locations_depend_on_targetability_and_site_ward() {
        use crate::declarations::Target::LocationWithinTwoSteps;
        use crate::dsl::selection::Selection::{Choose, Target};
        let removal = M::RemoveAtLocation {
            tribe: super::super::super::magic::ops::Tribe::Undead,
            banish: false,
            destroy_artifacts: true,
        };
        for (selector, guarded) in [
            (Target(LocationWithinTwoSteps), true),
            (Choose(LocationWithinTwoSteps), false),
        ] {
            let mut terms = vec![];
            spell(&mut terms, Some(selector), removal);
            for op in [
                read(Selected, R::Targetable, Present).op,
                write(Location, R::Ward, Clear).op,
            ] {
                assert_eq!(terms.iter().any(|t| t.op == op), guarded);
            }
            assert!(terms.iter().any(|x| x.op == Op::Transfer(R::Realm, R::Cemetery)));
        }
    }

    #[test]
    fn removal_distinguishes_banishment_and_death() {
        let mut t = vec![];
        spell(
            &mut t,
            None,
            M::RemoveAtLocation {
                tribe: super::super::super::magic::ops::Tribe::Undead,
                banish: true,
                destroy_artifacts: false,
            },
        );
        assert!(
            t.iter()
                .any(|x| x.op == Op::Transfer(R::Realm, R::Banished))
        );
        assert!(!t.iter().any(|x| x.op == Op::Emit(E::Death)));
    }
    #[test]
    fn generated_immediate_rules_keep_declared_operands() {
        for n in [1, 3, 5] {
            for (rule, op) in [
                (Immediate::EmpowerAlliesThisTurn { power: n }, write(Ally, R::Power, Add).op),
                (Immediate::PreventPerNearbyAlly { reduction: n }, write(Ally, R::Damage, Prevent).op),
            ] {
                let mut terms = vec![];
                immediate(&mut terms, crate::declarations::Target::None, rule);
                let term = terms.iter().find(|t| t.op == op).unwrap();
                assert_eq!(term.quantity.unwrap().min, i32::from(n));
                assert!(rule.emit().contains(&format!(": {n} ")));
            }
        }
    }

    #[test]
    fn pulls_keep_damage_and_draw_independent() {
        let mut t = vec![];
        immediate(&mut t, crate::declarations::Target::None, Immediate::DamagePullAndDraw { damage: 6, draw: 2 });
        let index = |op, n| {
            t.iter()
                .position(|x| x.op == op && x.quantity.map(|q| q.min) == n)
                .unwrap()
        };
        assert!(index(Op::Emit(E::Damage), Some(6)) < index(Op::Emit(E::Move), None));
        assert!(index(Op::Emit(E::Move), None) < index(Op::Emit(E::Draw), Some(2)));
    }
}
