use super::*;
use crate::catalog::{entry_constraint, prompted_genesis, shot_rule, shot_trigger};

pub(super) fn project(
    t: &mut Vec<Term>,
    slots: &Slots,
    key: &str,
    binding: &str,
    source: Option<&Bound>,
) -> Option<bool> {
    match binding {
        "shot_rule" => match source? {
            Bound::ShotRule(rule) => spell(t, key, *rule),
            Bound::ShotRecast => recast_permission(t),
            _ => return None,
        },
        "shot_trigger" => {
            let Bound::ShotTrigger(rule) = source? else { return None };
            trigger(t, key, *rule);
        }
        "unit_projectile_rule" => projectile(t, slots.printed.unit_projectile?.op),
        "prompted_genesis" => {
            let Bound::PromptedGenesis(rule) = source? else { return None };
            genesis(t, *rule);
        }
        "entry_constraint" => {
            use entry_constraint::ops::EntryConstraint::*;
            match slots.entry_constraint?.1 {
                Outerbound => t.extend([
                    read(Source, R::Location, Observe).when("check every occupied location"),
                    write(Source, R::Disabled, Set)
                        .when("no occupied square has fewer than four other adjacent squares")
                        .layer(Layer::Restriction)
                        .until(Lifetime::Continuous),
                ]),
                ImmuneToDisable => t.push(
                    write(Source, R::Disabled, Prevent)
                        .layer(Layer::Restriction)
                        .until(Lifetime::Continuous),
                ),
            }
        }
        _ => return None,
    }
    Some(true)
}

fn collision(t: &mut Vec<Term>, role: Role, bound: Option<u8>) {
    t.extend([
        choice(Controller).when("projectile direction"),
        read(role, R::Location, Present)
            .at(Scope::AlongPath)
            .when(bound.map_or_else(
                || "eligible collision before leaving the realm".into(),
                |n| format!("eligible collision at most {n} steps from origin"),
            )),
    ]);
}

fn recast_permission(t: &mut Vec<Term>) {
    t.extend([
        read(Controller, R::Cemetery, Present).when("this spell occurrence"),
        write(Source, R::Abilities, Grant).when("permission to cast from cemetery"),
        transfer(Controller, R::Cemetery, R::Banished, 1)
            .when("cast from cemetery")
            .branch(Branch::Success),
    ]);
}

fn spell(t: &mut Vec<Term>, key: &str, rule: shot_rule::ops::ShotRule) {
    use shot_rule::ops::ShotRule::*;
    match rule {
        Volley {
            count,
            damage: n,
            range,
            redirect,
            ..
        } => {
            collision(t, Selected, range);
            if redirect {
                t.push(
                    choice(Controller)
                        .branch(Branch::PerItem)
                        .when("choose direction separately for each shot"),
                );
            }
            t.push(
                read(Selected, R::Location, Observe)
                    .range(count.map_or(0, i32::from), count.map(i32::from))
                    .when("number of sequential projectiles; X if chosen as cast operand"),
            );
            t.extend(damage(Selected, n.into()).map(|term| {
                term.at(Scope::AlongPath)
                    .branch(Branch::PerItem)
                    .when("one eligible target per projectile")
            }));
        }
        DisableAdjacent { damage: n } => {
            collision(t, Selected, None);
            for (resource, change) in [(R::Disabled, Set), (R::Ward, Clear), (R::Stealth, Clear)] {
                let term = write(Each, resource, change)
                    .at(Scope::Adjacent)
                    .branch(Branch::Success)
                    .when("unit in a matching region adjacent to impact");
                t.push(if resource == R::Disabled {
                    term.until(Lifetime::NextTurn)
                } else {
                    term
                });
            }
            t.extend(
                damage(Selected, n.into())
                    .map(|term| term.at(Scope::AtDestination).when("impact target")),
            );
        }
        Explode { .. } if key == "Cast/0" => collision(t, Selected, None),
        Explode { center, adjacent } => {
            for (scope, amount) in [(Scope::AtDestination, center), (Scope::Adjacent, adjacent)] {
                t.extend(damage(Each, amount.into()).map(|term| {
                    term.at(scope)
                        .branch(Branch::Success)
                        .branch(Branch::PerItem)
                        .when("impact region")
                }));
            }
        }
        PierceAll { damage: n } => {
            collision(t, Each, None);
            t.extend(
                damage(Each, n.into())
                    .map(|term| term.at(Scope::AlongPath).branch(Branch::PerItem)),
            );
        }
        PierceOptional { damage: amounts } => {
            collision(t, Selected, Some(amounts.len() as u8));
            for (step, n) in amounts.into_iter().enumerate() {
                t.push(
                    choice(Controller)
                        .branch(Branch::Optional)
                        .when(format!("eligible unit at step {}", step + 1)),
                );
                t.extend(damage(Selected, n.into()).map(|term| {
                    term.at(Scope::AlongPath)
                        .branch(Branch::Optional)
                        .when(format!("up to one target at step {}", step + 1))
                }));
            }
        }
        Bounce { damage: amounts } => {
            for (stage, n) in amounts.into_iter().enumerate() {
                let prior = stage.checked_sub(1);
                let branch = if prior.is_some() {
                    Branch::Success
                } else {
                    Branch::Always
                };
                let direction = choice(Controller).branch(branch);
                t.push(if stage == 0 {
                    direction.when("initial direction from caster")
                } else {
                    direction.when(format!("shot {} changes direction at the last impact", stage + 1))
                });
                t.extend(damage(Selected, n.into()).map(|term| {
                    term.at(Scope::AlongPath)
                        .branch(branch)
                        .when(format!("eligible hit of shot {}", stage + 1))
                }));
            }
        }
    }
}

