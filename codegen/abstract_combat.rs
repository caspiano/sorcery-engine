//! Abstract combat facts are lowered once per bound occurrence. No simulation state.
use self::core::ops::EncounterGenesis;
use super::super::encounter_rule::ops::EncounterRule;
use super::*;
use crate::declarations::{self as d, CombatRuleSpec as Combat};

fn scoped(diagonal: bool) -> Scope {
    if diagonal {
        Scope::Nearby
    } else {
        Scope::Adjacent
    }
}
fn listener_of(role: Role, e: E) -> Term {
    Term::new(role, Op::Listen(e))
}
fn continuous(term: Term) -> Term {
    term.until(Lifetime::Continuous)
}
pub(super) fn project(t: &mut Vec<Term>, c: &Card, slots: &Slots, key: &str, binding: &str) -> Option<bool> {
    Some(match binding {
        "encounter_rule" => encounter(t, key, slots.encounter?.1),
        "encounter_genesis" => genesis(t, core::rule(c, key, core::ENCOUNTER_GENESIS)?),
        "combat_rule" => combat(t, slots.printed.combat?.op),
        "site_defence" => {
            let core::ops::SiteDefence::PreventEnemyDestruction { diagonal } =
                core::rule(c, key, core::SITE_DEFENCE)?;
            t.extend([
                read(Opponent, R::Control, Observe).when("destroying player"),
                continuous(
                    write(Location, R::Site, Prevent)
                        .at(scoped(diagonal))
                        .when("opponent destruction only")
                        .layer(Layer::Restriction),
                ),
            ]);
            true
        }
        "strike_damage_heals" | "attack_trigger" | "steps_after_ranged_strike" => {
            let (_, rule) = slots.strikes.iter().copied().find(|(_, r)| r.method() == binding)?;
            strike(t, rule)
        }
        "strike_rider" => rider(t, core::rule(c, key, core::STRIKE_RIDER)?),
        "area_damage" => area(t, core::rule(c, key, core::AREA_DAMAGE)?),
        "trap_damage" => trap(t, slots.damage_trap?.1),
        "sentinel_trap_damage" => {
            let n = slots.printed.sentinel_trap?.op;
            t.push(read(Source, R::Equipment, Absent).when("uncarried at each turn end"));
            t.push(read(Source, R::Location, Observe).when("facing and current region"));
            hit(t, Each, n, Scope::Adjacent, "units at location faced");
            t.push(
                read(Source, R::Existence, Present)
                    .branch(Branch::Delayed)
                    .when(
                        "facing only, rotate clockwise 90 degrees after hit group if still present",
                    ),
            );
            t.extend([
                read(Source, R::Facing, Observe),
                read(Each, R::Region, Observe),
                write(Source, R::Facing, Add)
                    .n(1)
                    .branch(Branch::Delayed)
                    .when("quarter turn clockwise on same live artifact after all packets settle"),
            ]);
            true
        }
        _ => return None,
    })
}

