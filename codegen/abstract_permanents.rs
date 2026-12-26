use super::*;
use crate::catalog::{core_plans as core, permanent_rule, permanent_rule::ops::PermanentRule};
use core::ops::{
    ArtifactCopy, ArtifactIncome, ArtifactPull, EntryChoice, EquipmentPermission, Liability,
    RelicEvent,
};

pub(super) fn project(
    t: &mut Vec<Term>,
    c: &Card,
    clause: &str,
    key: &str,
    binding: &str,
) -> Option<bool> {
    match binding {
        "permanent_rule" => permanent(t, permanent_rule::bind(c)?.1, key)?,
        "relic_event" => event(t, core::bind(c, core::RELIC_EVENT)?.3, key)?,
        "entry_choice" => entry_choice(t, core::bind(c, core::ENTRY_CHOICE)?.3),
        "artifact_income" => {
            let ArtifactIncome::InVoid { mana } = core::bind(c, core::ARTIFACT_INCOME)?.3;
            t.push(
                ongoing(Controller, R::Mana, Add, Layer::Ability)
                    .n(mana)
                    .when("active source in a void adds to its controller’s available mana"),
            );
        }
        "artifact_liability" => match core::bind(c, core::ARTIFACT_LIABILITY)?.3 {
            Liability::ControllerLoss { life } => t.push(
                write(Controller, R::Life, Add)
                    .n(-i32::from(life))
                    .when("source controller's turn ends; source active"),
            ),
            Liability::SiteControllerUnspent { loss_per_mana } => t.extend([
                read(Location, R::Control, Observe)
                    .at(Scope::Here)
                    .when("site's controller"),
                read(Controller, R::Mana, Observe).when("unused mana of site controller"),
                write(Controller, R::Life, Add)
                    .range(i32::MIN, Some(0))
                    .when(format!(
                        "site controller's turn ends; lose {loss_per_mana} life per unused mana"
                    )),
            ]),
        },
        "artifact_pull" => {
            let ArtifactPull::StepTowardSource {
                include_bearer,
                same_region,
            } = core::bind(c, core::ARTIFACT_PULL)?.3;
            let region = if same_region {
                "must share region with source"
            } else {
                "any eligible region"
            };
            t.push(
                write(Each, R::Location, Set)
                    .branch(Branch::PerItem)
                    .when(format!(
                        "each eligible artifact one step toward source; {region}"
                    )),
            );
            if include_bearer {
                t.extend(forced_step(Bearer).map(|term| {
                    term.branch(Branch::PerItem)
                        .when(format!("bearer of each pulled artifact; {region}"))
                }));
            }
        }
        "artifact_copy" => {
            let ArtifactCopy::ConjureCarriedCopy {
                allow_void,
                enter_tapped,
            } = core::bind(c, core::ARTIFACT_COPY)?.3;
            t.extend([
                choice(Controller),
                read(Selected, R::Equipment, Present).when("artifact carried by caster"),
                write(Secondary, R::Existence, Create)
                    .at(Scope::Here)
                    .when(format!(
                        "conjure copy of selected artifact; void allowed: {allow_void}"
                    )),
                write(Secondary, R::Tapped, if enter_tapped { Set } else { Clear }).at(Scope::Here),
            ]);
        }
        "equipment_permission" => match core::bind(c, core::EQUIPMENT_PERMISSION)?.3 {
            EquipmentPermission::PickUpCarried { maximum_cost } => t.extend([
                read(Selected, R::CastCost, AtMost)
                    .n(maximum_cost)
                    .when("printed cost of carried artifact"),
                ongoing(Source, R::Equipment, Grant, Layer::Ability)
                    .when("may pick up eligible carried artifacts"),
            ]),
            EquipmentPermission::CastOnAnyUnit { include_avatar } => t.extend([
                read(Selected, R::Type, Present)
                    .when(format!("eligible unit; Avatars allowed: {include_avatar}")),
                write(Source, R::Equipment, Set).when("cast directly onto selected unit"),
                write(Source, R::Location, Set).when("selected unit's location"),
                write(Source, R::Region, Set).when("selected unit's region"),
            ]),
        },
        "relic_discount" => {
            let (element, amount) = crate::catalog::relic_discount_operands(c, clause.trim())?;
            sacrifice_artifact(t);
            t.extend([
                write(Bearer, R::Threshold, Prevent)
                    .until(Lifetime::Turn)
                    .when(format!("next matching {element} spell bypasses threshold")),
                write(Bearer, R::CastCost, Add)
                    .n(-i32::from(amount))
                    .until(Lifetime::Turn)
                    .when(format!("next matching {element} spell")),
                write(Bearer, R::Activation, Clear)
                    .when("discount consumed once when matching spell is cast"),
            ]);
        }
        "affinity_bonus" => {
            for (element, amount) in crate::catalog::ELEMENTS.into_iter().zip(c.affinity().unwrap_or_default()) {
                if amount != 0 {
                    t.push(
                        ongoing(Controller, R::Threshold, Add, Layer::Ability)
                            .n(amount as i32)
                            .when(element),
                    );
                }
            }
            if crate::effects::income(c).0 == 1 {
                t.push(
                    ongoing(Controller, R::Mana, Add, Layer::Ability)
                        .n(1)
                        .when("controller of source's site"),
                );
            }
            if t.is_empty() {
                return None;
            }
        }
        "elemental_bearer_spellcaster + bearer_power" | "bearer_power" | "bearer_keywords" => {
            bearer(t, c, binding)?;
        }
        "equipment_ranged_range" => {
            let range = d::EQUIPMENT_RANGED_RANGE
                .iter()
                .find_map(|&(kind, text, n)| (c.kind == kind && c.text == text).then_some(n))?;
            t.push(
                ongoing(Bearer, R::Range, Grant, Layer::Ability)
                    .n(range)
                    .when("floor on ranged distance from active equipment"),
            );
        }
        "egg_rule" => {
            let amount = typed(d::EGG_RULES, c, clause)?;
            t.extend([
                read(Location, R::Control, Observe)
                    .at(Scope::Here)
                    .when("site controller"),
                write(Controller, R::Life, Add)
                    .n(amount)
                    .when("controller of source's site at end of each turn"),
            ]);
        }
        "carried_by_beast" => t.push(
            ongoing(Source, R::Equipment, Grant, Layer::Ability)
                .when("may be carried by eligible Beast"),
        ),
        "Keywords::BEARER_TRUESIGHT" => t.push(
            ongoing(Bearer, R::Keyword, Grant, Layer::Ability)
                .when("bearer can see stealthed enemies"),
        ),
        "extends_surface_range" => t.extend([
            read(Each, R::Range, AtLeast)
                .n(1)
                .at(Scope::Here)
                .when("Ranged unit on site surface"),
            ongoing(Each, R::Range, Add, Layer::Ability)
                .n(1)
                .at(Scope::Here)
                .when("Ranged unit occupying site surface; extra range"),
        ]),
        _ => return None,
    }
    Some(true)
}

