use super::*;

pub(super) fn project(t: &mut Vec<Term>, c: &Card, slots: &Slots, clause: &str, binding: &str) -> Option<bool> {
    match binding {
        "unit_rule_deathrite" => {
            use d::UnitRuleDeathriteSpec::*;
            let (scope, token) = match slots.printed.unit_rule_deathrite?.op {
                SummonTokenHere { token } => (Scope::Here, token),
                SummonTokenEachAdjacent { token } => (Scope::Adjacent, token),
            };
            t.extend(summon(Ally).map(|term| {
                term.at(scope).when(format!("{token:?} token")).branch(
                    if scope == Scope::Adjacent {
                        Branch::PerItem
                    } else {
                        Branch::Always
                    },
                )
            }));
        }
        "minion_deathrite" => deathrite(t, slots.minion_deathrite.as_ref()?.1),
        "hook_deathrite" => {
            use d::HookDeathriteSpec::*;
            match slots.printed.hook_deathrite?.op.effect() {
                ProceedToEndPhase => t.push(
                    write(Controller, R::TurnEnd, Set)
                        .when("proceed to end phase after current settlement"),
                ),
                SetPlayersMaxLifeToCurrent => t.extend([
                    read(Each, R::Life, Observe),
                    write(Each, R::Health, Replace).when("maximum avatar life set to current life"),
                ]),
                rule @ (ReturnSelfToHand | ReturnSelfIfOtherMortal) => {
                    if rule == ReturnSelfIfOtherMortal {
                        t.push(read(Ally, R::Type, Present).when("another living Mortal"));
                    }
                    t.extend([
                        read(Source, R::Existence, Present),
                        write(Source, R::Existence, Remove),
                        transfer(Owner, R::Realm, R::Hand, 1)
                            .when("source still present and eligible to return"),
                    ]);
                }
                DamageUnitsHere { amount } => t.extend(
                    damage(Each, amount.into())
                        .map(|term| term.at(Scope::Here).when("other units in source region")),
                ),
                SummonTokenHereForOpponent { count } => t.extend(summon(Opponent).map(|term| {
                    term.at(Scope::Here)
                        .n(count)
                        .when("Skeleton tokens in source region")
                })),
                WardAlliedMinion => t.extend([
                    choice(Controller).when("multiple eligible allies"),
                    read(Ally, R::Type, Present).when("living allied minion eligible to gain Ward"),
                    read(Ally, R::Ward, Absent),
                    write(Ally, R::Ward, Set),
                ]),
                WardHereSite => t.extend([
                    read(Location, R::Site, Present)
                        .at(Scope::Here)
                        .when("non-rubble site eligible to gain Ward"),
                    read(Location, R::Ward, Absent).at(Scope::Here),
                    choice(Controller).at(Scope::Here).branch(Branch::Optional),
                    write(Location, R::Ward, Set).at(Scope::Here).branch(Branch::Optional),
                ]),
                StrikeEachNearbyEnemy => t.extend([
                    read(Source, R::Power, Observe),
                    read(Enemy, R::Region, Present)
                        .at(Scope::Nearby)
                        .when("source region"),
                    emit(Source, E::Strike)
                        .branch(Branch::PerItem)
                        .at(Scope::Nearby),
                ]),
                KillAdjacentEnemyMinion => {
                    t.push(choice(Controller).at(Scope::Adjacent).when("multiple eligible enemies"));
                    t.push(read(Enemy, R::Targetable, Present).at(Scope::Adjacent));
                    target_ward(t, Enemy, Scope::Adjacent, Branch::Always);
                    t.push(
                        read(Enemy, R::Type, Present)
                            .at(Scope::Adjacent)
                            .when("enemy minion in same region"),
                    );
                    t.extend([write(Enemy, R::Existence, Remove), emit(Enemy, E::Death)]
                        .map(|op| op.at(Scope::Adjacent).when("enemy Ward did not cancel the kill")));
                }
                PlayTopSiteToAdjacentVoidOrRubble => t.extend([
                    choice(Controller).at(Scope::Adjacent).when("multiple eligible squares"),
                    read(Location, R::Site, Observe)
                        .at(Scope::Adjacent)
                        .when("void or replaceable rubble before the top site is disclosed"),
                    read(Controller, R::Atlas, Present).at(Scope::Top),
                    transfer(Controller, R::Atlas, R::Realm, 1).branch(Branch::Success),
                    write(Location, R::Site, Set)
                        .at(Scope::Adjacent)
                        .branch(Branch::Success),
                ]),
            }
        }
        "hook_end_of_turn" => end(t, slots.printed.hook_end_of_turn?.op),
        "genesis_zone_rule" => zone(t, slots.printed.genesis_zone?.op),
        "turn_choice_rule" => turn(t, slots.printed.turn_choice?.op),
        "kill_trigger_policy" => {
            let d::KillTriggerPolicySpec::UntapAttacker = slots.printed.kill_trigger_policy.filter(|r| r.text == clause)?.op;
            t.extend([
                listen(Each, E::Death).when("affected attacker credited for victim"),
                read(Selected, R::SkipUntap, Observe),
                write(Selected, R::Tapped, Clear).when("credited attacker eligible to untap"),
            ]);
        }
        "genesis_draw" => return Some(operand(t, &Operand::DrawCounted(crate::effects::genesis_draw(c)?))),
        _ => return None,
    }
    Some(true)
}