// A draw of a card allows either deck. Only one transfer is committed.
fn draw_card(t: &mut Vec<Term>, branch: Branch) {
    t.extend(
        [
            choice(Controller),
            Term::new(Controller, Op::Hidden),
            transfer(Controller, R::Atlas, R::Hand, 1).when("site chosen"),
            transfer(Controller, R::Spellbook, R::Hand, 1).when("spell chosen"),
            emit(Controller, E::Draw).n(1),
        ]
        .map(|x| x.branch(branch)),
    );
}
// The handlers commit forced relocations directly. A throw can even span
// a diagonal, so it cannot imply a single legal step or a voluntary move.
fn relocation(role: Role) -> [Term; 3] {
    [
        write(role, R::Location, Replace),
        emit(role, E::Move),
        emit(role, E::Entry).branch(Branch::OnArrival),
    ]
}
fn encounter(t: &mut Vec<Term>, key: &str, rule: EncounterRule) -> bool {
    use EncounterRule::*;
    match rule {
        SacrificeMortalToSummonFromHand => {
            t.extend([
                read(Controller, R::Hand, Present).when("source in hand"),
                choice(Controller),
                read(Ally, R::Type, Present).when("Mortal"),
                read(Ally, R::Location, Observe),
                read(Ally, R::Control, Present),
                read(Ally, R::Owner, Observe),
                emit(Ally, E::Sacrifice),
                emit(Ally, E::Death).branch(Branch::Success),
                transfer(Owner, R::Realm, R::Cemetery, 1).when("non-token sacrifice"),
                write(Ally, R::Existence, Remove),
                transfer(Controller, R::Hand, R::Realm, 1).branch(Branch::Success),
            ]);
            t.extend(summon(Source).map(|x| x.branch(Branch::Success).when("at sacrificed ally")));
        }
        PullAcrossWater { damage: n } => {
            tap(t);
            select(t, Selected);
            t.extend([
                read(Location, R::Water, Present).at(Scope::Adjacent),
                read(Selected, R::Region, Observe).when("minion above or below that water"),
                read(Selected, R::Ward, Observe),
                write(Selected, R::Ward, Clear)
                    .when("enemy with Ward")
                    .branch(Branch::Alternative),
            ]);
            hit(t, Selected, n, Scope::Adjacent, "after ward");
            t.extend(
                relocation(Selected).map(|x| {
                    x.when("after ward check, still live and movable, to source location")
                }),
            );
        }
        ThrowWeakerAllyOnce => {
            t.extend([
                read(Source, R::Activation, Absent).when("own turn"),
                choice(Controller),
                read(Source, R::Power, Observe),
                read(Ally, R::Power, Observe).at(Scope::Here).when("weaker"),
                write(Source, R::Activation, Set).until(Lifetime::Turn),
            ]);
            t.extend(relocation(Ally).map(|x| x.at(Scope::Nearby).when("throw through air")));
        }
        StealWithoutBreakingStealth => {
            tap(t);
            select(t, Selected);
            t.extend([
                read(Selected, R::Equipment, Present)
                    .at(Scope::Here)
                    .when("another unit"),
                read(Selected, R::Ward, Observe),
                write(Selected, R::Ward, Clear).when("hostile Ward instead of theft"),
                read(Secondary, R::Cargo, Observe).when("still attached to target and carryable"),
                write(Secondary, R::Cargo, Replace).when("source becomes carrier"),
                write(Selected, R::Equipment, Remove).n(1),
                write(Source, R::Equipment, Grant).n(1),
                read(Source, R::Stealth, Observe).when("preserved"),
            ]);
        }
        PullAdjacentKiller => {
            t.extend([
                listener_of(Ally, E::Death).when("previous turn"),
                read(Ally, R::Existence, Absent).when("died last turn"),
                read(Selected, R::KillCredit, Present).when("same surviving killer, previous turn"),
                choice(Controller),
                read(Selected, R::Location, Observe)
                    .at(Scope::Adjacent)
                    .when("killer"),
            ]);
            t.extend(relocation(Selected).map(|x| {
                x.branch(Branch::Optional)
                    .when("to source, Avatar remains on surface")
            }));
        }
        ShootOrGainSpellcaster { damage: n } => {
            t.push(choice(Controller));
            t.extend([
                read(Location, R::Region, Observe).at(Scope::AlongPath),
                read(Each, R::Projectile, Observe)
                    .at(Scope::AlongPath)
                    .when("blockers and fly-over exceptions"),
                read(Selected, R::Location, Observe)
                    .at(Scope::AlongPath)
                    .when("first eligible collision"),
            ]);
            hit(t, Selected, n, Scope::AlongPath, "projectile hits");
            t.push(
                write(Source, R::Keyword, Grant)
                    .when("Spellcaster")
                    .until(Lifetime::Turn)
                    .branch(Branch::Alternative),
            );
        }
        ConjureBrokenArtifact => t.extend([
            choice(Controller),
            read(Selected, R::Owner, Observe),
            read(Selected, R::Type, Present).when("eligible broken artifact at commit"),
            transfer(Owner, R::Cemetery, R::Realm, 1)
                .at(Scope::Here)
                .when("broken artifact from either cemetery"),
            write(Selected, R::Control, Replace).when("conjuring player"),
            emit(Selected, E::Entry),
        ]),
        QuestSite { opponent_chooses } => {
            if key == "Triggered/0" {
                t.push(read(Source, R::Activation, Present).when("same bound site occurrence"));
                t.push(listener_of(Source, E::Entry).when("chosen site"));
                draw_card(t, Branch::Success);
                t.push(emit(Source, E::Genesis).when("source still active after draw"));
            } else {
                t.extend([
                    choice(if opponent_chooses {
                        Opponent
                    } else {
                        Controller
                    }),
                    read(Location, R::Site, Present),
                    write(Source, R::Activation, Set)
                        .when("remember chosen site")
                        .until(Lifetime::UntilReplaced),
                ]);
            }
        }
        BeastCompanion { adjacent_power } => {
            if key == "Genesis/0" {
                t.extend([
                    choice(Controller),
                    read(Ally, R::Type, Present).when("Beast"),
                    write(Source, R::Activation, Set)
                        .when("remember companion")
                        .until(Lifetime::SourcePresent),
                ]);
            } else {
                t.extend([
                    read(Source, R::Activation, Present).when("bound companion instance"),
                    read(Ally, R::Existence, Present),
                ]);
                t.push(read(Ally, R::Location, Observe).at(Scope::Adjacent));
                t.extend([Source, Ally].map(|r| {
                    continuous(
                        write(r, R::Power, Add)
                            .n(adjacent_power)
                            .at(Scope::Adjacent)
                            .when("bound companion pair")
                            .layer(Layer::Power),
                    )
                }));
            }
        }
        RaiseMortalOrArtifactThenShuffleSelf => {
            if key == "Genesis/0" {
                t.extend([
                    choice(Controller),
                    read(Controller, R::Cemetery, Present),
                    read(Source, R::Location, Observe).when("capture location before departure"),
                    read(Selected, R::Type, Observe)
                        .when("chosen Mortal or artifact still available at commit"),
                    transfer(Controller, R::Cemetery, R::Realm, 1)
                        .at(Scope::Here)
                        .when("chosen Mortal or artifact enters the realm")
                        .branch(Branch::Success),
                ]);
                t.extend(summon(Selected).map(|x| x.branch(Branch::Success).when("Mortal entry")));
                t.push(
                    emit(Selected, E::Entry)
                        .branch(Branch::Alternative)
                        .when("conjured artifact"),
                );
            } else {
                t.extend([
                    read(Source, R::Owner, Observe),
                    write(Source, R::Existence, Remove)
                        .branch(Branch::Success)
                        .when("after entry triggers, same source still in play"),
                ]);
                t.push(
                    transfer(Owner, R::Realm, R::Spellbook, 1)
                        .branch(Branch::Success)
                        .when("physical source after successful entry and its triggers"),
                );
                t.extend(
                    [
                        write(Owner, R::DeckOrder, Reorder),
                        Term::new(Owner, Op::Rng),
                        emit(Owner, E::Random),
                    ]
                    .map(|x| x.branch(Branch::Success)),
                );
            }
        }
        Frozen { turns } => {
            if key == "Genesis/0" {
                t.extend([
                    write(Source, R::Disabled, Set).until(Lifetime::Delayed),
                    write(Source, R::Expiry, Set)
                        .n(turns)
                        .when("controller turns"),
                    listener_of(Controller, E::Start).when("advance frozen duration"),
                    write(Source, R::Disabled, Clear)
                        .branch(Branch::Delayed)
                        .when("counter expired"),
                ]);
            } else {
                t.push(read(Source, R::Expiry, Present).when("before thaw"));
                t.extend([R::Targetable, R::Damage].map(|r| {
                    continuous(
                        write(Source, r, Prevent)
                            .when("magic")
                            .layer(Layer::Restriction),
                    )
                }));
            }
        }
        RaiseNearbyVoidwalkers => {
            t.extend([
                read(Each, R::Type, Present)
                    .when("other dead Voidwalk minion in either accessible cemetery"),
                read(Each, R::Keyword, Present).when("Voidwalk"),
                read(Owner, R::Cemetery, Present)
                    .branch(Branch::PerItem)
                    .when("recheck custody after each summon"),
                read(Location, R::Region, Observe).at(Scope::Nearby),
                write(Ally, R::Control, Replace)
                    .branch(Branch::PerItem)
                    .when("summoning controller, owner retained"),
                choice(Controller),
                transfer(Owner, R::Cemetery, R::Realm, 1)
                    .branch(Branch::PerItem)
                    .at(Scope::Nearby)
                    .when("site or void"),
            ]);
            t.extend(summon(Ally).map(|x| x.branch(Branch::PerItem)));
        }
        ConfineNearbyEnemies => t.extend([
            read(Source, R::Location, Observe),
            read(Enemy, R::Location, Observe).at(Scope::Nearby),
            continuous(
                write(Enemy, R::SelfMovement, Prevent)
                    .when("minion leaving nearby maze")
                    .layer(Layer::Restriction),
            ),
        ]),
        RevealHandInMovementRange => t.extend([
            read(Source, R::Movement, Observe),
            read(Enemy, R::Location, Observe).when("Avatar in range"),
            continuous(Term::new(Opponent, Op::Reveal).when("hand visible")),
            continuous(emit(Opponent, E::Reveal).when("hand visible")),
            continuous(read(Opponent, R::Hand, Observe)),
        ]),
        MirrorUndefendedLoss => t.extend([
            listener_of(Enemy, E::Attack)
                .at(Scope::Nearby)
                .when("undefended"),
            read(Controller, R::Life, Observe),
            write(Opponent, R::Life, Add)
                .range(-i32::from(i16::MAX), Some(-1))
                .when("attacker controller loses same life"),
        ]),
        MayDrawWhenBehind => {
            t.extend([
                listener_of(Opponent, E::Draw),
                read(Opponent, R::Hand, Observe),
                read(Controller, R::Hand, Observe).when("fewer cards"),
            ]);
            draw_card(t, Branch::Optional);
        }
        StrikeAfterAdjacentAttack => t.extend([
            listener_of(Ally, E::Attack).when("other ally"),
            read(Enemy, R::Location, Observe).at(Scope::Adjacent),
            read(Enemy, R::Existence, Present).when("same enemy after adjacent attack resolves"),
            read(Source, R::Power, Observe),
            emit(Enemy, E::Damage)
                .range(0, None)
                .branch(Branch::Delayed),
            write(Enemy, R::Damage, Add)
                .range(0, None)
                .branch(Branch::Delayed),
            emit(Source, E::Strike)
                .branch(Branch::Delayed)
                .when("same enemy, retain Stealth"),
        ]),
        DestroySiteAndBurrowOnAvatarStrike => {
            t.extend([
                listener_of(Source, E::Strike).when("Avatar struck"),
                read(Enemy, R::Location, Observe),
                emit(Location, E::Destroy),
                write(Location, R::Site, Remove),
                write(Each, R::Region, Replace).when("burrow other minions and artifacts there"),
            ]);
        }
        DrawOnStrongestKill => {
            t.extend([
                listener_of(Enemy, E::Death).when("source killed minion"),
                read(Source, R::KillCredit, Present).when("recorded killer for this victim"),
                read(Each, R::Power, Observe).when("strongest enemy"),
            ]);
            draw_card(t, Branch::Success);
        }
    }
    true
}
fn genesis(t: &mut Vec<Term>, rule: EncounterGenesis) -> bool {
    match rule {
        EncounterGenesis::Banish {
            demons,
            spirits,
            auras,
            diagonal,
        } => {
            select(t, Selected);
            for (enabled, kind) in [(demons, "Demon"), (spirits, "Spirit"), (auras, "aura")] {
                if enabled {
                    t.push(
                        read(Selected, R::Type, Observe)
                            .when(kind)
                            .at(scoped(diagonal)),
                    );
                }
            }
            t.extend([
                read(Selected, R::Owner, Observe),
                read(Selected, R::Ward, Observe),
                write(Selected, R::Ward, Clear).when("hostile Ward replaces banishment"),
                write(Selected, R::Existence, Remove).when("target remains eligible"),
            ]);
            t.push(transfer(Owner, R::Realm, R::Banished, 1).at(scoped(diagonal)));
        }
        EncounterGenesis::FightTwoEnemyMinions { diagonal } => {
            select(t, Location);
            t.push(read(Location, R::Location, Observe).at(scoped(diagonal)));
            for r in [Selected, Secondary] {
                t.extend([
                    read(r, R::Control, Present).when("distinct enemy minion there"),
                    read(r, R::Power, Observe),
                    emit(r, E::Strike).when("fight each other"),
                    emit(r, E::Damage).range(0, None),
                    write(r, R::Damage, Add).range(0, None),
                    emit(r, E::Death).when("lethal after fight settlement"),
                ]);
            }
        }
    }
    true
}
fn combat(t: &mut Vec<Term>, rule: Combat) -> bool {
    use Combat::*;
    match rule {
        StrikeFirstWhileAttacking => t.push(continuous(
            write(Source, R::Initiative, Set).when("attacking, first strike"),
        )),
        NoDamageWhileAttacking => t.push(continuous(
            write(Source, R::Damage, Prevent)
                .layer(Layer::Replacement)
                .when("attacking"),
        )),
        NoDefensiveStrike => t.push(continuous(
            write(Source, R::Attack, Prevent).when("defensive strike only"),
        )),
        LethalToEvil => t.extend([
            read(Selected, R::Type, Observe).when("Evil"),
            continuous(write(Source, R::Keyword, Grant).when("Lethal against Evil")),
        ]),
        OtherAlliesSiteAttackBonus { bonus } => t.push(continuous(
            write(Ally, R::Power, Add)
                .n(bonus)
                .layer(Layer::Power)
                .when("other allied minion successfully attacking site"),
        )),
        EnemiesCannotDefendAlone => t.push(continuous(
            write(Enemy, R::Activation, Prevent).when("lone defender"),
        )),
        SuppressSiteThreshold => t.push(continuous(
            write(Location, R::Threshold, Clear).at(Scope::Here),
        )),
        OtherAlliesInWaterBodyBonus { bonus } => t.extend([
            read(Source, R::Water, Present),
            read(Ally, R::Location, Observe),
            continuous(
                write(Ally, R::Power, Add)
                    .n(bonus)
                    .layer(Layer::Power)
                    .when("other allied minion in same water body"),
            ),
        ]),
        ProjectilesFlyOver { adjacent_allies } => {
            t.push(continuous(
                write(Source, R::Targetable, Prevent).when("projectile collision only"),
            ));
            if adjacent_allies {
                t.push(continuous(
                    write(Ally, R::Targetable, Prevent)
                        .at(Scope::Adjacent)
                        .when("projectile collision only"),
                ));
            }
            t.push(continuous(
                write(Source, R::Projectile, Prevent).when("ignore source as projectile collision"),
            ));
            if adjacent_allies {
                t.push(continuous(
                    write(Ally, R::Projectile, Prevent)
                        .at(Scope::Adjacent)
                        .when("ignore adjacent allies as projectile collisions"),
                ));
            }
        }
        HealControllerOnDamage { amount } => t.extend([
            listener_of(Source, E::Damage),
            read(Source, R::Damage, AtLeast)
                .n(1)
                .when("actually dealt this event"),
            write(Controller, R::Life, Add)
                .n(amount)
                .branch(Branch::Success)
                .when("healing permitted"),
        ]),
    }
    true
}
fn hit(t: &mut Vec<Term>, r: Role, n: i16, scope: Scope, condition: &str) {
    t.extend(damage(r, n.into()).map(|x| x.at(scope).when(condition)));
}