fn bearer(t: &mut Vec<Term>, c: &Card, binding: &str) -> Option<()> {
    use crate::catalog::layers::{self, Rule};
    use layers::ops::BearerPower;
    for (_, rule) in layers::contributions(c) {
        match (binding, rule) {
            ("elemental_bearer_spellcaster + bearer_power", Rule::Caster(affinity, amount)) => t
                .extend([
                    ongoing(Bearer, R::Keyword, Grant, Layer::Ability)
                        .when(format!("{affinity:?} Spellcaster")),
                    ongoing(Bearer, R::Power, Add, Layer::Power).n(amount),
                ]),
            ("bearer_power", Rule::Bearer(power)) => {
                let term = ongoing(Bearer, R::Power, Add, Layer::Power);
                t.push(match power {
                    BearerPower::Fixed(amount) => term.n(amount),
                    BearerPower::AfterKill(amount) => {
                        term.n(amount).when("bearer has killed a minion")
                    }
                    BearerPower::ElementCount => term
                        .n(1)
                        .branch(Branch::PerItem)
                        .when("per element of bearer"),
                });
            }
            ("bearer_keywords", Rule::FlyingMinion(amount)) => t.extend([
                ongoing(Bearer, R::Keyword, Grant, Layer::Ability).when("Airborne minion bearer"),
                ongoing(Bearer, R::SelfMovement, Add, Layer::Ability)
                    .n(amount)
                    .when("minion bearer"),
            ]),
            ("bearer_keywords", Rule::MinionTravel) => {
                t.extend(["Burrowing", "Submerge", "Voidwalk"].map(|keyword| {
                    ongoing(Bearer, R::Keyword, Grant, Layer::Ability)
                        .when(keyword)
                        .when("minion bearer")
                }))
            }
            ("bearer_keywords", Rule::BearerLethal) => {
                t.push(ongoing(Bearer, R::Keyword, Grant, Layer::Ability).when("Lethal"))
            }
            _ => {}
        }
    }
    (!t.is_empty()).then_some(())
}

