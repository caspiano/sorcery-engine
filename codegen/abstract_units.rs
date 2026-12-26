#[path = "abstract_unit_abilities.rs"]
mod abilities;
#[path = "abstract_avatar.rs"]
mod avatar;
pub(super) use avatar::site_action;
#[path = "abstract_unit_lifecycle.rs"]
mod lifecycle;
#[path = "abstract_unit_shots.rs"]
mod shots;
#[path = "abstract_unit_core.rs"]
mod unit_core;
#[path = "abstract_unit_triggers.rs"]
mod unit_triggers;
use super::*;
use crate::declarations::{
    self as d, MinionConditionSpec, TargetRangeSpec, UnitRuleAbilityEffectSpec, UnitRuleAbilitySpec,
};

pub(super) fn aim(t: &mut Vec<Term>, plan: core::ops::Aim) {
    use self::core::ops::{AimCost, AimEffect};
    t.push(read(Source, R::Disabled, Absent));
    t.push(read(Source, R::Abilities, Present).when("not silenced"));
    match plan.cost {
        AimCost::Tap => t.extend([
            read(Source, R::Tapped, Absent),
            read(Source, R::Keyword, Present).when("Charge if summoned this turn"),
            write(Source, R::Tapped, Set),
        ]),
        AimCost::OncePerTurn => t.extend([
            read(Source, R::Activation, Absent).when("own turn"),
            write(Source, R::Activation, Set).until(Lifetime::Turn),
        ]),
        AimCost::OncePerGame => t.extend([
            read(Source, R::Activation, Absent).when("once per game for this unit"),
            write(Source, R::Activation, Set).until(Lifetime::Permanent),
        ]),
    }
    t.extend([
        choice(Controller).when("cardinal direction"),
        write(Source, R::Stealth, Clear).when("source interacts"),
    ]);
    match plan.effect {
        AimEffect::Projectile(n) => {
            t.push(read(Selected, R::Location, Present)
                .at(Scope::AlongPath)
                .when("first eligible projectile collision"));
            t.extend(damage(Selected, n.into())
                .map(|term| term.at(Scope::AlongPath).branch(Branch::Success)));
        }
        AimEffect::Volley(n) => {
            t.extend([
                read(Selected, R::Location, Present).at(Scope::AlongPath),
                choice(Controller)
                    .at(Scope::AlongPath)
                    .branch(Branch::PerItem)
                    .when("one target per other location"),
            ]);
            t.extend(damage(Selected, n.into())
                .map(|term| term.at(Scope::AlongPath).branch(Branch::PerItem)));
        }
        AimEffect::LethalArea(grid) => avatar::grid_damage(
            t,
            grid,
            "other units in origin's region, rotated by chosen direction; lethal if damage applies",
        ),
    }
}

pub(super) fn project(
    t: &mut Vec<Term>,
    c: &Card,
    clause: &str,
    key: &str,
    binding: &str,
    source: Option<&Bound>,
) -> Option<bool> {
    Some(match binding {
        "unit_rule_ability" => {
            let &(_, _, spec) = d::UNIT_RULE_ABILITIES.iter().find(|&&(kind, printed, _)| {
                c.kind == kind && c.text.lines().any(|line| line == printed)
            })?;
            unit_ability(t, spec)
        }
        "minion_condition" => {
            let &(_, _, spec) = d::MINION_CONDITION_RULES
                .iter()
                .find(|&&(kind, printed, _)| {
                    c.kind == kind
                        && (c.text == printed || c.text.lines().any(|line| line == printed))
                })?;
            condition(t, spec)
        }
        "minion_passive" => {
            let &(_, _, spec) = bound(c, d::MINION_PASSIVE_RULES)?;
            abilities::passive(t, key, spec)
        }
        "unit_genesis" => {
            let &(_, _, spec) = bound(c, d::UNIT_GENESIS_RULES)?;
            abilities::genesis(t, spec)
        }
        "minion_rule" => {
            let (instruction, rule) = crate::catalog::minion_rule::bind(c)?;
            if !crate::catalog::covers(instruction, clause) {
                return None;
            }
            abilities::rules(t, rule)
        }
        "unit_activated" => abilities::activated(t, bound(c, d::UNIT_ACTIVATED_RULES)?.2),
        "minion_entry_rule" => {
            policies::entry(t, bound(c, d::MINION_ENTRY_RULES)?.2);
            true
        }
        "minion_trigger_rule" => {
            policies::trigger(t, bound(c, d::MINION_TRIGGER_RULES)?.2);
            true
        }
        "battle_rule" => battle(t, key, super::super::battle_rule::bind(c)?.1)?,
        "mortality" => {
            let (_, _, rows, op) = core::bind(c, core::MORTALITY)?;
            if !rows.iter().any(|&(k, line)| k == key && line == clause) {
                return None;
            }
            mortality(t, *op)
        }
        _ => {
            return shots::project(t, c, key, binding)
                .or_else(|| lifecycle::project(t, c, clause, binding))
                .or_else(|| unit_core::project(t, c, key, binding))
                .or_else(|| unit_triggers::project(t, c, binding))
                .or_else(|| avatar::project(t, c, key, binding, source));
        }
    })
}

