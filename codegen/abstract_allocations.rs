//! Project each instruction of a bound allocation plan exactly where it resolves.
use super::*;
use allocations::ops::Plan;
pub(super) fn project(t: &mut Vec<Term>, binding: allocations::Allocation, key: &str) -> bool {
    match (binding.plan, key) {
        (Plan::DividePower { allied, per_point }, "Cast/0") => {
            t.extend([
                read(Ally, R::Type, Present).when(format!("{allied:?}")),
                read(Ally, R::Power, Observe),
                choice(Controller).branch(Branch::Optional),
            ]);
            t.extend(
                damage(Selected, per_point.into())
                    .map(|x| x.at(Scope::Nearby).branch(Branch::PerItem)),
            )
        }
        (
            Plan::Grid {
                aim, ward_centre, ..
            },
            "Cast/0",
        ) => {
            t.push(choice(Controller).when(format!("{aim:?}")));
            if ward_centre {
                t.push(
                    write(Each, R::Ward, Set)
                        .at(Scope::AtDestination)
                        .when("eligible minions at the centre"),
                );
            }
        }
        (
            Plan::Grid {
                cells,
                banish_evil,
                minions_only,
                ..
            },
            "Cast/1",
        ) => {
            if banish_evil {
                t.extend([
                    transfer(Owner, R::Realm, R::Banished, 1)
                        .when("Evil")
                        .branch(Branch::PerItem),
                    write(Each, R::Existence, Remove)
                        .when("Evil minions in footprint before damage"),
                ]);
            }
            if minions_only {
                t.push(read(Each, R::Type, Present).when("minion"));
            }
            t.push(read(Each, R::Location, Observe).when("occupies affected cell"));
            for &(lateral, forward, n) in cells {
                t.extend(damage(Each, n.into()).map(|mut term| {
                    term.damage_cell = Some(DamageCell::Centred { lateral, forward });
                    term.branch(Branch::PerItem)
                }));
            }
        }
        (Plan::TeleportAllies { include_avatar }, "Cast/0") => {
            t.push(write(Ally, R::Location, Replace).when(format!("avatar={include_avatar}")))
        }
        (Plan::BreakWards { initial, .. }, "Cast/0") => {
            select(t, Location);
            t.extend([
                read(Each, R::Type, Present).when("minions at the chosen site"),
                emit(Each, E::Damage)
                    .range(initial.into(), None)
                    .when("one boosted hit per minion"),
                write(Each, R::Damage, Add)
                    .range(0, None)
                    .at(Scope::AtDestination),
                emit(Each, E::Death).branch(Branch::Success),
            ]);
        }
        (Plan::BreakWards { per_ward, .. }, "Cast/1") => t.extend([
            choice(Controller)
                .branch(Branch::Optional)
                .when("allied site or unit"),
            write(Ally, R::Ward, Clear)
                .branch(Branch::PerItem)
                .branch(Branch::Optional),
            write(Each, R::Damage, Add)
                .n(per_ward)
                .until(Lifetime::Resolution)
                .branch(Branch::PerItem)
                .branch(Branch::Optional)
                .when("increase the pending hit for each Ward spent"),
        ]),
        (Plan::Directional, "Cast/0" | "Cast/1") => {
            let (shape, caster) = binding.directional().unwrap();
            directed_packets(t, shape, caster, key);
        }
        (Plan::SummonNearby { dead }, "Cast/0") => {
            t.extend([
                choice(Controller),
                read(Selected, R::Type, Present).when(format!("{dead:?}")),
                transfer(Any, R::Cemetery, R::Realm, 1),
            ]);
            t.extend([
                read(Any, R::Cemetery, Present),
                read(Selected, R::Owner, Observe),
                choice(Controller)
                    .at(Scope::Nearby)
                    .when("legal destination for reserved minion"),
                write(Selected, R::Control, Replace).when("summoner, original owner retained"),
            ]);
            t.extend(summon(Selected).map(|x| x.at(Scope::Nearby).branch(Branch::Success)));
        }
        (Plan::EachDiscards { caster_first }, "Cast/0") => {
            let seats = if caster_first {
                [Controller, Opponent]
            } else {
                [Opponent, Controller]
            };
            for r in seats {
                t.extend([
                    read(r, R::Hand, Present),
                    choice(r).when("hand nonempty"),
                    transfer(r, R::Hand, R::Cemetery, 1).when("hand nonempty"),
                    emit(r, E::Discard).branch(Branch::Success),
                ])
            }
        }
        (Plan::BottomFromOneCemetery { limit, .. }, "Cast/0") => {
            t.extend([
                choice(Controller).branch(Branch::Optional),
                read(Owner, R::Cemetery, Observe),
                read(Selected, R::Type, Observe).when("sites to Atlas, spells to Spellbook"),
            ]);
            for zone in [R::Atlas, R::Spellbook] {
                t.push(
                    Term::new(Owner, Op::Transfer(R::Cemetery, zone))
                        .range(0, Some(limit.into()))
                        .when("one cemetery, shared limit"),
                )
            }
            t.push(write(Owner, R::DeckOrder, Reorder).when("bottom"));
        }
        (Plan::FillVoids { limit }, "Cast/0") => t.extend([
            choice(Controller),
            read(Location, R::Site, Absent),
            write(Location, R::Site, Create)
                .range(0, Some(limit.into()))
                .when("Rubble"),
        ]),
        (Plan::SlideToLimit { .. }, "Cast/0") => {
            t.extend([
                choice(Controller),
                read(Selected, R::Control, Observe),
                read(Selected, R::Disabled, Present).when("if enemy"),
                read(Location, R::Site, Observe).at(Scope::AlongPath),
            ]);
            t.extend(forced_step(Selected).map(|x| {
                x.when("each legal cardinal step to limit")
                    .branch(Branch::PerItem)
            }));
        }
        (Plan::WrapColumns { .. }, "Cast/0") => {
            t.extend([
                choice(Controller),
                read(Each, R::Movement, Observe)
                    .when("edge lock, immovable sites and blocked columns"),
                read(Location, R::Site, Observe).when("edge adjacency preserved"),
                write(Each, R::Site, Reorder).when("legal north or south shift with wrap"),
                write(Each, R::Location, Replace).when("occupants of shifted sites"),
            ]);
        }
        (
            Plan::BottomFromOneCemetery { .. }
            | Plan::SlideToLimit { .. }
            | Plan::WrapColumns { .. },
            "Cast/1",
        ) => {
            t.extend(draw(Controller, binding.plan.draw() as i32));
        }
        (Plan::Carry { from, .. }, "Cast/0") => {
            t.push(choice(Controller).when(format!("{from:?}")));
            match from {
                allocations::ops::Origin::AlliedSites => t.extend([
                    read(Location, R::Site, Present),
                    read(Location, R::Control, Observe)
                        .when("chosen allied sites, forward across surface"),
                ]),
                allocations::ops::Origin::Projectile => t.push(
                    read(Source, R::Location, Observe).when("piercing projectile, exclude caster"),
                ),
            }
        }
        (Plan::Carry { .. }, "Cast/1") => {
            t.extend(forced_step(Each).map(|x| x.at(Scope::AlongPath).branch(Branch::PerItem)));
        }
        (
            Plan::Carry {
                damage: amount,
                disable,
                ..
            },
            "Cast/2",
        ) => {
            match amount {
                allocations::ops::Amount::Fixed(n) => {
                    t.extend(damage(Each, n.into()).map(|x| x.branch(Branch::OnArrival)))
                }
                allocations::ops::Amount::ArrivalCount => t.extend([
                    read(Each, R::Location, Observe)
                        .when("units at stopping square, count carried arrivals"),
                    emit(Each, E::Death)
                        .branch(Branch::OnArrival)
                        .when("lethal damage"),
                    emit(Each, E::Damage)
                        .range(0, None)
                        .branch(Branch::OnArrival)
                        .when("arrival count"),
                    write(Each, R::Damage, Add)
                        .range(0, None)
                        .branch(Branch::OnArrival),
                ]),
            }
            if disable {
                t.push(
                    write(Each, R::Disabled, Set)
                        .until(Lifetime::NextTurn)
                        .branch(Branch::OnArrival),
                )
            }
        }
        _ => return false,
    }
    true
}