fn deathrite(t: &mut Vec<Term>, rule: d::MinionDeathriteSpec) {
    use d::MinionDeathriteSpec::*;
    match rule {
        DeathriteStrikeNearbyEnemy => {
            select(t, Enemy);
            t.extend([
                read(Source, R::Power, Observe),
                emit(Enemy, E::Strike).at(Scope::Nearby),
            ]);
        }
        DeathriteMaySummonFromCollection => {
            t.extend([
                read(Controller, R::Collection, Present).when("Horrible Hybrids"),
                choice(Controller).branch(Branch::Optional),
                transfer(Controller, R::Collection, R::Realm, 1)
                    .branch(Branch::Optional)
                    .when("Horrible Hybrids"),
            ]);
            t.extend(summon(Ally).map(|term| term.at(Scope::Here).branch(Branch::Optional)));
        }
        RevealAndSummon { count, target, plural } => {
            let name = format!("{target}{}", if plural { "s" } else { "" });
            let chosen = name.as_str();
            t.extend([
                read(Controller, R::Spellbook, Observe)
                    .at(Scope::Top)
                    .range(0, Some(count.into())),
                Term::new(Controller, Op::Reveal)
                    .at(Scope::Top)
                    .range(0, Some(count.into())),
                emit(Controller, E::Reveal)
                    .at(Scope::Top)
                    .range(0, Some(count.into())),
                transfer(Controller, R::Spellbook, R::Realm, 1)
                    .branch(Branch::PerItem)
                    .when(chosen),
            ]);
            t.extend(
                summon(Ally).map(|term| term.at(Scope::Here).branch(Branch::PerItem).when(chosen)),
            );
            random(t);
            t.push(
                write(Controller, R::DeckOrder, Reorder)
                    .when("unselected revealed spells go to bottom in random order"),
            );
        }
    }
}

fn end(t: &mut Vec<Term>, rule: d::HookEndOfTurn) {
    use d::HookEndOfTurn::*;
    let area = |scope| match scope {
        d::EndTurnScope::Here => Scope::Here,
        d::EndTurnScope::Nearby => Scope::Nearby,
    };
    match rule {
        KillSelf => kill(t, Source),
        UntapOtherAlly { scope } => {
            let area = area(scope);
            t.extend([
                choice(Controller).at(area),
                read(Ally, R::Tapped, Present).at(area).when("other ally"),
                read(Ally, R::SkipUntap, Observe),
                write(Ally, R::Tapped, Clear)
                    .at(area)
                    .when("eligible other ally"),
            ]);
        }
        MaySubmerge { scope } => {
            let area = area(scope);
            t.extend([
                choice(Controller).branch(Branch::Optional),
                read(Location, R::Water, Present).at(area),
                read(Each, R::Type, Present)
                    .at(area)
                    .when("minion or artifact"),
                write(Each, R::Region, Replace)
                    .at(area)
                    .when("submerge")
                    .branch(Branch::Optional)
                    .branch(Branch::PerItem),
            ]);
        }
        StrikeSelfOrAdjacent => {
            spells::ward(t);
            t.extend([
                choice(Controller),
                read(Source, R::Power, Observe),
                emit(Source, E::Strike)
                    .when("strike self")
                    .branch(Branch::Alternative),
                emit(Selected, E::Strike)
                    .at(Scope::Adjacent)
                    .when("strike another target unit")
                    .branch(Branch::Alternative),
            ]);
        }
        MayStep => {
            t.push(
                choice(Controller)
                    .at(Scope::Adjacent)
                    .branch(Branch::Optional),
            );
            t.extend(
                movement(Source).map(|term| term.at(Scope::Adjacent).branch(Branch::Optional)),
            );
        }
    }
}

