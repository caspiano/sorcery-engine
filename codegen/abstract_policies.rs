//! The binding selects a typed rule table. An exact occurrence is required
//! before projecting any fact. Never infer an operation from its display label.
use super::*;
use crate::declarations::{
    self as d, MinionEntryRuleSpec as EntryRule, MinionTriggerRuleSpec as Trigger,
};

use crate::dsl::movement::{Adjacent, Destination, Subject as Mover};

// This report preserves the native movement encoding. Site lures currently
// use the grouped push path. See the movement cases in the hardcode audit.
pub(super) fn adjacent(t: &mut Vec<Term>, selection: Adjacent, payment: Option<Term>) {
    let destination = match selection.destination {
        Destination::Target(d::Target::WaterSite) => {
            t.push(read(Location, R::Water, Present));
            Scope::AtDestination
        }
        Destination::Here => Scope::Here,
        Destination::Target(other) => panic!("unsupported pull target {other:?}"),
    };
    step(t, selection.subject, Scope::Adjacent, destination, payment);
}

fn step(
    t: &mut Vec<Term>,
    subject: Mover,
    origin: Scope,
    destination: Scope,
    payment: Option<Term>,
) {
    match subject {
        Mover::AbovegroundUnit => t.extend([
            choice(Controller),
            read(Selected, R::Region, Present).at(origin).when("surface"),
        ]),
        Mover::Minion => t.extend([
            read(Selected, R::Type, Present).when("minion affected by sites"),
            read(Selected, R::Location, Observe).at(origin),
            choice(Controller),
        ]),
    }
    t.extend(payment);
    t.extend(forced_step(Selected).map(|term| term.at(destination)));
}

// Exhaustive matches keep new policies from silently falling through. Deferred
// variants remain unknown until their effects can be represented.
pub(super) fn spatial(t: &mut Vec<Term>, slots: &Slots, clause: &str, binding: &str) -> bool {
    match binding {
        "water_flood_rule" => {
            let rule = slots.printed.water_flood.expect("missing flood definition").op;
            flood(t, rule);
        }
        "site_trigger" => {
            use d::SiteTriggerSpec::*;
            let Some(rule) = slots.printed.site_trigger.filter(|r| r.text == clause).map(|r| r.op) else {
                return false;
            };
            match rule {
                ForceStep(movement) => {
                    t.push(read(Source, R::Activation, Absent).when("own turn, unused"));
                    let payment = Some(write(Source, R::Activation, Set).until(Lifetime::Turn));
                    match movement {
                        d::SiteStep::Lure(op) => adjacent(t, op.selection(), payment),
                        d::SiteStep::OnConnectedRivers =>
                            step(t, Mover::Minion, Scope::ConnectedRivers, Scope::Adjacent, payment),
                    }
                }
                ActivateFlyMinionNearby
                | ConnectVoidAdjacency
                | SwapCemeteries
                | ProtectCemetery { .. }
                | FirstAttackUndefendable
                | BlockVoidEntryOnLandSpan
                | BlockEnemyTopBorderGround
                | BlockIncomingProjectiles
                | BanishCemeteryReplacement { .. }
                | BlockGroundEntryIfOccupied
                | DeathsDoorFleeHereWithWard { .. }
                | SummonSkeletonOnNearbyEnemyDrown
                | Departure(_)
                | ConnectBurrowedAlliedSites
                | FreeAirborneDeparture
                | StartOfTurnRevealNearbyMinions
                | ActivateTapFaerieShoot { .. }
                | OnSummonKillNearbyEnemyBeast { .. }
                | OnUndeadEntryPushAnotherOneStep
                | FirstLoneEnemyDiscardOrStrike { .. } => return false,
            }
        }
        "minion_passive" => {
            use d::MinionPassiveSpec::*;
            let Some(rule) = slots.printed.minion_passive.filter(|r| r.text == clause).map(|r| r.op) else {
                return false;
            };
            match rule {
                RestrictSelf(direction) => {
                    let allowed = match direction {
                        d::Direction::Horizontal => Scope::Horizontal,
                        d::Direction::Forward => Scope::Forward,
                    };
                    t.push(
                        write(Source, R::SelfMovement, Prevent)
                            .when("outside allowed direction")
                            .at(allowed)
                            .until(Lifetime::Continuous)
                            .layer(Layer::Restriction),
                    );
                }
                FreeSidewaysMovement
                | FreeUnoccupiedLandMovement
                | FreeWaterMovement
                | LifeCompareCastDiscount { .. }
                | ImmuneToImmobilizeAndDisable
                | ChargeIfDeadSqueakers
                | GenesisSummonAndBlockProjectiles
                | CastAnySiteWithoutEnemies
                | CastAlliedSiteWithEnemy
                | FloodOccupiedSite
                | DestroyWhenStruck
                | UntapAfterStrikingUndead
                | HealNearbyAlliesSurvivingDamage
                | OpponentTurnPowerBonus { .. }
                | PowerPerDeadBeast { .. }
                | ImmuneToBanishDestroyModify
                | SummonToAnySite
                | AirborneWhileWarded
                | DisableAdjacentRestingMinions
                | UntapOnFirstFightEachTurn
                | AttackExcessDamageToSite
                | LoseStealthOnMove
                | GainStealthOnVoidEntry
                | KillEnemiesOnVoidEntry
                | DrawOnFirstCornerEntry
                | ActivateDiscardFireBlast { .. } => return false,
            }
        }
        _ => return false,
    }
    true
}