fn bound<'a, T>(c: &Card, defs: &'a [(&str, &str, T)]) -> Option<&'a (&'a str, &'a str, T)> {
    defs.iter().find(|(kind, printed, _)| {
        c.kind == *kind && (c.text == *printed || c.text.lines().any(|line| line == *printed))
    })
}

fn listen(role: Role, event: E) -> Term {
    Term::new(role, Op::Listen(event))
}

fn unit_ability(t: &mut Vec<Term>, spec: UnitRuleAbilitySpec) -> bool {
    use UnitRuleAbilityEffectSpec::*;
    if spec.once_per_turn {
        t.extend([
            read(Source, R::Activation, Absent).when("own turn"),
            write(Source, R::Activation, Set).until(Lifetime::Turn),
        ]);
    }
    if matches!(
        spec.effect,
        TapLocationDamage { .. } | TapGainMana { .. } | TapSurfaceAndStrikeNearby
    ) {
        t.extend([
            read(Source, R::Tapped, Absent),
            read(Source, R::Disabled, Absent),
            read(Source, R::Keyword, Observe).when("Charge if non-avatar entered this turn"),
        ]);
        if matches!(spec.effect, TapSurfaceAndStrikeNearby) {
            t.push(read(Source, R::Region, Present).when("underwater and surfacing permitted by site rules"));
        }
        t.push(write(Source, R::Tapped, Set).must());
    }
    match spec.effect {
        TapLocationDamage {
            range,
            amount,
            exclude_self,
            token_per_death,
        } => {
            let (scope, reach) = match range {
                TargetRangeSpec::Adjacent => (Scope::Adjacent, "adjacent location".into()),
                TargetRangeSpec::Nearby => (Scope::Nearby, "nearby location".into()),
                TargetRangeSpec::Steps(n) => {
                    (Scope::Unspecified, format!("location up to {n} steps away"))
                }
            };
            t.push(choice(Controller).at(scope).when(reach.clone()));
            let targets = if exclude_self {
                "other units at chosen location in source region"
            } else {
                "units at chosen location in source region"
            };
            t.extend(damage(Each, i32::from(amount)).map(|term| {
                term.at(scope)
                    .when(reach.clone())
                    .when(targets)
                    .branch(Branch::PerItem)
            }));
            if let Some(token) = token_per_death {
                t.extend(summon(Each).map(|term| {
                    term.at(Scope::AtDestination)
                        .when(format!("one {} per fatally damaged target in source region", token.name()))
                        .branch(Branch::PerItem)
                        .branch(Branch::Success)
                }));
            }
            true
        }
        TapGainMana { amount } => {
            t.push(
                write(Controller, R::Mana, Add)
                    .n(amount)
                    .until(Lifetime::Turn),
            );
            true
        }
        TapSurfaceAndStrikeNearby => {
            t.extend([
                write(Source, R::Region, Replace).when("surface"),
                emit(Source, E::Move).when("region changes from underwater to surface"),
                read(Source, R::Power, Observe),
                read(Each, R::Region, Present)
                    .at(Scope::Nearby)
                    .when("surface and not source"),
                emit(Each, E::Strike)
                    .at(Scope::Nearby)
                    .when("other surface units")
                    .branch(Branch::PerItem),
            ]);
            true
        }
        WardAdjacentOtherMinion => {
            t.extend([
                choice(Controller).at(Scope::Adjacent),
                read(Selected, R::Ward, Absent)
                    .at(Scope::Adjacent)
                    .when("other minion in source region eligible to gain Ward"),
                write(Selected, R::Ward, Set)
                    .at(Scope::Adjacent)
                    .when("other modifiable minion in source region"),
            ]);
            true
        }
        DamageAndUntapAdjacentOrdinary { amount } => {
            let eligible = "Ordinary minion in source region";
            target_ward(t, Selected, Scope::Adjacent, Branch::Always);
            t.push(read(Selected, R::Targetable, Present).at(Scope::Adjacent));
            t.extend([
                choice(Controller).at(Scope::Adjacent),
                read(Selected, R::Type, Present)
                    .at(Scope::Adjacent)
                    .when(eligible),
            ]);
            t.extend(
                damage(Selected, i32::from(amount))
                    .map(|term| term.at(Scope::Adjacent).when(eligible)),
            );
            t.extend([
                read(Selected, R::SkipUntap, Observe)
                    .when("selected minion took the required damage"),
                write(Selected, R::SkipUntap, Clear)
                    .branch(Branch::Success).when("damage paid and untap attempt consumes skip flag"),
                write(Selected, R::Tapped, Clear)
                    .branch(Branch::Success).when("selected minion took the required damage and can untap"),
            ]);
            true
        }
        BanishWeakMinionsAtAdjacent { max_power } => {
            t.extend([
                choice(Controller).at(Scope::Adjacent),
                read(Each, R::Power, AtMost)
                    .n(max_power)
                    .at(Scope::Adjacent)
                    .when("minions at chosen location in source region"),
                read(Each, R::Equipment, Observe).when("attached cargo of eligible minion"),
                transfer(Each, R::Realm, R::Banished, 1)
                    .when("eligible minions and their cargo")
                    .branch(Branch::PerItem),
            ]);
            true
        }
        MoveToAdjacentWaterSite => {
            t.extend([
                choice(Controller),
                read(Location, R::Water, Present).at(Scope::Adjacent),
            ]);
            t.extend(
                [write(Source, R::Location, Replace), emit(Source, E::Move)]
                    .map(|term| term.at(Scope::Adjacent).when("water site in source region")),
            );
            true
        }
    }
}

