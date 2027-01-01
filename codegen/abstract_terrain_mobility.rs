use super::core::ops::Travel;
use super::core::ops::*;
use super::*;

pub(super) fn project(t: &mut Vec<Term>, input: RuleInput<'_>) -> Option<bool> {
    let RuleInput { card: c, slots, clause, key, binding, .. } = input;
    let scope = |diagonal| {
        if diagonal {
            Scope::Nearby
        } else {
            Scope::Adjacent
        }
    };
    match binding {
        "travel" => travel(t, *core::occurrence(c, key, clause, core::TRAVEL)?, key),
        "relocation" => match *core::occurrence(c, key, clause, core::RELOCATION)? {
            RelocationSpell::TeleportAllyToSurface => {
                select(t, Location);
                t.extend([
                    read(Location, R::Site, Present),
                    read(Location, R::Ward, Observe),
                    write(Location, R::Ward, Clear).when("hostile site Ward"),
                    choice(Controller).when("ally and orientation at a legal destination"),
                    write(Ally, R::Region, Replace).when("surface"),
                ]);
                t.extend(movement(Ally).map(|x| x.at(Scope::AtDestination).when("teleport")));
            }
            RelocationSpell::TeleportAllyThenDraw {
                diagonal,
                draw: cards,
            } => {
                if key == "Cast/0" {
                    choose(t, Ally);
                    t.push(choice(Controller).when("destination"));
                    t.extend(
                        movement(Ally)
                            .map(|term| term.at(scope(diagonal)).when("teleport; no traversal")),
                    );
                } else {
                    zones::choose_draw(t, cards);
                }
            }
            RelocationSpell::StepToWaterThenSubmerge { diagonal } => {
                call_of_sea(t, key, scope(diagonal));
            }
            RelocationSpell::ExchangeLocations { minions, artifacts } => {
                for role in [Selected, Secondary] {
                    select(t, role);
                    t.extend(movement(role).map(|term| term.when(format!("swap locations with other selected participant; minions={minions}; artifacts={artifacts}"))));
                }
            }
            RelocationSpell::DiagonalTeleport {
                minions,
                artifacts,
                auras,
            } => {
                select(t, Selected);
                t.push(choice(Controller).when("diagonal destination"));
                t.extend(movement(Selected).map(|term| term.at(Scope::Nearby)
                    .when(format!("teleport diagonally; minions={minions}; artifacts={artifacts}; auras={auras}"))));
            }
            RelocationSpell::PushSurfaceCardinal { artifacts, auras } => {
                t.push(choice(Controller).when("cardinal direction"));
                t.extend(forced_step(Each).map(|term| {
                    term.at(Scope::Adjacent)
                        .when(format!("surface; artifacts={artifacts}; auras={auras}"))
                }));
            }
            RelocationSpell::RotateSurfaceSquare { artifacts, auras } => {
                if key == "Cast/0" {
                    t.push(choice(Controller).when("clockwise or counterclockwise"));
                } else {
                    t.extend(forced_step(Each).map(|term| term.at(Scope::Adjacent)
                        .when(format!("rotate occupants of selected two-by-two surface area; artifacts={artifacts}; auras={auras}"))));
                }
            }
            RelocationSpell::FloodLineFromAlliedWater { enemies_only } => {
                t.extend([
                    read(Ally, R::Water, Present).when("allied water site"),
                    choice(Controller).when("origin and cardinal direction"),
                    write(Location, R::Water, Set)
                        .at(Scope::AlongPath)
                        .until(Lifetime::Turn)
                        .when("existing sites along the line, including eligible destinations"),
                ]);
                let who = if enemies_only { Enemy } else { Each };
                t.extend(forced_step(who).map(|term| {
                    term.at(Scope::AlongPath)
                        .branch(Branch::PerItem)
                        .when("eligible source and next square are both sites; each successive step of overflow")
                }));
            }
        },
        "movement_rules" => {
            let rule = slots.movement.iter().find(|r| r.text == clause)?.op;
            match rule {
                d::MovementRuleSpec::ProtectNearbyEnemyMove => t.push(
                    continuous(write(Ally, R::Movement, Prevent), Layer::Restriction)
                        .at(Scope::Nearby)
                        .when("enemy spells and abilities moving allies"),
                ),
                d::MovementRuleSpec::ProtectNearbySubmerge => t.push(
                    continuous(write(Ally, R::Region, Prevent), Layer::Restriction)
                        .at(Scope::Nearby)
                        .when("submerging"),
                ),
                d::MovementRuleSpec::DragOnSubmerge => t.extend([
                    listen(Source, E::Move).when("submerges"),
                    choice(Controller)
                        .branch(Branch::Optional)
                        .when("another eligible minion here"),
                    write(Selected, R::Region, Set)
                        .at(Scope::Here)
                        .branch(Branch::Optional)
                        .when("submerge"),
                    emit(Selected, E::Move)
                        .at(Scope::Here)
                        .branch(Branch::Success)
                        .when("accepted drag changes depth"),
                ]),
                d::MovementRuleSpec::DamageOtherOnStop(amount) => {
                    t.extend([
                        listen(Source, E::Move).when("stops"),
                        choice(Controller).branch(Branch::Optional),
                    ]);
                    let start = t.len();
                    random(t);
                    for term in &mut t[start..] {
                        term.branch = Branch::Optional;
                    }
                    t.extend(damage(Selected, amount.into()).map(|term| {
                        term.at(Scope::Here)
                            .branch(Branch::Optional)
                            .when("another random unit there")
                    }));
                }
            }
        }
        "destination_price" => match *core::occurrence(c, key, clause, core::DESTINATION_PRICE)? {
            DestinationPrice::Rarity {
                target,
                nearby,
                less,
            } => {
                let at = if nearby { Scope::Nearby } else { Scope::Here };
                t.extend([
                    read(Selected, R::Type, Observe).when(format!("{target:?} minion to cast")),
                    continuous(
                        write(Any, R::CastCost, Add).n(-i32::from(less)),
                        Layer::Restriction,
                    )
                    .at(at)
                    .when("eligible minion cast destination"),
                ]);
            }
            DestinationPrice::Dragon {
                less,
                waive_threshold,
            } => {
                t.extend([
                    read(Selected, R::Type, Present).when("Dragon"),
                    continuous(
                        write(Any, R::CastCost, Add).n(-i32::from(less)),
                        Layer::Restriction,
                    )
                    .at(Scope::Here)
                    .when("Dragon cast here"),
                ]);
                if waive_threshold {
                    t.push(
                        continuous(write(Any, R::CastThreshold, Prevent), Layer::Restriction)
                            .at(Scope::Here)
                            .when("waives Dragon's threshold requirement"),
                    );
                }
            }
        },
        "end_movement" => match *core::occurrence(c, key, clause, core::END_MOVEMENT)? {
            EndMovement::MayCrossTopBottom { gain_stealth } => {
                t.push(
                    choice(Controller)
                        .branch(Branch::Optional)
                        .when("eligible edge crossing"),
                );
                t.extend(movement(Source).map(|term| {
                    term.at(Scope::OuterRows)
                        .branch(Branch::Optional)
                        .when("cross top or bottom boundary to opposite edge")
                }));
                if gain_stealth {
                    t.push(write(Source, R::Stealth, Set).branch(Branch::Success));
                }
            }
            EndMovement::TakeArtifact { loose_only } => t.extend([
                choice(Controller).when("if more than one eligible artifact"),
                read(Selected, R::Equipment, Present)
                    .at(Scope::Here)
                    .when(if loose_only {
                        "loose artifact"
                    } else {
                        "eligible artifact"
                    }),
                write(Source, R::Equipment, Grant)
                    .at(Scope::Here)
                    .branch(Branch::Success),
            ]),
        },
        "water_pursuit" => match *core::occurrence(c, key, clause, core::WATER_PURSUIT)? {
            WaterPursuit::FightOnArrival { enemies_only } => {
                let entrant = if enemies_only { Enemy } else { Selected };
                t.extend([
                    listen(entrant, E::Entry)
                        .at(Scope::Region)
                        .when("enters source's body of water"),
                    choice(Controller)
                        .branch(Branch::Optional)
                        .when("source pursues entrant"),
                ]);
                t.extend(movement(Source).map(|term| {
                    term.at(Scope::AtDestination)
                        .branch(Branch::Success)
                        .when("travel to entrant")
                }));
                t.extend([
                    emit(Source, E::Strike).branch(Branch::OnArrival),
                    emit(entrant, E::Strike)
                        .branch(Branch::OnArrival)
                        .when("retaliation during fight"),
                    write(entrant, R::Damage, Add).branch(Branch::OnArrival),
                    write(Source, R::Damage, Add).branch(Branch::OnArrival),
                ]);
            }
        },
        _ => return None,
    }
    Some(true)
}