fn top_site(t: &mut Vec<Term>, dest: &str) {
    t.extend([
        read(Controller, R::Atlas, Present).at(Scope::Top),
        Term::new(Controller, Op::Reveal).at(Scope::Top),
        emit(Controller, E::Reveal).at(Scope::Top),
        choice(Controller).at(Scope::Adjacent).when(dest),
        transfer(Controller, R::Atlas, R::Realm, 1)
            .at(Scope::Top)
            .branch(Branch::Success),
        emit(Location, E::SitePlay)
            .at(Scope::Adjacent)
            .branch(Branch::Success)
            .when(dest),
        emit(Location, E::Genesis)
            .at(Scope::Adjacent)
            .branch(Branch::Success)
            .when(dest),
    ]);
}

fn zone(t: &mut Vec<Term>, rule: d::GenesisZoneRuleSpec) {
    use d::GenesisZoneRuleSpec::*;
    match rule {
        TapPlayTopSiteMoveLoseAbility => {
            t.extend([
                read(Source, R::Tapped, Absent),
                write(Source, R::Tapped, Set),
            ]);
            top_site(t, "adjacent void or rubble");
            t.extend([
                write(Source, R::Location, Replace)
                    .at(Scope::AtDestination)
                    .branch(Branch::Success),
                emit(Source, E::Move).branch(Branch::Success),
                emit(Source, E::Entry).branch(Branch::OnArrival),
                write(Source, R::Abilities, Clear).when("remove this activation after site play"),
            ]);
        }
        GenesisMaySacrificeOtherDraw { count } => {
            t.extend([
                choice(Controller).branch(Branch::Optional),
                read(Ally, R::Type, Present)
                    .at(Scope::Here)
                    .when("other minion"),
                emit(Ally, E::Sacrifice)
                    .at(Scope::Here)
                    .branch(Branch::Optional),
                write(Ally, R::Existence, Remove)
                    .at(Scope::Here)
                    .branch(Branch::Optional),
                emit(Ally, E::Death)
                    .at(Scope::Here)
                    .branch(Branch::Optional),
            ]);
            t.extend(draw(Controller, count.into()).map(|term| term.branch(Branch::Success)));
        }
        GenesisPlayTopSiteToAdjacentRubble => top_site(t, "adjacent Rubble"),
        GenesisPlayOrDrawSite => {
            t.extend([
                choice(Controller),
                transfer(Controller, R::Hand, R::Realm, 1)
                    .branch(Branch::Alternative)
                    .when("legal site play"),
                emit(Location, E::SitePlay).branch(Branch::Alternative),
                emit(Location, E::Genesis).branch(Branch::Success),
                transfer(Controller, R::Atlas, R::Hand, 1).branch(Branch::Alternative),
                Term::new(Controller, Op::Hidden).branch(Branch::Alternative),
                emit(Controller, E::Draw)
                    .n(1)
                    .branch(Branch::Alternative)
                    .when("chose to draw"),
            ]);
        }
    }
}