fn condition(t: &mut Vec<Term>, spec: MinionConditionSpec) -> bool {
    use MinionConditionSpec::*;
    match spec {
        PowerIfLostLifeThisTurn { bonus } => {
            t.extend([
                read(Controller, R::Life, Observe).when("life lost this turn"),
                write(Source, R::Power, Add)
                    .n(bonus)
                    .layer(Layer::Power)
                    .until(Lifetime::Continuous)
                    .when("controller lost life this turn; unsilenced"),
            ]);
        }
        ChargeAndLethalIfAllyDiedLastTurn => {
            t.extend([
                listen(Ally, E::Death).when("recorded on opponent's last turn"),
                write(Source, R::Keyword, Grant)
                    .when("Charge and Lethal; ally died on opponent's last turn; unsilenced")
                    .until(Lifetime::Continuous)
                    .layer(Layer::Ability),
            ]);
        }
        DisabledUntilNearbyMortalOrBeastDies => {
            t.extend([
                write(Source, R::Disabled, Set)
                    .until(Lifetime::Continuous)
                    .layer(Layer::Restriction)
                    .when("unsilenced and no qualifying death since entry"),
                listen(Each, E::Death)
                    .at(Scope::Nearby)
                    .when("Mortal or Beast"),
                write(Source, R::Disabled, Clear)
                    .when("release this ability's disable when qualifying minion dies, unless held disabled or silenced"),
            ]);
        }
        FreeCastIfAlliedMortalDiedThisTurn => {
            t.extend([
                listen(Ally, E::Death).when("Mortal this turn"),
                write(Source, R::CastCost, Replace)
                    .n(0)
                    .when("casting player recorded an allied Mortal death this turn"),
            ]);
        }
        CastEliteOrUniqueDiesIfLeaves => {
            t.extend([
                read(Location, R::Site, Present).when("Elite or Unique non-Rubble site"),
                write(Source, R::Location, Grant).when("alternative cast destination"),
                listen(Source, E::Summoned).when("record first summoning square"),
                write(Source, R::Activation, Set)
                    .until(Lifetime::Permanent)
                    .when("summoning square remembered"),
                listen(Source, E::Move),
                read(Source, R::Location, Observe)
                    .when("different square from first recorded summon, or in void"),
            ]);
            t.extend(
                [write(Source, R::Existence, Remove), emit(Source, E::Death)]
                    .map(|term| term.when("left summoning site while ability enabled")),
            );
        }
        LeapOverAdjacentSites => {
            t.push(
                read(Location, R::Site, Present)
                    .at(Scope::Adjacent)
                    .when("site jumped over"),
            );
            t.push(
                write(Source, R::SelfMovement, Grant)
                    .n(1)
                    .when("leap entirely over adjacent sites in one step"),
            );
        }
        SacrificeSkeletonToSummonFromCemetery {
            mana_cost,
            use_skeleton_region,
        } => {
            t.extend([
                read(Controller, R::Cemetery, Present).when("source card"),
                read(Ally, R::Type, Present).when("Skeleton token"),
                read(Ally, R::Location, Observe),
                choice(Controller).when("Skeleton and cemetery occurrence"),
                read(Controller, R::Mana, AtLeast).n(mana_cost),
                write(Controller, R::Mana, Spend).n(mana_cost),
                emit(Ally, E::Sacrifice).when("Skeleton token"),
                write(Ally, R::Existence, Remove).when("sacrificed Skeleton token"),
                transfer(Controller, R::Cemetery, R::Realm, 1).branch(Branch::Success),
                write(Source, R::Control, Set)
                    .branch(Branch::Success)
                    .when("summoning player"),
                write(Source, R::Owner, Set)
                    .branch(Branch::Success)
                    .when("physical owner of the cemetery occurrence"),
            ]);
            if use_skeleton_region {
                t.push(read(Ally, R::Region, Observe).when("region of Skeleton at sacrifice"));
            }
            t.extend(summon(Source).map(|term| {
                term.at(Scope::AtDestination)
                    .branch(Branch::Success)
                    .when(if use_skeleton_region {
                        "Skeleton's square and region"
                    } else {
                        "surface of Skeleton's square"
                    })
            }));
        }
    }
    true
}