fn flood(t: &mut Vec<Term>, rule: d::WaterFloodRule) {
    let d::WaterFloodRule {
        diagonal_reach,
        teleport,
        tap_non_submerged,
    } = rule;
    let reach = if diagonal_reach {
        Scope::Nearby
    } else {
        Scope::Adjacent
    };
    tap(t);
    t.extend([
        read(Source, R::Region, Present).when("surface"),
        read(Source, R::Water, Present),
        read(Selected, R::Site, Present)
            .at(reach)
            .when("from connected body of water"),
        choice(Controller),
        write(Location, R::Water, Remove).when("previous flood from this ability"),
        write(Selected, R::Water, Grant)
            .until(Lifetime::UntilReplaced)
            .when("modifiable site"),
    ]);
    if tap_non_submerged {
        t.extend(
            [
                Term::new(
                    Each,
                    Op::UnlessKeyword(sorcery_engine::cards::Keywords::SUBMERGE),
                ),
                write(Each, R::Tapped, Set),
                emit(Each, E::Tap),
                write(Each, R::SkipUntap, Set).until(Lifetime::NextUntap),
            ]
            .map(|term| {
                term.at(Scope::AtDestination)
                    .when("surface minion without active Submerge")
            }),
        );
    }
    if teleport {
        t.extend(
            [
                choice(Controller),
                write(Source, R::Location, Replace).at(Scope::AtDestination),
                emit(Source, E::Entry).branch(Branch::OnArrival),
            ]
            .map(|term| term.when("optional teleport")),
        );
    }
}