fn turn(t: &mut Vec<Term>, rule: d::TurnChoiceRuleSpec) {
    use d::TurnChoiceRuleSpec::*;
    match rule {
        SwapNearbyEmptySites => t.extend([
            read(Source, R::Activation, Absent).when("own turn"),
            choice(Controller).n(2).at(Scope::Nearby),
            read(Location, R::Site, Present)
                .at(Scope::Nearby)
                .when("empty movable sites"),
            write(Location, R::Location, Replace)
                .n(2)
                .at(Scope::Nearby)
                .when("swap site positions"),
            write(Source, R::Activation, Set).until(Lifetime::Turn),
        ]),
        EndTurnFreezeHere => t.extend([Location, Each].map(|r| {
            write(r, R::Disabled, Set)
                .at(Scope::Here)
                .until(Lifetime::SourcePresent)
                .when("site or other minion")
        })),
        EndTurnCopyNearby => {
            t.extend([
                read(Source, R::Activation, Absent).when("no new Locusts summoned this turn"),
                choice(Controller).at(Scope::Nearby),
                read(Source, R::Form, Observe),
            ]);
            t.extend(summon(Ally).map(|term| term.at(Scope::Nearby).when("tapped copy of source")));
            t.push(
                write(Ally, R::Tapped, Set)
                    .at(Scope::Nearby)
                    .when("copy enters tapped")
                    .branch(Branch::Success),
            );
        }
        EndTurnEatOrShoot => t.extend([
            read(Source, R::Counter, Observe).when("stored eaten minion power"),
            choice(Controller)
                .branch(Branch::Alternative)
                .when("when empty, choose a dead minion"),
            read(Selected, R::Power, Observe).when("eaten dead minion's power"),
            transfer(Owner, R::Cemetery, R::Banished, 1)
                .branch(Branch::Alternative)
                .when("when empty"),
            write(Source, R::Counter, Set)
                .branch(Branch::Alternative)
                .when("store eaten minion power"),
            choice(Controller)
                .branch(Branch::Alternative)
                .when("when full, pick projectile direction"),
            write(Source, R::Counter, Clear)
                .branch(Branch::Alternative)
                .when("consume stored power to shoot"),
            emit(Selected, E::Damage)
                .range(0, None)
                .at(Scope::AlongPath)
                .branch(Branch::Alternative)
                .when("stored eaten minion power"),
            write(Selected, R::Damage, Add)
                .range(0, None)
                .at(Scope::AlongPath)
                .branch(Branch::Success),
        ]),
        GenesisDrawPrivateSpell => private_draw(t, Source, 1),
    }
}

pub(super) fn private_draw(t: &mut Vec<Term>, role: Role, count: i32) {
    t.extend([
        transfer(Controller, R::Spellbook, R::PrivateSpell, count),
        Term::new(Controller, Op::Hidden),
        emit(Controller, E::Draw).n(count),
        write(role, R::PrivateSpell, Grant)
            .n(count)
            .when("exclusive permission to cast drawn spells"),
    ]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reveal_window_and_target_drive_emission_and_analysis() {
        let mut source: Card = serde_json::from_value(serde_json::json!({
            "name":"Fixture", "type":"Minion", "keywords":{}, "script":{}
        })).unwrap();
        let line = |count: &str, name: &str| format!(
            "Deathrite → Reveal your next {count} spells, then summon all {name} from among them to this site. Put the rest on the bottom in a random order."
        );
        for (count, n, name, symbol) in [
            ("three", 3, "Foot Soldiers", "FootSoldier"),
            ("8", 8, "Skeletons", "Skeleton"),
        ] {
            let clause = line(count, name);
            source.text = format!("Charge\n{clause}");
            let (instruction, rule) = d::minion_deathrite(&source).unwrap();
            assert_eq!(instruction, clause);
            assert_eq!(rule.emit(), format!("MinionDeathrite::RevealAndSummon {{ count: {n}, target: named::{symbol} }}"));
            let mut terms = Vec::new();
            deathrite(&mut terms, rule);
            let reveal = terms.iter().find(|term| term.op == Op::Reveal).unwrap();
            assert_eq!(reveal.quantity, Some(Bounds { min: 0, max: Some(n) }));
        }
        let valid = line("three", "Frogs");
        for invalid in [
            line("0", "Frogs"), line("256", "Frogs"), line("2", "Lance"),
            line("two", "Unknown"), valid.replace("this site", "an adjacent site"),
            format!("{valid} Draw a spell."), format!("{valid}\n{valid}"),
        ] {
            source.text = invalid;
            assert!(d::minion_deathrite(&source).is_none(), "{}", source.text);
        }
        source.text = valid;
        source.kind = "Magic".into();
        assert!(d::minion_deathrite(&source).is_none());
    }
}