fn battle(
    t: &mut Vec<Term>,
    key: &str,
    spec: super::super::battle_rule::ops::BattleRule,
) -> Option<bool> {
    use super::super::battle_rule::ops::BattleRule::*;
    match spec {
        AttackUnits { limit } => {
            t.push(
                write(Source, R::Attack, Grant)
                    .range(1, Some(limit as i32))
                    .when("simultaneous targets occupying the same location"),
            );
        }
        MoveAttackedAllyAdjacent if key == "AttackResponse/0" => {
            t.extend([
                listen(Ally, E::Attack).when("attacked ally before defense"),
                write(Source, R::CastCost, Grant)
                    .when("permission to cast in attack response window"),
            ]);
        }
        MoveAttackedAllyAdjacent if key == "AttackResponse/1" => {
            t.push(choice(Controller).branch(Branch::Optional));
            t.extend(
                [
                    write(Ally, R::Location, Replace),
                    emit(Ally, E::Move),
                    emit(Ally, E::Entry).branch(Branch::OnArrival),
                    write(Ally, R::Attack, Prevent).when("evaded ally removed from attack"),
                ]
                .map(|term| {
                    term.at(Scope::Adjacent)
                        .branch(Branch::Optional)
                        .when("attacked ally evades before defense")
                }),
            );
        }
        BoostDefender { .. } if key == "AttackResponse/0" => {
            t.extend([
                read(Ally, R::Defence, Observe).when("ally already defending a site or unit"),
                write(Source, R::CastCost, Grant)
                    .when("permission to cast in defense response window"),
            ]);
        }
        BoostDefender { power } if key == "AttackResponse/1" => {
            t.push(
                write(Ally, R::Power, Add)
                    .n(power)
                    .until(Lifetime::Turn)
                    .when("arrived defender"),
            );
        }
        TeleportWhenAttackedNearby => {
            t.extend([
                listen(Source, E::Attack).when("source is attacked"),
                choice(Controller).branch(Branch::Optional),
                write(Source, R::Location, Replace)
                    .at(Scope::Nearby)
                    .when("teleport to another location or void")
                    .branch(Branch::Optional),
                write(Source, R::Region, Replace)
                    .when("may teleport into void")
                    .branch(Branch::Optional),
                write(Source, R::Attack, Prevent)
                    .when("evaded unit removed from pending attack")
                    .branch(Branch::Optional),
                emit(Source, E::Move).branch(Branch::Optional),
                emit(Source, E::Entry)
                    .branch(Branch::Optional)
                    .branch(Branch::OnArrival),
            ]);
        }
        ForbidAttackAndDefense => {
            t.extend([R::Attack, R::Defence].map(|resource| {
                write(Source, resource, Prevent)
                    .layer(Layer::Restriction)
                    .until(Lifetime::Continuous)
            }));
        }
        DrawOnAvatarStrikeUnlessPaid { life } => {
            t.extend([
                listen(Ally, E::Strike).when("against enemy avatar; before settlement completes"),
                read(Opponent, R::DeathsDoor, Absent),
                read(Opponent, R::Life, AtLeast)
                    .n(life)
                    .when("opponent not at Death’s Door and game still active"),
                choice(Opponent)
                    .branch(Branch::Optional)
                    .when("pay to prevent draw if able"),
                write(Opponent, R::Life, Spend)
                    .n(life)
                    .branch(Branch::Optional),
            ]);
            t.extend(draw(Controller, 1).map(|term| {
                term.branch(Branch::Alternative)
                    .when("opponent did not pay")
            }));
        }
        _ => return None,
    }
    Some(true)
}