fn trigger(t: &mut Vec<Term>, key: &str, rule: shot_trigger::ops::ShotTrigger) {
    use shot_trigger::ops::{OnArrival::*, ShotTrigger::*};
    match rule {
        DistinctDirections {
            mana,
            shots,
            damage: n,
        } => {
            trap_access(t, mana);
            t.push(choice(Controller)
                .branch(Branch::Optional)
                .n(shots)
                .when("distinct cardinal directions"));
            t.extend(damage(Selected, n.into()).map(|term| {
                term.at(Scope::AlongPath)
                    .branch(Branch::Optional)
                    .branch(Branch::PerItem)
                    .when("first target per projectile")
            }));
        }
        DragOnHit { .. } if key == "Activated/0" => {
            t.extend([
                read(Source, R::Tapped, Absent),
                write(Source, R::Tapped, Set),
            ]);
            collision(t, Selected, None);
        }
        DragOnHit { .. } if key == "Activated/1" => {
            t.extend([
                read(Selected, R::Location, Present)
                    .at(Scope::AlongPath)
                    .when("unit hit by projectile"),
                write(Selected, R::Location, Replace)
                    .at(Scope::AlongPath)
                    .when("drag toward source along shot path"),
                emit(Selected, E::Move)
                    .at(Scope::AlongPath)
                    .branch(Branch::PerItem),
                emit(Selected, E::Entry)
                    .at(Scope::AlongPath)
                    .branch(Branch::OnArrival),
            ]);
        }
        DragOnHit { arrival } => {
            t.push(
                choice(Controller)
                    .branch(Branch::Optional)
                    .branch(Branch::OnArrival),
            );
            let condition = match arrival {
                Fight => emit(Source, E::Attack).when("may fight dragged unit after arrival"),
                Strike => emit(Source, E::Strike).when("may strike dragged unit after arrival"),
                Submerge => write(Selected, R::Region, Replace)
                    .when("may submerge dragged unit after arrival"),
            };
            t.push(condition.branch(Branch::Optional).branch(Branch::OnArrival));
        }
    }
}

fn projectile(t: &mut Vec<Term>, rule: d::UnitProjectileRuleSpec) {
    use d::UnitProjectileRuleSpec::*;
    let n = match rule {
        SacrificeUndeadShoot { damage } => {
            t.extend([
                choice(Controller).when("Undead sacrifice supplies origin"),
                read(Ally, R::Type, Present).when("Undead minion"),
                emit(Ally, E::Sacrifice),
                write(Ally, R::Existence, Remove),
                emit(Ally, E::Death),
            ]);
            damage
        }
        EndTurnShoot { damage } => {
            t.push(listen(Source, E::End).when("controller's turn"));
            damage
        }
    };
    collision(t, Selected, None);
    t.extend(
        damage(Selected, n.into()).map(|term| term.at(Scope::AlongPath).branch(Branch::Success)),
    );
}