fn permanent(t: &mut Vec<Term>, rule: PermanentRule, key: &str) -> Option<()> {
    use PermanentRule::*;
    match (rule, key) {
        (OpponentBuries { water, .. }, "Cast/0") => t.extend([
            choice(Opponent),
            read(Location, R::Site, Present).when(if water {
                "allied water site"
            } else {
                "allied land site"
            }),
            write(Source, R::Location, Set).when("opponent's chosen allied site"),
            write(Source, R::Region, Set).when(if water { "underwater" } else { "underground" }),
            write(Source, R::Existence, Create).when("conjure at chosen location"),
        ]),
        (OpponentBuries { draw: count, .. }, "Triggered/1") => {
            t.push(Term::new(Source, Op::Listen(E::Move)).when("carried to surface"));
            sacrifice_artifact(t);
            zones::declared_draw(t, count);
        }
        (TreasureOnResummon { count, .. }, "Genesis/0") => t.extend([
            read(Controller, R::Counter, Observe)
                .when("prior summon recorded for this card definition"),
            write(Controller, R::Counter, Set).when("record first summon of this card definition"),
            write(Ally, R::Existence, Create)
                .n(count)
                .at(Scope::Here)
                .when("Treasure artifacts if previously summoned"),
        ]),
        (
            TreasureOnResummon {
                escape_on_death: true,
                ..
            },
            "Deathrite/1",
        ) => t.extend([
            transfer(Owner, R::Realm, R::Spellbook, 1).when("settled death returns this card"),
            write(Owner, R::DeckOrder, Reorder).when("shuffle owner's spellbook"),
            Term::new(Owner, Op::Rng),
        ]),
        (HideSoul { .. }, "Genesis/0") => t.extend([
            read(Bearer, R::Type, Present).when("Avatar bearer"),
            write(Bearer, R::Existence, Prevent)
                .layer(Layer::Replacement)
                .until(Lifetime::SourcePresent)
                .when("prevent death blows while soul stored"),
            write(Source, R::Counter, Set)
                .when("store bearer identity and begin counting controller turns"),
        ]),
        (HideSoul { turns }, "EndOfTurn/1") => t.extend([
            write(Source, R::Counter, Add)
                .n(1)
                .when("affected controller's turn ends"),
            read(Source, R::Counter, AtLeast)
                .n(turns)
                .when("affected controller's turns completed"),
            read(Source, R::Existence, Absent).when("or source has left realm"),
            write(Opponent, R::Victory, Set).when("source departed or turn deadline reached"),
        ]),
        (KillHereAndAdjacent, "EndOfTurn/0") => {
            t.push(choice(Controller).when("active player chooses an adjacent location"));
            for scope in [Scope::Here, Scope::Adjacent] {
                t.extend([
                    write(Each, R::Existence, Remove)
                        .at(scope)
                        .branch(Branch::PerItem)
                        .when("minion at affected location"),
                    emit(Each, E::Death)
                        .at(scope)
                        .branch(Branch::PerItem)
                        .when("minion at affected location"),
                ]);
            }
        }
        (ToggleBurialHere, "EndOfTurn/0") => t.extend([
            choice(Controller)
                .branch(Branch::Optional)
                .at(Scope::Here)
                .when("choose any eligible subset"),
            read(Each, R::Region, Observe)
                .at(Scope::Here)
                .when("surface or underground"),
            write(Each, R::Region, Set)
                .branch(Branch::PerItem)
                .at(Scope::Here)
                .when("switch between surface and underground if destination legal"),
            emit(Each, E::Move)
                .branch(Branch::PerItem)
                .at(Scope::Here)
                .when("successful region change"),
        ]),
        (ConjureBrokenArms, "Genesis/0") => t.extend([
            choice(Controller),
            read(Owner, R::Cemetery, Present).when("Weapon or Armor"),
            transfer(Owner, R::Cemetery, R::Realm, 1).at(Scope::Here),
            write(Selected, R::Control, Set)
                .at(Scope::Here)
                .when("controller of site trigger"),
        ]),
        (OpponentStepsLeavingTreasure { steps }, "Genesis/0") => {
            t.push(
                choice(Opponent)
                    .range(0, Some(steps.into()))
                    .when("successive legal steps"),
            );
            t.extend(forced_step(Source).map(|term| {
                term.branch(Branch::PerItem)
                    .when("per step chosen by opponent")
            }));
            t.push(
                write(Ally, R::Existence, Create)
                    .branch(Branch::PerItem)
                    .when("Treasure at prior location after each step"),
            );
        }
        (ConjureTreasureOnEnemySite, "Genesis/0") => t.extend([
            choice(Controller),
            read(Location, R::Site, Present).when("enemy site"),
            write(Ally, R::Existence, Create)
                .at(Scope::AtDestination)
                .when("Treasure artifact"),
        ]),
        (SacrificeAtSiteInsteadOfDeathOnce, "Replacement/0") => t.extend([
            Term::new(Controller, Op::Listen(E::Replacement)).when("avatar would die"),
            read(Source, R::Activation, Absent).when("unused this game"),
            choice(Controller).branch(Branch::Optional),
            read(Ally, R::Type, Present)
                .at(Scope::Here)
                .when("eligible minion to sacrifice"),
            write(Ally, R::Existence, Remove)
                .at(Scope::Here)
                .when("sacrifice selected minion"),
            emit(Ally, E::Death)
                .at(Scope::Here)
                .when("sacrificed minion"),
            write(Controller, R::Existence, Prevent)
                .layer(Layer::Replacement)
                .when("prevent avatar death after successful sacrifice"),
            write(Source, R::Activation, Set).until(Lifetime::Permanent),
        ]),
        (OpenArmsMarket { discount }, "Static/0") => t.extend([
            ongoing(Any, R::Location, Grant, Layer::Ability)
                .at(Scope::Here)
                .when("any player may conjure Weapon or Armor here"),
            ongoing(Any, R::CastCost, Add, Layer::Ability)
                .at(Scope::Here)
                .n(-i32::from(discount))
                .when("Weapon or Armor conjured here"),
        ]),
        (OccupyAll { .. }, "Static/0") => t.extend([
            ongoing(Source, R::Location, Set, Layer::Ability)
                .at(Scope::Realm)
                .when("occupies all locations"),
            ongoing(Source, R::Region, Grant, Layer::Ability)
                .at(Scope::Realm)
                .when("safe occupancy"),
        ]),
        (OccupyAll { minimum_voids, .. }, "Static/1") => t.extend([
            read(Location, R::Site, Absent)
                .range(0, Some(minimum_voids.saturating_sub(1) as i32))
                .when("void count"),
            transfer(Source, R::Realm, R::Banished, 1).when("void requirement fails"),
        ]),
        (
            OccupyAll {
                ignore_sites: true, ..
            },
            "Static/2",
        ) => t.extend(site_protection(Source, Scope::Unspecified)),
        (OpponentDrawsOnNearbyTap { spells }, "Triggered/0") => {
            t.push(
                Term::new(Any, Op::Listen(E::Tap))
                    .at(Scope::Nearby)
                    .when("nearby minion taps"),
            );
            t.extend(
                draw(Opponent, spells as i32)
                    .map(|term| term.when("opponent of tapped minion's controller")),
            );
        }
        _ => return None,
    }
    Some(())
}