use super::super::prevention_ops::{PrintedPrevention as Shield, UnitDamageFilter as Filter};
use prevention::Policy;

fn unit_filter(filter: Filter) -> Term {
    match filter {
        Filter::PowerAtLeast(n) => read(Secondary, R::Power, AtLeast)
            .n(n)
            .when("damaging unit"),
        Filter::Tribes => {
            read(Secondary, R::Type, Observe).when("damaging Demon, Spirit or Undead")
        }
        Filter::RangedStrike => listener_of(Secondary, E::Strike).when("ranged damage only"),
    }
}
// Keep the original audit group for each policy as the emitters converge.
pub(super) fn defence(t: &mut Vec<Term>, policy: Policy) -> &'static str {
    use Shield::*;
    let mut recipient = Source;
    let mut scope = Scope::Unspecified;
    let mut gate = None;
    let mut spend = None;
    let mut helmet = false;
    match policy {
        Policy::Unit(rule) => match rule {
            Reduce(n) | ReduceNearbyAllied(n) => {
                let near = matches!(rule, ReduceNearbyAllied(_));
                let role = if near { Ally } else { Source };
                t.push(listener_of(role, E::Damage));
                let effect = continuous(write(role, R::Damage, Prevent))
                    .layer(Layer::Replacement)
                    .when(format!("{policy:?}"))
                    .n(n);
                t.push(if near {
                    effect.at(Scope::Nearby)
                } else {
                    effect
                });
                return "specialist";
            }
            ImmuneToDeserts => gate = Some(read(Secondary, R::Type, Present).when("Desert site")),
            ImmuneToFireMagic => gate = Some(read(Secondary, R::Type, Present).when("fire Magic")),
            ImmuneToFireDamage => {
                gate = Some(read(Secondary, R::Type, Present).when("fire source"))
            }
            ImmuneToUnits(filter) => gate = Some(unit_filter(filter)),
            NearbyImmuneToMagic => {
                scope = Scope::Nearby;
                recipient = Each;
                gate = Some(read(Secondary, R::Type, Present).when("Magic"));
            }
            NearbyAlliesImmuneToUnits {
                source,
                faeries_only,
            } => {
                scope = Scope::Nearby;
                recipient = Ally;
                gate = Some(unit_filter(source));
                t.push(
                    read(Ally, R::Control, Present)
                        .at(scope)
                        .when("same controller"),
                );
                if faeries_only {
                    t.push(read(Ally, R::Type, Present).when("Faerie minion"));
                }
            }
            PreventFirstDamageEachTurn => spend = Some("printed prevention on recipient instance"),
        },
        Policy::FirstAbove(power) => {
            recipient = Bearer;
            t.extend([
                read(Bearer, R::Equipment, Present),
                read(Bearer, R::Power, AtLeast).n(i32::from(power) + 1),
            ]);
            spend = Some("shared bearer prevention on recipient instance");
        }
        Policy::ReturnToPreventStrike => {
            recipient = Bearer;
            helmet = true;
            t.extend([
                current_input(Bearer, R::Equipment, Present, Layer::Replacement),
                listener_of(Secondary, E::Strike).when("strike against bearer"),
            ]);
        }
        Policy::BearerAllElements | Policy::BearerAgainstPower(_) => {
            recipient = Bearer;
            t.extend([
                read(Bearer, R::Equipment, Present),
                read(Source, R::Abilities, Present).when("active and bearer modifiable"),
            ]);
            if let Policy::BearerAgainstPower(n) = policy {
                t.extend([
                    read(Bearer, R::Type, Present).when("non-Avatar"),
                    unit_filter(Filter::PowerAtLeast(n)),
                ]);
            } else {
                t.push(
                    read(Bearer, R::Elements, AtLeast)
                        .n(4)
                        .when("four distinct effective elements"),
                );
            }
        }
        Policy::FireToTurnPower(amount) => {
            t.extend([
                Term::new(Source, Op::Listen(E::Damage)).when("fire damage attempt"),
                read(Secondary, R::Elements, Observe).layer(Layer::Replacement)
                    .when("fire damage from ability element or printed card"),
                write(Source, R::Damage, Prevent)
                    .layer(Layer::Replacement)
                    .when("fire damage"),
                write(Source, R::Power, Add)
                    .n(amount)
                    .until(Lifetime::Turn)
                    .when("fire damage would be taken"),
            ]);
            return "equipment";
        }
        Policy::ProtectAlliesFromLethal => {
            t.push(
                equipment::ongoing(Ally, R::Damage, Prevent, Layer::Replacement)
                    .at(Scope::Nearby)
                    .when("Lethal upgrade to damage"),
            );
            return "equipment";
        }
        Policy::LethalNearby => {
            t.push(
                equipment::ongoing(Each, R::Damage, Replace, Layer::Replacement)
                    .at(Scope::Nearby)
                    .when("damage dealt to nearby minion becomes lethal"),
            );
            return "equipment";
        }
    }
    t.push(
        listener_of(recipient, E::Damage)
            .at(scope)
            .when("incoming request before application"),
    );
    t.extend(gate);
    let usage = if matches!(policy, Policy::FirstAbove(_)) {
        R::BearerPrevention
    } else {
        R::PrintedPrevention
    };
    if let Some(kind) = spend {
        t.push(
            read(recipient, usage, Absent)
                .when(kind)
                .until(Lifetime::Turn),
        );
    }
    // Ordering can be chosen when other replacements are also eligible.
    t.push(choice(Controller).when("competing prevention effects"));
    t.push(continuous(
        write(recipient, R::Damage, Prevent)
            .at(scope)
            .layer(Layer::Replacement)
            .when("eligible request remains positive"),
    ));
    if let Some(kind) = spend {
        t.push(
            write(recipient, usage, Set)
                .n(1)
                .until(Lifetime::Turn)
                .when(kind)
                .when("only winning replacement for a positive packet")
                .branch(Branch::Success),
        );
    }
    if helmet {
        t.extend([
            read(Source, R::Owner, Observe).read_at(ReadAt::Current).local(),
            current_input(Source, R::Cargo, Present, Layer::Replacement)
                .when("specific helmet carried by strike recipient"),
        ]);
        t.extend(
            [
                write(Bearer, R::Equipment, Remove),
                transfer(Owner, R::Realm, R::Hand, 1),
            ]
            .map(|x| {
                x.branch(Branch::Success)
                    .when("return preventing equipment")
            }),
        );
        t.extend([write(Source, R::Existence, Remove)
            .branch(Branch::Success)
            .when("chosen replacement, return without destruction")]);
    }
    "combat"
}

