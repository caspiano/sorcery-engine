use super::*;

fn bound<T: Copy>(c: &Card, clause: &str, rows: &[(&str, &str, T)]) -> Option<(T, bool)> {
    rows.iter().find_map(|&(kind, printed, policy)| {
        (kind == c.kind
            && c.text == printed
            && (clause == printed || explicit_split_clause(printed, clause)))
        .then_some((policy, clause == printed || printed.starts_with(clause)))
    })
}

fn move_entity(role: Role, scope: Scope, condition: &str) -> Term {
    write(role, R::Location, Set).at(scope).when(condition)
}
fn threshold(element: &str, amount: u8) -> Term {
    read(Controller, R::Threshold, AtLeast)
        .n(amount)
        .when(element)
}
fn token(controller: Role, count: u8, scope: Scope, kind: &str) -> Term {
    write(controller, R::Realm, Create)
        .n(count)
        .at(scope)
        .when(kind)
}
fn banish(role: Role, min: i32, max: Option<i32>, eligible: &str) -> Term {
    Term::new(role, Op::Transfer(R::Cemetery, R::Banished))
        .range(min, max)
        .when(eligible)
}

pub(super) fn project(t: &mut Vec<Term>, c: &Card, clause: &str, binding: &str) -> Option<bool> {
    match binding {
        "site_trigger" => {
            let (policy, first) = bound(c, clause, d::SITE_TRIGGER_RULES)?;
            trigger(t, policy, first, clause == c.text);
        }
        "site_trigger_genesis" => genesis(t, bound(c, clause, d::SITE_TRIGGER_GENESIS_RULES)?.0),
        "site_modifier_genesis" => {
            let (policy, first) = bound(c, clause, d::SITE_MODIFIER_GENESIS_RULES)?;
            modifier(t, policy, first, clause == c.text)
        }
        _ => return None,
    }
    Some(true)
}