fn event(t: &mut Vec<Term>, rule: RelicEvent, key: &str) -> Option<()> {
    use RelicEvent::*;
    match (rule, key) {
        (TapHereToRoll { damage: amount }, "Activated/0") => {
            t.extend([
                read(Selected, R::Location, Present)
                    .at(Scope::Here)
                    .when("unit pushing source"),
                choice(Controller).when("roll direction"),
            ]);
            artifact_tap(t, Selected, true);
            t.push(
                write(Source, R::Location, Set)
                    .at(Scope::AlongPath)
                    .when("roll as far as legal"),
            );
            t.extend(damage(Each, amount.into()).map(|term| {
                term.at(Scope::AlongPath)
                    .branch(Branch::PerItem)
                    .when("other unit along roll path")
            }));
        }
        (StretchStruckAvatar { .. }, "Strike/0") => t.extend([
            Term::new(Bearer, Op::Listen(E::Strike)).when("struck an Avatar"),
            choice(Controller).when("choose eligible adjacent location"),
            write(Selected, R::Location, Add)
                .at(Scope::Adjacent)
                .when("struck Avatar's footprint"),
        ]),
        (StretchStruckAvatar { life_per_location }, "Strike/1") => {
            t.push(
                write(Selected, R::Life, Add)
                    .n(-i32::from(life_per_location))
                    .branch(Branch::PerItem)
                    .when("per footprint location after stretch"),
            );
        }
        (EndTurnCountdown { counters, .. }, "Enter/0") => {
            t.push(write(Source, R::Counter, Set).n(counters));
        }
        (EndTurnCountdown { .. }, "EndOfTurn/0") => {
            t.push(
                write(Source, R::Counter, Add)
                    .n(-1)
                    .when("each turn while countdown exists"),
            );
        }
        (EndTurnCountdown { quadrant, .. }, "EndOfTurn/1") => {
            t.extend([
                read(Source, R::Counter, AtMost)
                    .n(0)
                    .when("last counter removed"),
                transfer(Source, R::Realm, R::Cemetery, 1).when("device detonates"),
            ]);
            for (dy, row) in quadrant.into_iter().enumerate() {
                for (dx, amount) in row.into_iter().enumerate().filter(|(_, n)| *n > 0) {
                    t.extend(damage(Each, amount.into()).map(|term| {
                        term.at(Scope::Nearby).branch(Branch::PerItem).when(format!(
                            "same region; occupied cell offset magnitude ({dx}, {dy})"
                        ))
                    }));
                }
            }
        }
        (TapCurseAvatar { tax, loss, penalty }, "Activated/0") => {
            select(t, Selected);
            artifact_tap(t, Source, false);
            t.push(avatar_interaction());
            t.extend([
                read(Selected, R::Type, Present).when("Avatar"),
                write(Selected, R::CastCost, Add)
                    .n(tax)
                    .until(Lifetime::NextTurn)
                    .branch(Branch::Alternative)
                    .when("spells cast by cursed Avatar's player on their next turn"),
                write(Selected, R::Life, Add)
                    .n(-i32::from(loss))
                    .branch(Branch::Alternative),
                write(Selected, R::Power, Add)
                    .n(-i32::from(penalty))
                    .until(Lifetime::NextTurn)
                    .branch(Branch::Alternative)
                    .when("until cursing player's next turn"),
            ]);
        }
        _ => return None,
    }
    Some(())
}