fn private(t: &mut Vec<Term>, who: Role) {
    t.extend([
        transfer(Controller, R::Spellbook, R::PrivateSpell, 1),
        Term::new(Controller, Op::Hidden),
        emit(Controller, E::Draw).n(1),
        write(who, R::PrivateSpell, Grant).when("exclusive casting permission"),
    ]);
}
fn discard(t: &mut Vec<Term>, role: Role) {
    t.extend([
        choice(role),
        transfer(role, R::Hand, R::Cemetery, 1),
        emit(role, E::Discard),
    ]);
}
pub(super) fn entry(t: &mut Vec<Term>, rule: EntryRule) {
    use EntryRule::*;
    match rule {
        GenesisSilenceAdjacentSite => {
            select(t, Location);
            target_ward(t, Location, Scope::Adjacent, Branch::Always);
            t.extend([R::Abilities, R::Threshold].map(|r| {
                write(Location, r, Clear)
                    .at(Scope::Adjacent)
                    .until(Lifetime::SourcePresent)
            }));
        }
        GenesisSummonUndyingGhouls { count } => {
            t.push(transfer(Controller, R::Collection, R::Realm, count.into()).when("Ghoul"));
            t.extend(summon(Each).map(|x| x.at(Scope::Here).branch(Branch::PerItem)));
            t.push(
                write(Each, R::Existence, Prevent)
                    .at(Scope::Nearby)
                    .until(Lifetime::SourcePresent)
                    .when("summoned Ghoul death"),
            );
        }
        GenesisTapAdjacentEnemyStepAway | GenesisTapNearbyEnemyDropAll => {
            select(t, Enemy);
            let step = matches!(rule, GenesisTapAdjacentEnemyStepAway);
            let area = if step { Scope::Adjacent } else { Scope::Nearby };
            target_ward(t, Enemy, area, Branch::Always);
            t.extend(
                [write(Enemy, R::Tapped, Set), emit(Enemy, E::Tap)].map(|x| x.at(area)),
            );
            if step {
                t.extend(forced_step(Enemy).map(|x| x.when("one step away")))
            } else {
                t.extend([
                    write(Enemy, R::Equipment, Clear),
                    write(Each, R::Location, Replace).when("dropped cargo at enemy location"),
                ])
            }
        }
        GenesisDiscardSpellDrawSpell => {
            discard(t, Controller);
            t.extend(draw(Controller, 1));
        }
        GenesisSacrificeMinionOrDamage { damage: n } => {
            t.extend([
                choice(Controller),
                emit(Ally, E::Sacrifice),
                write(Ally, R::Existence, Remove),
            ]);
            t.extend(damage(Controller, n.into()).map(|x| x.branch(Branch::Alternative)));
        }
        GenesisTaxOpponentSpells { amount } => t.push(
            write(Opponent, R::CastCost, Add)
                .n(amount)
                .until(Lifetime::NextTurn),
        ),
        GenesisBounceAdjacentEvilMinion => {
            select(t, Selected);
            target_ward(t, Selected, Scope::Adjacent, Branch::Always);
            t.extend([
                read(Selected, R::Type, Present)
                    .at(Scope::Adjacent)
                    .when("Evil minion"),
                transfer(Owner, R::Realm, R::Hand, 1),
            ]);
        }
        EndTurnStrikeAdjacent => {
            select(t, Selected);
            target_ward(t, Selected, Scope::Adjacent, Branch::Always);
            t.push(
                read(Selected, R::Type, Present)
                    .at(Scope::Adjacent)
                    .when("minion"),
            );
            random(t);
            t.extend([
                emit(Source, E::Strike).at(Scope::Adjacent),
                emit(Selected, E::Damage).range(1, Some(6)),
                write(Selected, R::Damage, Add),
            ]);
        }
        TransformAllyWithSubmerge { mana_cost } => {
            t.extend([
                read(Controller, R::Hand, Present).when("source occurrence"),
                read(Ally, R::Keyword, Present).when("Submerge"),
                choice(Controller),
                read(Controller, R::Mana, AtLeast).n(mana_cost),
                write(Controller, R::Mana, Spend).n(mana_cost),
                write(Controller, R::Hand, Remove)
                    .n(1)
                    .when("source occurrence consumed"),
                write(Ally, R::Form, Replace).when("source card supplies the new form"),
                emit(Ally, E::Transform),
            ]);
        }
        TapNearbySummon => t.extend([
            Term::new(Each, Op::Listen(E::Summoned))
                .at(Scope::Nearby)
                .when("another minion"),
            write(Each, R::Tapped, Set)
                .at(Scope::Nearby)
                .when("another minion summoned while source enabled"),
        ]),
        UntapOnAttackKill => t.extend([
            Term::new(Enemy, Op::Listen(E::Death))
                .when("enemy minion killed by source as attacker"),
            read(Source, R::SkipUntap, Observe),
            write(Source, R::Tapped, Clear).when("credited attacker eligible to untap"),
        ]),
        SummonSkeletonOnKill => {
            t.push(Term::new(Enemy, Op::Listen(E::Death)).when("source credited as killer"));
            t.extend(summon(Each).map(|term| {
                term.at(Scope::AtDestination)
                    .when("Skeleton at death location and region")
            }));
        }
    }
}
pub(super) fn trigger(t: &mut Vec<Term>, rule: Trigger) {
    use Trigger::*;
    match rule {
        GenesisPrivateSpell => {
            t.extend([
                choice(Controller),
                read(Ally, R::Existence, Present).when("other minion"),
            ]);
            private(t, Ally);
        }
        GenesisStepThenStrikeEnemies => {
            t.extend(movement(Source));
            t.push(
                emit(Source, E::Strike)
                    .at(Scope::AtDestination)
                    .when("each enemy here"),
            );
        }
        GenesisStrikeOrWardNearbyAvatar => t.extend([
            choice(Controller),
            read(Selected, R::Type, Present)
                .at(Scope::Nearby)
                .when("Avatar"),
            emit(Source, E::Strike),
            write(Selected, R::Ward, Set).branch(Branch::Alternative),
        ]),
        GenesisBanishFromOneCemetery { count } => t.extend([
            choice(Controller),
            transfer(Owner, R::Cemetery, R::Banished, count.into()).when("one cemetery"),
        ]),
        GenesisStrikeAvatarUnlessDiscard => {
            discard(t, Controller);
            t.push(
                emit(Source, E::Strike)
                    .branch(Branch::Alternative)
                    .when("own Avatar"),
            );
        }
        GenesisMayReturnMinionDiedThisTurn => t.extend([
            choice(Controller),
            transfer(Controller, R::Cemetery, R::Hand, 1)
                .when("minion died this turn")
                .branch(Branch::Optional),
        ]),
        GenesisBanishBecomeDemon { count, power_bonus } => t.extend([
            choice(Controller),
            Term::new(Owner, Op::Transfer(R::Cemetery, R::Banished)).range(0, Some(count.into())),
            write(Source, R::Type, Grant)
                .when("banished Demon")
                .until(Lifetime::Permanent),
            write(Source, R::Power, Add)
                .n(power_bonus)
                .when("banished Demon")
                .until(Lifetime::Permanent),
        ]),
        GenesisMayDamageAdjacent { damage: n } => {
            select(t, Selected);
            target_ward(t, Selected, Scope::Adjacent, Branch::Optional);
            t.extend(
                damage(Selected, n.into()).map(|x| x.at(Scope::Adjacent).branch(Branch::Optional)),
            );
        }
        EndTurnBanishTwoReturnOneFromThree => t.extend([
            choice(Controller),
            read(Controller, R::Cemetery, AtLeast).n(3).when("minions"),
            transfer(Controller, R::Cemetery, R::Banished, 2).branch(Branch::Optional),
            transfer(Controller, R::Cemetery, R::Hand, 1).branch(Branch::Success),
        ]),
        RevealTransformAlliedMortal => t.extend([
            read(Controller, R::Threshold, AtLeast).n(1).when("Air"),
            read(Controller, R::Threshold, AtLeast).n(1).when("Water"),
            read(Controller, R::Hand, Present).when("source occurrence"),
            read(Ally, R::Type, Present).when("allied Mortal"),
            choice(Controller),
            Term::new(Controller, Op::Reveal).when("source occurrence"),
            write(Controller, R::Hand, Remove)
                .n(1)
                .when("source occurrence consumed"),
            write(Ally, R::Form, Replace).when("source card supplies the new form"),
            emit(Ally, E::Transform),
        ]),
        CompelEnemyAttack | MustAttackUnit => {
            let role = if rule == CompelEnemyAttack {
                Enemy
            } else {
                Source
            };
            let condition = if rule == CompelEnemyAttack {
                "enemy minion can legally attack source"
            } else {
                "source can legally attack a unit"
            };
            t.extend([
                read(role, R::Attack, Observe).when(condition),
                write(role, R::Attack, Prevent)
                    .when("prevent alternatives while an obligatory attack is legal")
                    .when(condition)
                    .layer(Layer::Restriction),
            ]);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optional_damage_and_banish_limits_are_independent() {
        for n in 1..=u8::MAX {
            let mut terms = vec![];
            trigger(
                &mut terms,
                Trigger::GenesisMayDamageAdjacent { damage: n.into() },
            );
            let request = terms.iter().find(|x| x.op == Op::Emit(E::Damage)).unwrap();
            assert_eq!(request.branch, Branch::Optional);
            assert_eq!(request.scope, Scope::Adjacent);
            assert_eq!(
                request.quantity,
                Some(Bounds {
                    min: n.into(),
                    max: Some(n.into())
                })
            );
            terms.clear();
            trigger(
                &mut terms,
                Trigger::GenesisBanishBecomeDemon {
                    count: n,
                    power_bonus: 2,
                },
            );
            let transfer = terms
                .iter()
                .find(|x| matches!(x.op, Op::Transfer(R::Cemetery, R::Banished)))
                .unwrap();
            assert_eq!(
                transfer.quantity,
                Some(Bounds {
                    min: 0,
                    max: Some(n.into())
                })
            );
            let power = terms
                .iter()
                .find(|x| x.op == Op::Write(R::Power, Add))
                .unwrap();
            assert_eq!(
                power.quantity,
                Some(Bounds {
                    min: 2,
                    max: Some(2)
                })
            );
            assert_eq!(power.duration, Lifetime::Permanent);
            assert!(!power.conditions.is_empty());
        }
    }
}