fn strike(t: &mut Vec<Term>, rule: d::StrikePolicy) -> bool {
    use d::StrikePolicy::*;
    match rule {
        UntapAgainstWeaker => {
            t.extend([
                listener_of(Source, E::Attack),
                read(Selected, R::Type, Present).when("target minion"),
                read(Selected, R::Power, Observe),
                read(Source, R::Power, Observe),
            ]);
            t.extend(
                [write(Source, R::Tapped, Clear), emit(Source, E::Untap)]
                    .map(|x| x.when("target attack + defence < twice attacker attack")),
            );
            true
        }
        MayStepAfterRanged => {
            t.extend([
                listener_of(Source, E::Strike).when("ranged, after settlement"),
                read(Source, R::Existence, Present),
                read(Source, R::Control, Present).when("same player"),
                choice(Controller),
            ]);
            t.extend(movement(Source).map(|x| x.branch(Branch::Optional).when("one legal step")));
            t.extend([
                read(Source, R::Disabled, Absent),
                read(Location, R::Region, Observe)
                    .at(Scope::Adjacent)
                    .when("legal destination after strike"),
            ]);
            true
        }
        HealControllerByDealtDamage => {
            // The source controller is captured for the strike. Only a positive
            // settled amount on a unit can fund healing, even after redirection.
            t.extend([
                listener_of(Source, E::Strike),
                read(Source, R::Control, Observe),
                listener_of(Selected, E::Damage).when("strike recipient after redirection"),
                read(Selected, R::Damage, AtLeast)
                    .n(1)
                    .when("actual damage from this strike after prevention, unit only"),
                write(Controller, R::Life, Add)
                    .range(0, None)
                    .branch(Branch::Success)
                    .when("heal by amount dealt if healing allowed"),
            ]);
            t.extend([
                read(Source, R::Abilities, Present),
                read(Source, R::Disabled, Absent),
                read(Selected, R::SettledDamage, AtLeast)
                    .n(1)
                    .when("final unit recipient, amount bounds healing"),
                read(Controller, R::Life, Observe).when("captured controller, capped life gain"),
            ]);
            true
        }
    }
}
fn rider(t: &mut Vec<Term>, rule: core::ops::StrikeRider) -> bool {
    let core::ops::StrikeRider::BonusPerTrait {
        amount,
        evil,
        bearer,
        caster,
        voidwalk,
        submerge,
        burrowing,
        frog,
    } = rule;
    t.extend([
        listener_of(Bearer, E::Strike),
        read(Bearer, R::Equipment, Present),
    ]);
    for (enabled, resource, label) in [
        (evil, R::Type, "Evil"),
        (bearer, R::Equipment, "equipped"),
        (caster, R::Keyword, "Spellcaster or active Avatar"),
        (voidwalk, R::Keyword, "Voidwalk"),
        (submerge, R::Keyword, "Submerge"),
        (burrowing, R::Keyword, "Burrowing"),
        (frog, R::Type, "Frog"),
    ] {
        if enabled {
            t.push(read(Selected, resource, Observe).when(label));
            t.push(
                write(Selected, R::Damage, Add)
                    .n(amount)
                    .when(format!("strike request bonus if {label}"))
                    .branch(Branch::PerItem),
            );
        }
    }
    true
}