fn travel(t: &mut Vec<Term>, op: Travel, key: &str) {
    match op {
        Travel::TrailThisTurn {
            movement,
            prevent_interception,
            damage: amount,
        } => match key {
            "Cast/0" => {
                choose(t, Ally);
                t.push(
                    write(Ally, R::Movement, Add)
                        .n(movement)
                        .until(Lifetime::Turn),
                );
            }
            "Cast/1" if prevent_interception => t.push(
                write(Ally, R::Attack, Prevent)
                    .layer(Layer::Restriction)
                    .until(Lifetime::Turn)
                    .when("interceptions against marked ally"),
            ),
            "Cast/2" => t.extend([
                listen(Ally, E::Move).at(Scope::AlongPath),
                write(Location, R::Location, Grant)
                    .at(Scope::AlongPath)
                    .until(Lifetime::Turn)
                    .when("record square departed by marked ally"),
            ]),
            "Cast/3" => {
                t.push(listen(Ally, E::Move).when("stops"));
                t.extend(damage(Each, amount.into()).map(|term| {
                    term.at(Scope::AlongPath)
                        .when("unit occupying a recorded location")
                }));
            }
            _ => {}
        },
        Travel::AllyFires {
            move_shooter,
            arrival,
        }
        | Travel::TapBearerToFire {
            move_shooter,
            arrival,
        } => {
            let equipped = matches!(op, Travel::TapBearerToFire { .. });
            let actor = if equipped { Bearer } else { Ally };
            match key {
                "Static/0" => t.push(
                    continuous(write(Bearer, R::Abilities, Grant), Layer::Ability)
                        .when("tap for projectile and follow-through"),
                ),
                "Cast/0" | "Activated/0" => {
                    if equipped {
                        t.extend([
                            read(Bearer, R::Tapped, Absent),
                            read(Bearer, R::Disabled, Absent),
                            write(Bearer, R::Tapped, Set),
                        ]);
                    } else {
                        choose(t, actor);
                    }
                    t.extend([
                        choice(Controller).when("projectile direction"),
                        read(Each, R::Location, Observe)
                            .at(Scope::AlongPath)
                            .when("projectile checks for hit"),
                    ]);
                }
                "Cast/1" | "Activated/1" => {
                    let moved = if move_shooter { actor } else { Selected };
                    t.extend(movement(moved).map(|term| {
                        term.at(Scope::AlongPath)
                            .branch(Branch::Success)
                            .when("projectile hits a unit; drag along projectile path")
                    }));
                }
                "Cast/2" | "Activated/2" => {
                    t.push(choice(Controller).branch(Branch::OnArrival));
                    match arrival {
                        OnArrival::Strike | OnArrival::Fight => {
                            t.extend([
                                emit(actor, E::Strike).branch(Branch::OnArrival),
                                write(Selected, R::Damage, Add).branch(Branch::OnArrival),
                            ]);
                            if arrival == OnArrival::Fight {
                                t.extend([
                                    emit(Selected, E::Strike).branch(Branch::OnArrival),
                                    write(actor, R::Damage, Add).branch(Branch::OnArrival),
                                ]);
                            }
                        }
                        OnArrival::Submerge => t.push(
                            write(Selected, R::Region, Set)
                                .branch(Branch::OnArrival)
                                .when("submerge"),
                        ),
                    }
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn travel_occurrences_keep_movement_and_damage_operands_separate() {
        let rule = Travel::TrailThisTurn {
            movement: 7,
            prevent_interception: true,
            damage: 4,
        };
        let mut movement_terms = Vec::new();
        travel(&mut movement_terms, rule, "Cast/0");
        assert!(movement_terms.iter().any(|term| {
            term.op == Op::Write(R::Movement, Add)
                && term.quantity
                    == Some(Bounds {
                        min: 7,
                        max: Some(7),
                    })
        }));
        assert!(
            !movement_terms
                .iter()
                .any(|term| term.op == Op::Emit(E::Damage))
        );

        let mut damage_terms = Vec::new();
        travel(&mut damage_terms, rule, "Cast/3");
        assert!(damage_terms.iter().any(|term| {
            term.op == Op::Emit(E::Damage)
                && term.quantity
                    == Some(Bounds {
                        min: 4,
                        max: Some(4),
                    })
                && term.scope == Scope::AlongPath
        }));
        assert!(
            !damage_terms
                .iter()
                .any(|term| term.op == Op::Write(R::Movement, Add))
        );
    }
}

fn call_of_sea(t: &mut Vec<Term>, key: &str, origin: Scope) {
    if key == "Cast/0" {
        t.extend([
            choice(Controller).when("target water site"),
            read(Location, R::Water, Present).at(Scope::AtDestination),
            write(Location, R::Ward, Clear)
                .at(Scope::AtDestination)
                .when("enemy site's Ward cancels spell"),
            read(Each, R::Disabled, Absent)
                .at(origin)
                .when("candidate for initial step"),
            read(Each, R::SelfMovement, Present)
                .at(origin)
                .when("one-step reachability to the selected site determines initial movers"),
        ]);
        t.extend(movement(Each).map(|term| {
            term.at(Scope::AtDestination)
                .when("collective relocation of eligible surface minions toward chosen site")
        }));
    } else {
        t.extend([
            read(Location, R::Water, Present)
                .at(Scope::AtDestination)
                .when("target still water once preceding movements settle"),
            write(Each, R::Region, Set)
                .at(Scope::AtDestination)
                .when("submerge eligible surface minions and their cargo at target site"),
            emit(Each, E::Move)
                .at(Scope::AtDestination)
                .branch(Branch::Success)
                .when("successful submersion"),
        ]);
    }
}

#[cfg(test)]
mod call_of_sea_tests {
    use super::*;

    #[test]
    fn call_of_sea_checks_reachability_instead_of_bypassing_it() {
        let mut terms = Vec::new();
        call_of_sea(&mut terms, "Cast/0", Scope::Adjacent);
        assert!(
            terms
                .iter()
                .any(|term| term.op == Op::Read(R::SelfMovement, Present))
        );
        assert!(terms.iter().all(|term| term.op != Op::ForceStep));
        terms.clear();
        call_of_sea(&mut terms, "Cast/1", Scope::Adjacent);
        assert!(
            terms
                .iter()
                .any(|term| term.op == Op::Write(R::Region, Set))
        );
        assert!(
            terms
                .iter()
                .all(|term| term.op != Op::Read(R::SelfMovement, Present))
        );
    }
}