fn trigger(t: &mut Vec<Term>, policy: d::SiteTriggerSpec, first: bool, whole: bool) {
    use d::SiteTriggerSpec::*;
    match policy {
        ForceStep(_) => unreachable!("site force-step already projected"),
        ActivateFlyMinionNearby => t.extend([
            read(Source, R::Activation, Absent).when("controller's turn and unused"),
            read(Selected, R::Location, Present)
                .at(Scope::Here)
                .when("surface minion subject to site effects"),
            choice(Controller),
            write(Source, R::Activation, Set).until(Lifetime::Turn),
            move_entity(Selected, Scope::Nearby, "legal flight destination"),
            emit(Selected, E::Move),
        ]),
        ConnectVoidAdjacency => t.extend([
            read(Location, R::Region, Present).when("void destination or origin"),
            continuous(write(Each, R::Movement, Grant), Layer::Restriction)
                .when("treat any void as adjacent to this site"),
        ]),
        SwapCemeteries => {
            if first {
                t.push(continuous(write(Location, R::Water, Set), Layer::Ability).at(Scope::Here));
            }
            if !first || whole {
                t.push(continuous(write(Each, R::Cemetery, Replace), Layer::Replacement)
                    .when("odd number of active sources exchange effective cemetery owners"));
            }
        }
        ProtectCemetery { earth_threshold } => t.extend([
            threshold("earth", earth_threshold),
            continuous(write(Controller, R::Cemetery, Prevent), Layer::Restriction)
                .when("opponent affecting cards there"),
        ]),
        FirstAttackUndefendable => t.extend([
            listen(Source, E::Attack)
                .at(Scope::Here)
                .when("attack originates here"),
            continuous(write(Enemy, R::Attack, Prevent), Layer::Restriction)
                .when("defending against the first qualifying attack each turn"),
            write(Source, R::Activation, Set).until(Lifetime::Turn),
        ]),
        BlockVoidEntryOnLandSpan => t.push(
            continuous(write(Each, R::Movement, Prevent), Layer::Restriction)
                .at(Scope::AtDestination)
                .when("minions entering connected land span from void"),
        ),
        BlockEnemyTopBorderGround => t.push(
            continuous(write(Enemy, R::Movement, Prevent), Layer::Restriction)
                .at(Scope::AlongPath)
                .when("ground crossing this site's top border"),
        ),
        BlockIncomingProjectiles => t.push(
            continuous(write(Location, R::Damage, Prevent), Layer::Restriction)
                .at(Scope::AlongPath)
                .when("projectiles entering this site from outside"),
        ),
        BanishCemeteryReplacement { fire_threshold } => t.extend([
            threshold("fire", fire_threshold),
            continuous(write(Each, R::Cemetery, Prevent), Layer::Replacement)
                .when("would enter cemetery"),
            continuous(write(Each, R::Banished, Add), Layer::Replacement)
                .when("card redirected from cemetery"),
        ]),
        BlockGroundEntryIfOccupied => t.extend([
            read(Location, R::Existence, Present)
                .at(Scope::Here)
                .when("surface minion"),
            continuous(write(Each, R::Movement, Prevent), Layer::Restriction)
                .at(Scope::AtDestination)
                .when("minion arriving on ground while occupied"),
        ]),
        DeathsDoorFleeHereWithWard { earth_threshold } => t.extend([
            threshold("earth", earth_threshold),
            read(Controller, R::DeathsDoor, Present)
                .when("avatar arrives at Death's Door"),
            move_entity(Controller, Scope::Here, "relocate avatar to the surface"),
            write(Controller, R::Region, Set).when("Surface"),
            write(Controller, R::Ward, Set),
        ]),
        SummonSkeletonOnNearbyEnemyDrown => t.extend([
            listen(Enemy, E::Death)
                .at(Scope::Nearby)
                .when("drowned minion"),
            token(
                Controller,
                1,
                Scope::Nearby,
                "Skeleton on surface where the enemy drowned",
            ),
        ]),
        Departure(d::departure::Departure::ExpireDisables) => t.extend([
            continuous(write(Each, R::Expiry, Replace), Layer::Ability)
                .at(Scope::Here)
                .when("disable effects expire on departure"),
            listen(Selected, E::Move).when("leaving this site"),
            write(Selected, R::Disabled, Clear).when("leaving this site"),
        ]),
        Departure(d::departure::Departure::TransferWard) => t.extend([
            listen(Selected, E::Move).when("eligible minion leaves"),
            read(Source, R::Ward, Present),
            read(Selected, R::Ward, Absent).when("non-Evil minion"),
            write(Source, R::Ward, Clear),
            write(Selected, R::Ward, Set),
        ]),
        ConnectBurrowedAlliedSites => t.push(
            continuous(write(Ally, R::Movement, Grant), Layer::Restriction)
                .when("underground movement between matching allied sites"),
        ),
        FreeAirborneDeparture => t.push(
            continuous(write(Each, R::SelfMovement, Grant), Layer::Restriction)
                .at(Scope::Here)
                .when("Airborne minion departing without spending movement"),
        ),
        StartOfTurnRevealNearbyMinions => {
            super::spells::ward(t);
            t.extend([
                choice(Controller),
                read(Selected, R::Site, Present)
                    .at(Scope::Nearby)
                    .when("non-Rubble"),
                write(Each, R::Region, Set)
                    .at(Scope::AtDestination)
                    .when("surface minions from underground or underwater if site Ward does not block"),
            ]);
        }
        ActivateTapFaerieShoot { damage: amount } => {
            t.extend([
                read(Selected, R::Tapped, Absent)
                    .at(Scope::Here)
                    .when("allied Faerie eligible to tap"),
                choice(Controller).when("Faerie and projectile direction"),
                write(Selected, R::Tapped, Set),
            ]);
            t.extend(
                damage(Any, amount.into())
                    .map(|term| term.at(Scope::AlongPath).when("projectile hit")),
            );
        }
        OnSummonKillNearbyEnemyBeast { max_power } => {
            super::spells::ward(t);
            t.extend([
                listen(Ally, E::Summoned).at(Scope::Here),
                choice(Controller),
                read(Selected, R::Power, AtMost)
                    .n(max_power)
                    .at(Scope::Nearby)
                    .when("targetable enemy Beast"),
                write(Selected, R::Existence, Remove).at(Scope::Nearby).when("Ward does not block"),
                emit(Selected, E::Death).branch(Branch::Success),
            ]);
        }
        OnUndeadEntryPushAnotherOneStep => {
            t.extend([
                listen(Selected, E::Entry).at(Scope::Here).when("Undead"),
                choice(Controller).when("other Undead here and direction"),
            ]);
            t.extend(forced_step(Secondary).map(|term| term.at(Scope::Adjacent)));
        }
        FirstLoneEnemyDiscardOrStrike { damage: amount } => {
            t.extend([
                listen(Enemy, E::Entry)
                    .at(Scope::Here)
                    .when("first lone enemy subject to sites this turn"),
                write(Source, R::Activation, Set).until(Lifetime::Turn),
                choice(Opponent),
                transfer(Opponent, R::Hand, R::Cemetery, 1).branch(Branch::Optional),
                emit(Opponent, E::Discard).branch(Branch::Success),
                emit(Source, E::Strike).branch(Branch::Alternative),
            ]);
            t.extend(damage(Enemy, amount.into()).map(|term| term.branch(Branch::Alternative)));
        }
    }
}