fn genesis(t: &mut Vec<Term>, rule: prompted_genesis::ops::PromptedGenesis) {
    use prompted_genesis::ops::{Outcome, PromptedGenesis::*, Reach};
    match rule {
        Select {
            reach,
            select,
            optional,
            outcome,
        } => {
            let area = match reach {
                Reach::Here => Scope::Here,
                Reach::Anywhere => Scope::Realm,
                Reach::Adjacent => Scope::Adjacent,
                Reach::Nearby => Scope::Nearby,
            };
            let branch = if optional {
                Branch::Optional
            } else {
                Branch::Always
            };
            t.extend(
                [
                    read(Selected, R::Type, Present).when(format!("{:?}", select.subject())),
                    choice(Controller),
                ]
                .map(|term| term.at(area).branch(branch)),
            );
            if select.subject() == prompted_genesis::ops::Subject::AlliedMinion {
                t.push(read(Selected, R::Control, Present).at(area).branch(branch).when("ally"));
            }
            target_checks(t, select, area, branch);
            let apply = |term: Term| term.at(area).branch(branch);
            match outcome {
                Outcome::Kill => {
                    t.extend(
                        [
                            write(Selected, R::Existence, Remove),
                            emit(Selected, E::Death).branch(Branch::Success),
                        ]
                        .map(apply),
                    );
                }
                Outcome::Burrow => t.extend(
                    [
                        read(Selected, R::Region, Observe).when("surface over qualifying land"),
                        write(Selected, R::Region, Replace).when("underground"),
                    ]
                    .map(apply),
                ),
                Outcome::Disable => t.push(apply(
                    write(Selected, R::Disabled, Set)
                        .until(Lifetime::NextTurn)
                        .when("modifiable minion"),
                )),
                Outcome::Strike => t.extend(
                    [read(Source, R::Power, Observe), emit(Selected, E::Strike)].map(apply),
                ),
                Outcome::Ward => t.push(apply(write(Selected, R::Ward, Set))),
                Outcome::ReturnToHand => t.extend(
                    [
                        read(Selected, R::Owner, Observe),
                        transfer(Selected, R::Realm, R::Hand, 1).when("return to owner's hand"),
                    ]
                    .map(apply),
                ),
            }
        }
        AdjacentArea { damage: n, disable } => {
            t.push(
                choice(Controller)
                    .at(Scope::Adjacent)
                    .when("choose a location"),
            );
            t.extend(damage(Each, n.into()).map(|term| {
                term.at(Scope::Adjacent)
                    .when("other than avatars at the chosen location")
            }));
            if disable {
                t.push(
                    write(Each, R::Disabled, Set)
                        .until(Lifetime::NextTurn)
                        .at(Scope::Adjacent)
                        .when("modifiable minions at chosen location before Deathrites"),
                );
            }
        }
        MayTeleportToLastKillerAndStrike => {
            t.extend([
                read(Selected, R::Existence, Present)
                    .when("unit that killed an ally on prior turn"),
                read(Selected, R::Location, Observe),
                choice(Controller).branch(Branch::Optional),
                write(Source, R::Location, Replace)
                    .branch(Branch::Optional)
                    .when("teleport to credited killer"),
                emit(Source, E::Move).branch(Branch::Optional),
                emit(Selected, E::Strike)
                    .branch(Branch::OnArrival)
                    .when("source and target share location after teleport"),
            ]);
        }
        MoveWeakerHere {
            adjacent_site,
            ignore_regions,
            may_strike,
        } => {
            t.extend([
                choice(Controller),
                read(Source, R::Power, Observe),
                read(Selected, R::Targetable, Present),
                read(Selected, R::Power, Observe)
                    .at(if adjacent_site {
                        Scope::Adjacent
                    } else {
                        Scope::Realm
                    })
                    .when("strictly weaker minion")
                    .when(if ignore_regions {
                        "ignore region differences"
                    } else {
                        "region must qualify"
                    }),
                write(Selected, R::Location, Replace).at(Scope::Here),
                emit(Selected, E::Move),
            ]);
            if may_strike {
                t.push(
                    emit(Selected, E::Strike)
                        .branch(Branch::OnArrival)
                        .branch(Branch::Optional),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shot_rule::ops::ShotRule;

    #[test]
    fn cemetery_recast_clause_transfers_without_repeating_projectile_damage() {
        let card = crate::catalogue().into_iter().find(|c| c.name == "Ghostfire").unwrap();
        let mut slots = crate::catalog::bind_cards(std::slice::from_ref(&card));
        let [(0, Bound::ShotRule(ShotRule::Volley { damage, .. })), (2, Bound::ShotRecast)] =
            slots[0].sources.as_mut_slice() else { panic!("expected shot and recast permission") };
        *damage = 7;
        let mut cast = vec![];
        let mut recast = vec![];
        for ((_, rule), key, terms) in [
            (&slots[0].sources[0], "Cast/0", &mut cast),
            (&slots[0].sources[1], "Cast/1", &mut recast),
        ] {
            assert_eq!(project(terms, &slots[0], key, "shot_rule", Some(rule)), Some(true));
        }
        assert!(cast.iter().any(|term| term.op == Op::Emit(E::Damage)
            && term.quantity
                == Some(Bounds {
                    min: 7,
                    max: Some(7)
                })));
        assert!(
            recast
                .iter()
                .any(|term| term.op == Op::Transfer(R::Cemetery, R::Banished))
        );
        assert!(!recast.iter().any(|term| term.op == Op::Emit(E::Damage)));
    }

    #[test]
    fn frost_projectile_clears_ward_and_stealth_before_resolving_impact_damage() {
        let mut terms = vec![];
        spell(
            &mut terms,
            "Cast/0",
            ShotRule::DisableAdjacent { damage: 5 },
        );
        let ward = terms
            .iter()
            .position(|term| term.op == Op::Write(R::Ward, Clear))
            .unwrap();
        let stealth = terms
            .iter()
            .position(|term| term.op == Op::Write(R::Stealth, Clear))
            .unwrap();
        let impact = terms
            .iter()
            .position(|term| term.op == Op::Emit(E::Damage))
            .unwrap();
        assert!(ward < impact && stealth < impact);
        assert_eq!(
            terms[impact].quantity,
            Some(Bounds {
                min: 5,
                max: Some(5)
            })
        );
    }
}