fn directed_packets(t: &mut Vec<Term>, shape: allocations::Pattern, caster: &str, key: &str) {
    use allocations::Shape;
    // The first clause is either the additional caster permission or the
    // direction choice. Only the resolving clause emits damage packets.
    if key == "Cast/0" && !caster.is_empty() {
        t.push(read(Ally, R::Type, Present).when(caster));
        t.push(write(Ally, R::Spellcasting, Grant).when("for this spell"));
        return;
    }
    if key == "Cast/0" || !caster.is_empty() {
        let edge = matches!(shape.shape, Shape::Edge(_));
        t.push(
            choice(Controller)
                .n(if shape.twice { 2 } else { 1 })
                .when(if edge {
                    "horizontal from edge, atop sites"
                } else {
                    "distinct cardinal directions, same region"
                }),
        );
    }
    if key == "Cast/0" {
        return;
    }
    assert_eq!(key, "Cast/1", "unexpected directional clause");
    t.push(read(Each, R::Location, Observe));
    if shape.other_at_sites {
        t.push(read(Location, R::Site, Present).when("exclude source"));
    }
    for pass in 0..if shape.twice { 2 } else { 1 } {
        let mut packet = |amount: i16, cell: String, operand: DamageCell| {
            t.extend(damage(Each, amount.into()).map(|mut x| {
                x.damage_cell = Some(operand);
                x.branch(Branch::PerItem)
                    .when(format!("packet {pass}, {cell}"))
            }));
        };
        match shape.shape {
            Shape::Grid(cells) => {
                for &(x, y, n) in cells {
                    packet(
                        n,
                        format!("lateral {x}, forward {y}"),
                        DamageCell::Grid {
                            packet: pass,
                            lateral: x,
                            forward: y,
                        },
                    );
                }
            }
            Shape::Edge(columns) => {
                for (step, &n) in columns.iter().enumerate() {
                    packet(
                        n,
                        format!("column {step} from chosen edge"),
                        DamageCell::Edge {
                            column: u8::try_from(step).expect("board column"),
                        },
                    );
                }
            }
        }
    }
    if shape.disable {
        t.push(
            write(Each, R::Disabled, Set)
                .until(Lifetime::NextTurn)
                .when("modifiable occupants after damage settlement"),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allocation_effects_belong_to_their_resolving_clause() {
        let mut exercised = [false; 4];
        for &(text, plan) in allocations::PLANS {
            let card: Card = serde_json::from_value(serde_json::json!({
                "name":"Synthetic", "type":"Magic", "text":text, "keywords": {}, "script":{}
            }))
            .unwrap();
            let binding = allocations::bind(&card).unwrap();
            let mut terms = [vec![], vec![], vec![]];
            let [first, second, third] =
                [0, 1, 2].map(|i| project(&mut terms[i], binding, &format!("Cast/{i}")));
            let changes = |i: usize| {
                terms[i]
                    .iter()
                    .filter_map(|t| match t.op {
                        Op::Write(r, _) => Some(r),
                        Op::Transfer(_, to) => Some(to),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            };
            assert!(first);
            assert!(!project(&mut vec![], binding, "Cast/3"));
            match plan {
                Plan::Grid {
                    ward_centre, cells, ..
                } => {
                    assert!(second && !third);
                    assert_eq!(changes(0), if ward_centre { vec![R::Ward] } else { vec![] });
                    assert_eq!(
                        terms[1]
                            .iter()
                            .filter(|t| t.op == Op::Emit(E::Damage))
                            .count(),
                        cells.len()
                    );
                    exercised[0] = true;
                }
                Plan::Carry { .. } => {
                    assert!(second && third);
                    assert!(changes(0).is_empty());
                    assert_eq!(changes(1), [R::Location]);
                    assert!(changes(2).contains(&R::Damage) && !changes(2).contains(&R::Location));
                    exercised[1] = true;
                }
                Plan::BreakWards { .. } => {
                    assert!(second && !third);
                    assert_eq!(changes(0), [R::Damage]);
                    assert_eq!(changes(1), [R::Ward, R::Damage]);
                    assert_eq!(
                        terms
                            .iter()
                            .flatten()
                            .filter(|t| t.op == Op::Emit(E::Damage))
                            .count(),
                        1
                    );
                    exercised[2] = true;
                }
                p if p.draw() > 0 => {
                    assert!(second && !third);
                    assert_eq!(changes(1), [R::Hand]);
                    assert!(!changes(0).contains(&R::Hand));
                    exercised[3] = true;
                }
                _ => assert!(!second && !third),
            }
        }
        assert_eq!(exercised, [true; 4]);
    }
}