fn genesis(t: &mut Vec<Term>, policy: d::SiteTriggerGenesisSpec) {
    use d::SiteTriggerGenesisSpec::*;
    match policy {
        MayDestroyNearbyEquipment => t.extend([
            choice(Controller),
            write(Each, R::Equipment, Remove)
                .at(Scope::Nearby)
                .when("Weapons and Armor")
                .branch(Branch::Optional),
            emit(Each, E::Destroy).branch(Branch::Success),
        ]),
        KeepOneMinionEach { fire_threshold } => t.extend([
            threshold("fire", fire_threshold),
            choice(Each).when("one controlled minion to keep"),
            write(Each, R::Existence, Remove).when("all other minions"),
            emit(Each, E::Death).branch(Branch::Success),
        ]),
        SearchTopDiscardMinion { look_count } => t.extend([
            read(Controller, R::Spellbook, Observe)
                .range(0, Some(look_count.into()))
                .at(Scope::Top),
            choice(Controller).when("one minion in looked-at cards"),
            transfer(Controller, R::Spellbook, R::Cemetery, 1).when("selected minion"),
            emit(Controller, E::Discard).branch(Branch::Success),
            write(Controller, R::DeckOrder, Reorder)
                .when("put remaining looked-at cards on bottom"),
        ]),
        BanishFromOneCemetery { max_count } => t.extend([
            choice(Controller).when("one cemetery and cards"),
            banish(
                Any,
                0,
                Some(max_count.into()),
                "chosen cards from that cemetery",
            ),
        ]),
        MayPayTapWardNearbyAlly { mana_cost } => t.extend([
            read(Controller, R::Mana, AtLeast).n(mana_cost),
            choice(Controller),
            write(Controller, R::Mana, Spend)
                .n(mana_cost)
                .branch(Branch::Optional),
            write(Ally, R::Tapped, Set)
                .at(Scope::Nearby)
                .branch(Branch::Success),
            write(Ally, R::Ward, Set)
                .at(Scope::Nearby)
                .branch(Branch::Success),
        ]),
        RevealOpponentsHand => t.extend([
            read(Opponent, R::Hand, Observe),
            Term::new(Controller, Op::Reveal).when("private view of opponent's hand"),
        ]),
        SlideColumnLandUnits => {
            t.push(choice(Controller).when("left or right"));
            t.extend(forced_step(Each).map(|term| {
                term.at(Scope::Horizontal)
                    .when("land sites in source column")
            }));
        }
        ModifyNearbyEvilPowerThisTurn => t.extend([
            choice(Controller).when("target Evil unit and direction of power change"),
            write(Selected, R::Power, Add)
                .n(1)
                .at(Scope::Nearby)
                .until(Lifetime::Turn)
                .branch(Branch::Success),
            write(Selected, R::Power, Add)
                .n(-1)
                .at(Scope::Nearby)
                .until(Lifetime::Turn)
                .branch(Branch::Alternative),
        ]),
        BanishIdenticalPairToDraw => {
            t.extend([
                choice(Controller).when("two identical spells across cemeteries"),
                banish(Any, 2, Some(2), "identical spells from either cemetery"),
            ]);
            t.extend(draw(Controller, 1).map(|term| term.branch(Branch::Success)));
        }
        DamageMinionsAtWaterBodySite => {
            t.push(choice(Controller).when("site in this connected body of water"));
            t.extend(damage(Each, 1).map(|term| {
                term.at(Scope::AtDestination)
                    .when("minions at selected site")
            }));
        }
        MoveUnitInWaterBody => {
            t.push(choice(Controller).when("unit and destination in this connected body of water"));
            t.extend(forced_step(Selected).map(|term| {
                term.at(Scope::ConnectedRivers)
                    .when("within this body of water")
            }));
        }
    }
}