fn mortality(t: &mut Vec<Term>, spec: core::ops::Mortality) -> bool {
    use self::core::ops::Mortality::*;
    match spec {
        OnNearbyEvilDeath { life } => {
            t.extend([
                listen(Each, E::Death).at(Scope::Nearby).when("Evil minion"),
                write(Each, R::Life, Add)
                    .n(-i32::from(life))
                    .when("controller of the minion treated as Evil by the active site"),
            ]);
            return true;
        }
        HealBearerAndBanishSelf { minions_only } => {
            let eligible = if minions_only {
                "unsacrificed minion bearer would die"
            } else {
                "unsacrificed bearer would die"
            };
            t.extend([
                listen(Bearer, E::Replacement).when(eligible),
                read(Source, R::Equipment, Present).when("carried by bearer and unsilenced"),
                write(Bearer, R::Damage, Clear)
                    .layer(Layer::Replacement)
                    .when(eligible),
                transfer(Source, R::Realm, R::Banished, 1)
                    .layer(Layer::Replacement)
                    .when(eligible),
            ]);
        }
        LifeLossPerNearbySite { amount } => {
            t.extend([
                read(Location, R::Site, Present)
                    .at(Scope::Nearby)
                    .when("non-Rubble sites near any occupied square"),
                read(Location, R::Control, Observe).at(Scope::Nearby),
                write(Each, R::Life, Add)
                    .n(-i32::from(amount))
                    .at(Scope::Nearby)
                    .branch(Branch::PerItem)
                    .when("one life adjustment per nearby site to its controller"),
            ]);
            return true;
        }
        BanishKilledMinionAndCopies { search_owner } => {
            t.extend([
                listen(Selected, E::Replacement)
                    .when("banishable minion about to die with source credited"),
                write(Each, R::Existence, Remove)
                    .when("killed minion and matching copies subject to banishment"),
                write(Each, R::Banished, Create)
                    .when("killed minion and matching copies subject to banishment"),
            ]);
            if search_owner {
                for zone in [R::Cemetery, R::Hand, R::Spellbook] {
                    t.extend([
                        read(Owner, zone, Observe).when("copies held by dying minion's owner"),
                        transfer(Owner, zone, R::Banished, 1)
                            .branch(Branch::PerItem)
                            .when("each matching accessible copy"),
                    ]);
                }
                t.extend([
                    read(Owner, R::Search, Observe).when("spellbook access limits"),
                    Term::new(Controller, Op::Hidden)
                        .when("search opposing spellbook if applicable"),
                    write(Owner, R::DeckOrder, Reorder)
                        .when("shuffle dying minion owner's spellbook"),
                ]);
            }
        }
        ReturnOtherAllyInstead { diagonal } => {
            let scope = if diagonal {
                Scope::Nearby
            } else {
                Scope::Adjacent
            };
            let eligible = "other allied minion would die without being sacrificed; source enabled";
            t.extend([
                listen(Ally, E::Replacement).at(scope).when(eligible),
                write(Ally, R::Existence, Prevent)
                    .at(scope)
                    .layer(Layer::Replacement)
                    .when("prevent death through extraction"),
                read(Ally, R::Owner, Observe)
                    .at(scope)
                    .when("recipient of returned minion card"),
                transfer(Ally, R::Realm, R::Hand, 1)
                    .at(scope)
                    .when(eligible),
            ]);
        }
        GenesisAlsoDeathrite { include_depths } => {
            let eligible = if include_depths {
                "here including depths"
            } else {
                "here on surface"
            };
            t.extend([
                listen(Each, E::Death).at(Scope::Here).when(eligible),
                read(Each, R::Abilities, Observe)
                    .at(Scope::Here)
                    .when("enabled minion with printed Genesis standing on active site"),
                emit(Each, E::Genesis)
                    .at(Scope::Here)
                    .branch(Branch::Success)
                    .when("dispatch printed Genesis ability in Deathrite context"),
            ]);
        }
        HealSurvivingDamage { fully } => {
            t.extend([
                listen(Source, E::Damage).when("nonfatal damage after prevention"),
                write(Source, R::Damage, if fully { Clear } else { Replace }).when(if fully {
                    "heal fully when damage is survived"
                } else {
                    "restore prior damage when hit is survived"
                }),
            ]);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directional_primitives_compose_the_cost_with_the_effect() {
        use self::core::ops::AimCost::*;
        for (cost, payment) in [
            (Tap, write(Source, R::Tapped, Set)),
            (OncePerTurn, write(Source, R::Activation, Set).until(Lifetime::Turn)),
            (OncePerGame, write(Source, R::Activation, Set).until(Lifetime::Permanent)),
        ] {
            for n in [1, 7] {
                for (plan, branch) in [
                    (cost.projectile(n), Branch::Success),
                    (cost.volley(n), Branch::PerItem),
                ] {
                    let mut terms = vec![];
                    aim(&mut terms, plan);
                    assert!(terms.contains(&payment));
                    assert!(terms.iter().any(|t| t.op == Op::Write(R::Stealth, Clear)));
                    let mut hits = terms.iter().filter(|t| t.op == Op::Emit(E::Damage));
                    let hit = hits.next().unwrap();
                    assert!(hits.next().is_none());
                    assert_eq!((hit.role, hit.branch, hit.scope), (Selected, branch, Scope::AlongPath));
                    assert_eq!(hit.quantity, emit(Selected, E::Damage).n(n).quantity);
                }
            }
        }
    }

    #[test]
    fn mana_activation_uses_typed_amount_without_emitting_tap() {
        for amount in [1, 7] {
            let mut terms = vec![];
            assert!(unit_ability(
                &mut terms,
                UnitRuleAbilitySpec {
                    once_per_turn: false,
                    effect: UnitRuleAbilityEffectSpec::TapGainMana { amount },
                }
            ));
            assert!(
                terms.contains(
                    &write(Controller, R::Mana, Add)
                        .n(amount)
                        .until(Lifetime::Turn)
                )
            );
            assert!(!terms.iter().any(|term| term.op == Op::Emit(E::Tap)));
        }
    }
}