fn entry_choice(t: &mut Vec<Term>, rule: EntryChoice) {
    use EntryChoice::*;
    match rule {
        StealthNearbyAlly {
            optional,
            other_only,
        } => {
            let branch = if optional {
                Branch::Optional
            } else {
                Branch::Always
            };
            t.extend([
                choice(Controller).branch(branch),
                read(Ally, R::Location, Present)
                    .at(Scope::Nearby)
                    .when(if other_only {
                        "other allied minion"
                    } else {
                        "allied minion"
                    }),
                write(Ally, R::Stealth, Set)
                    .at(Scope::Nearby)
                    .branch(branch),
            ]);
        }
        ProhibitSpellUntilNextTurn { include_minions } => t.extend([
            choice(Controller).when(format!(
                "choose spell name; minions eligible: {include_minions}"
            )),
            write(Any, R::Abilities, Prevent)
                .layer(Layer::Restriction)
                .until(Lifetime::NextTurn)
                .when("cast named spell before source controller's next turn"),
        ]),
        StealRandomSpellUntilDeparture { opponent } => {
            let victim = if opponent { Opponent } else { Controller };
            random(t);
            t.extend([
                transfer(victim, R::Hand, R::PrivateSpell, 1)
                    .when("random eligible non-site spell held by source"),
                Term::new(victim, Op::Hidden),
                emit(Source, E::Cast)
                    .branch(Branch::Optional)
                    .when("permitted stolen magic through ordinary cast declaration"),
                transfer(victim, R::PrivateSpell, R::Hand, 1)
                    .branch(Branch::Delayed)
                    .when("remaining stolen spell returned when source leaves"),
            ]);
        }
        CageMinions { max_power } => {
            t.extend([
                read(Each, R::Power, AtMost)
                    .n(max_power)
                    .at(Scope::Realm)
                    .when("eligible minions"),
                choice(Controller).when("resolve qualifying capture placements"),
            ]);
            t.extend(
                [
                    write(Each, R::Location, Set).when("relocate to cage"),
                    write(Each, R::Region, Set).when("cage region"),
                    write(Each, R::Equipment, Set).when("imprisoned by cage"),
                    write(Each, R::Tapped, Set),
                    write(Each, R::Disabled, Set)
                        .until(Lifetime::SourcePresent)
                        .when("while imprisoned"),
                    emit(Each, E::Move).when("capture relocates unit"),
                ]
                .map(|term| {
                    term.branch(Branch::PerItem)
                        .when("successfully captured minion")
                }),
            );
        }
        StitchFromOneCemetery { limit } => t.extend([
            choice(Controller)
                .range(0, Some(limit.into()))
                .when("minions from one cemetery"),
            transfer(Owner, R::Cemetery, R::Banished, 1)
                .range(0, Some(limit.into()))
                .when("chosen parts"),
            write(Source, R::Form, Set).when("install separate parts"),
            write(Source, R::Power, Set).when("sum of remaining parts' power"),
            write(Source, R::Damage, Replace)
                .layer(Layer::Replacement)
                .when("damage distributed to individual parts"),
            write(Source, R::Existence, Remove).when("all parts destroyed"),
        ]),
        CastOrdinaryMagicAndBanish { either_cemetery } => t.extend([
            choice(Controller).branch(Branch::Optional),
            read(Owner, R::Cemetery, Present).when(format!(
                "Ordinary magic; either cemetery: {either_cemetery}"
            )),
            read(Controller, R::Mana, Observe).when("ordinary cast payment for chosen magic"),
            read(Controller, R::Threshold, Observe)
                .when("ordinary cast eligibility for chosen magic"),
            write(Controller, R::Mana, Spend)
                .branch(Branch::Optional)
                .when("chosen magic's cost"),
            emit(Source, E::Cast)
                .branch(Branch::Optional)
                .when("chosen magic resolves through its casting program"),
            transfer(Owner, R::Cemetery, R::Banished, 1)
                .branch(Branch::Success)
                .when("chosen card banished instead of returning to cemetery"),
        ]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn countdown_projects_only_the_selected_occurrence() {
        let rule = RelicEvent::EndTurnCountdown {
            counters: 4,
            quadrant: [[9, 0, 0], [0, 3, 0], [0, 0, 0]],
        };
        let mut terms = Vec::new();
        assert_eq!(event(&mut terms, rule, "Enter/0"), Some(()));
        assert_eq!(terms.len(), 1);
        assert_eq!(
            terms[0].quantity,
            Some(Bounds {
                min: 4,
                max: Some(4)
            })
        );
        terms.clear();
        assert_eq!(event(&mut terms, rule, "EndOfTurn/1"), Some(()));
        let hits: Vec<_> = terms
            .iter()
            .filter_map(|term| {
                (term.op == Op::Emit(E::Damage))
                    .then_some(term.quantity.unwrap_or(Bounds { min: 0, max: None }).min)
            })
            .collect();
        assert_eq!(hits, [9, 3]);
    }
}