fn modifier(t: &mut Vec<Term>, policy: d::SiteModifierGenesisSpec, first: bool, full: bool) {
    use d::SiteModifierGenesisSpec::*;
    match policy {
        GrantAtopNearbyTargetUntilNextTurn { keyword } => t.extend([
            read(Selected, R::Site, Present).at(Scope::Nearby),
            read(Selected, R::Targetable, Present).at(Scope::Nearby),
            choice(Controller),
            write(Each, R::Keyword, Grant)
                .at(Scope::AtDestination)
                .until(Lifetime::NextTurn)
                .layer(Layer::Ability)
                .when(format!("{keyword:?} while atop selected site")),
        ]),
        GainMana { amount } => t.push(
            write(Controller, R::Mana, Add)
                .n(amount)
                .until(Lifetime::Turn),
        ),
        GainManaIfUniqueControlled { amount } => t.extend([
            read(Controller, R::Site, AtMost)
                .n(1)
                .when("sites with same printing as source"),
            write(Controller, R::Mana, Add)
                .n(amount)
                .until(Lifetime::Turn)
                .when("unique matching controlled site"),
        ]),
        GainManaPerNearbyEnemySite { amount } => t.extend([
            read(Enemy, R::Existence, Present)
                .at(Scope::Nearby)
                .when("enemy occupies surface"),
            write(Controller, R::Mana, Add)
                .n(amount)
                .until(Lifetime::Turn)
                .branch(Branch::PerItem)
                .when("each nearby site with enemy atop"),
        ]),
        SummonFrogsHere {
            count,
            water_threshold,
            submerged,
        } => t.extend([
            threshold("water", water_threshold),
            token(
                Controller,
                count,
                Scope::Here,
                if submerged {
                    "submerged Frog"
                } else {
                    "surface Frog"
                },
            ),
        ]),
        MarkNearbyUntilNextTurn { effect } => {
            let (resource, change, selector) = match effect {
                d::NearbySiteEffectSpec::DisableMinionsAtop => {
                    (R::Disabled, Set, "minions atop nearby sites")
                }
                d::NearbySiteEffectSpec::SilenceMinionsAtop => {
                    (R::Abilities, Remove, "minions atop nearby sites")
                }
                d::NearbySiteEffectSpec::SilenceSites => (R::Abilities, Remove, "nearby sites"),
                d::NearbySiteEffectSpec::ImmobileUnits => (
                    R::Keyword,
                    Grant,
                    "Immobile for units occupying nearby sites",
                ),
            };
            t.push(
                write(Each, resource, change)
                    .at(Scope::Nearby)
                    .layer(Layer::Ability)
                    .when(selector)
                    .until(Lifetime::NextTurn),
            );
        }
        MarkNearbyDamageBonusThisTurn { bonus } => t.push(
            write(Each, R::Damage, Add)
                .n(bonus)
                .at(Scope::Nearby)
                .when("damage dealt to nearby units")
                .until(Lifetime::Turn)
                .layer(Layer::Replacement),
        ),
        AllowLowPowerCastAnySiteThisTurn { max_power } => t.extend([
            read(Selected, R::Power, AtMost)
                .n(max_power)
                .when("minion being cast"),
            write(Controller, R::Site, Grant)
                .at(Scope::Realm)
                .until(Lifetime::Turn)
                .when("minion cast destination"),
        ]),
        EnterDeathsDoorAndSummonDead => {
            if first {
                t.push(
                    write(Controller, R::DeathsDoor, Set)
                        .until(Lifetime::NextTurn)
                        .when("temporary Death's Door, retain life total"),
                );
            }
            if !first || full {
                t.extend([
                    choice(Controller).when("eligible minion from either cemetery"),
                    transfer(Any, R::Cemetery, R::Realm, 1).at(Scope::Here),
                    write(Selected, R::Control, Set)
                        .branch(Branch::Success)
                        .when("summoning controller"),
                    emit(Selected, E::Summoned).branch(Branch::Success),
                ]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn site_modifier_genesis_projects_frog_count_and_threshold() {
        let mut terms = Vec::new();
        modifier(
            &mut terms,
            d::SiteModifierGenesisSpec::SummonFrogsHere {
                count: 4,
                water_threshold: 2,
                submerged: false,
            },
            true,
            true,
        );
        assert_eq!(terms[0].quantity, threshold("water", 2).quantity);
        assert_eq!(
            terms[1].quantity,
            token(Controller, 4, Scope::Here, "surface Frog").quantity
        );
        assert_eq!(terms[1].conditions, ["surface Frog"]);
    }
}