fn area(t: &mut Vec<Term>, rule: core::ops::AreaDamage) -> bool {
    use self::core::ops::AreaDamage::*;
    match rule {
        OtherNearbyMinionsLethal { damage: n } => {
            t.push(read(Each, R::Type, Present).when("other minion"));
            t.push(write(Source, R::Keyword, Grant).when("Lethal on this hit group"));
            hit(
                t,
                Each,
                n,
                Scope::Nearby,
                "other minions in overlapping regions",
            );
        }
        LocationWithinTwoSteps { damage: n } => {
            select(t, Location);
            t.extend([
                read(Location, R::Ward, Observe),
                write(Location, R::Ward, Clear)
                    .branch(Branch::Alternative)
                    .when("opposing site protects the targeted location"),
            ]);
            t.push(
                read(Location, R::Location, AtMost)
                    .n(2)
                    .when("steps from caster, same region"),
            );
            hit(
                t,
                Each,
                n,
                Scope::AtDestination,
                "unit occupies chosen location",
            );
        }
        EnemiesFromCasterOrWard {
            centre,
            side,
            corner,
        } => {
            t.extend([
                read(Source, R::Location, Observe),
                choice(Controller),
                read(Ally, R::Ward, Present).branch(Branch::Optional),
                write(Ally, R::Ward, Clear)
                    .branch(Branch::Optional)
                    .when("use ally as centre"),
            ]);
            for (n, scope, label) in [
                (centre, Scope::Here, "centre"),
                (side, Scope::Adjacent, "side"),
                (corner, Scope::Nearby, "diagonal corner"),
            ] {
                hit(t, Enemy, n, scope, label);
            }
        }
    }
    t.extend([
        read(Each, R::Region, Observe).when("eligible region overlap"),
        read(Each, R::Location, Observe).when("snapshot affected occupants before hit group"),
        write(Each, R::SettledDamage, Set)
            .range(0, None)
            .when("individual post-replacement amounts in simultaneous group"),
    ]);
    true
}
fn trap(t: &mut Vec<Term>, rule: d::DamageTrap) -> bool {
    use d::HitGroup::*;
    trap_access(t, rule.mana);
    if rule.fire > 0 {
        t.push(
            read(Controller, R::Threshold, AtLeast)
                .n(rule.fire)
                .when("fire"),
        )
    }
    let (r, scope, label) = match rule.group {
        UnitHere => {
            t.push(choice(Controller).when("unit present"));
            (
                Selected,
                Scope::Here,
                "one unit here, either non-void level",
            )
        }
        AdjacentMinions => (
            Each,
            Scope::Adjacent,
            "minions here and adjacent, surface or matching subsurface",
        ),
        SurfaceMinions => (Each, Scope::Realm, "surface minions"),
        OtherAdjacentLocation => {
            select(t, Location);
            (
                Each,
                Scope::Adjacent,
                "units at another adjacent location including own subsurface",
            )
        }
    };
    t.extend(
        damage(r, rule.amount.into()).map(|x| x.at(scope).when(label).branch(Branch::Optional)),
    );
    t.extend([
        read(r, R::Region, Observe).at(scope).when(label),
        read(r, R::Location, Observe)
            .at(scope)
            .when("snapshot occupants before damage"),
        write(r, R::SettledDamage, Set)
            .range(0, Some(rule.amount.into()))
            .when("per affected recipient after replacements"),
    ]);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(kind: &str, line: &str) -> Card {
        serde_json::from_value(serde_json::json!({"name":"anonymous","type":kind,"text":line,"keywords":{},"script":{"siteTrap":true}})).unwrap()
    }

    #[test]
    fn changed_operand_changes_only_its_scoped_request() {
        use self::core::ops::AreaDamage;
        for n in 1..=64 {
            let mut terms = vec![];
            area(
                &mut terms,
                AreaDamage::EnemiesFromCasterOrWard {
                    centre: 3,
                    side: n,
                    corner: 1,
                },
            );
            let hits: Vec<_> = terms
                .iter()
                .filter(|x| x.op == Op::Emit(E::Damage))
                .map(|x| (x.role, x.scope, x.quantity.unwrap().min))
                .collect();
            assert_eq!(
                hits,
                [
                    (Enemy, Scope::Here, 3),
                    (Enemy, Scope::Adjacent, n.into()),
                    (Enemy, Scope::Nearby, 1)
                ]
            );
            assert!(
                terms
                    .iter()
                    .any(|x| x.op == Op::Write(R::Ward, Clear) && x.branch == Branch::Optional)
            );
            let mut shield = vec![];
            defence(&mut shield, Policy::FirstAbove(n));
            assert!(shield.iter().any(|x| x.op == Op::Read(R::Power, AtLeast)
                && x.role == Bearer
                && x.quantity.unwrap().min == i32::from(n) + 1));
        }
    }

    #[test]
    fn disjoint_occurrences_keep_opponent_chooser_and_reentry_separate() {
        for opponent_chooses in [true, false] {
            let op = EncounterRule::QuestSite { opponent_chooses };
            let mut first = vec![];
            encounter(&mut first, "Genesis/0", op);
            assert_eq!(
                first[0],
                choice(if opponent_chooses {
                    Opponent
                } else {
                    Controller
                })
            );
            assert!(first.iter().all(|x| x.op != Op::Emit(E::Draw)));
            let mut second = vec![];
            encounter(&mut second, "Triggered/0", op);
            let pos = |event| second.iter().position(|x| x.op == Op::Emit(event)).unwrap();
            assert!(pos(E::Draw) < pos(E::Genesis));
        }
        let mut terms = vec![];
        encounter(
            &mut terms,
            "Static/0",
            EncounterRule::BeastCompanion { adjacent_power: 7 },
        );
        assert_eq!(
            terms
                .iter()
                .filter(|x| x.op == Op::Write(R::Power, Add) && x.quantity.unwrap().min == 7)
                .count(),
            2
        );
    }

    #[test]
    fn trap_cost_and_shape_follow_reordered_printings() {
        let mut cards: Vec<_> = d::DAMAGE_TRAPS
            .iter()
            .map(|(k, line, _)| fixture(k, line))
            .collect();
        cards.reverse();
        for (card, (_, _, plan)) in cards.iter().zip(d::DAMAGE_TRAPS.iter().rev()) {
            assert_eq!(super::super::super::damage_trap(card).unwrap().1, *plan);
            let mut terms = vec![];
            assert_eq!(
                project(&mut terms, card, &crate::catalog::instructions(card), "Trap/0", "trap_damage"),
                Some(true)
            );
            assert!(terms.iter().any(|x| x.op == Op::Emit(E::Damage)
                && x.quantity.unwrap().min == i32::from(plan.amount)));
            let varied = d::DamageTrap {
                mana: 9,
                fire: 2,
                amount: 11,
                ..*plan
            };
            assert_ne!(plan.emit(), varied.emit());
            terms.clear();
            trap(&mut terms, varied);
            for (op, value) in [
                (Op::Read(R::Mana, AtLeast), 9),
                (Op::Read(R::Threshold, AtLeast), 2),
                (Op::Emit(E::Damage), 11),
            ] {
                assert!(
                    terms
                        .iter()
                        .any(|x| x.op == op && x.quantity.unwrap().min == value)
                );
            }
        }
        cards[0].script["siteTrap"] = false.into();
        assert!(super::super::super::damage_trap(&cards[0]).is_none());
    }

    #[test]
    fn strike_rules_have_no_catalogue_position_or_name_dependency() {
        for &(line, rule) in d::STRIKE_RULES.iter().rev() {
            let mut card = fixture("Minion", line);
            let mut expected = vec![];
            let status = strike(&mut expected, rule);
            for name in ["first", "second"] {
                card.name = name.into();
                let mut terms = vec![];
                assert_eq!(
                    project(&mut terms, &card, &crate::catalog::instructions(&card), "Static/0", rule.method()),
                    Some(status)
                );
                assert_eq!(terms, expected);
            }
            card.kind = "Artifact".into();
            assert_eq!(d::strikes(&card).count(), 0);
        }
    }

    #[test]
    fn source_and_recipient_filters_remain_independent() {
        for faeries_only in [true, false] {
            let mut terms = vec![];
            defence(
                &mut terms,
                Policy::Unit(Shield::NearbyAlliesImmuneToUnits {
                    source: Filter::PowerAtLeast(7),
                    faeries_only,
                }),
            );
            assert_eq!(
                terms
                    .iter()
                    .any(|x| x.role == Ally && x.op == Op::Read(R::Type, Present)),
                faeries_only
            );
            assert!(terms.iter().any(|x| x.role == Secondary
                && x.op == Op::Read(R::Power, AtLeast)
                && x.quantity.unwrap().min == 7));
            assert!(terms.iter().any(|x| x.role == Ally
                && x.scope == Scope::Nearby
                && x.op == Op::Write(R::Damage, Prevent)));
        }
    }
}
