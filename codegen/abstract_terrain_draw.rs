use super::core::ops::*;
use super::*;
use crate::catalog::{REVEAL_PHASES, reveal_top};

pub(super) fn project(
    t: &mut Vec<Term>,
    c: &Card,
    slots: &Slots,
    clause: &str,
    key: &str,
    binding: &str,
) -> Option<bool> {
    match binding {
        "draw_effect" => {
            t.push(listen(Each, E::Draw));
            match *core::occurrence(c, key, clause, core::DRAW_EFFECT)? {
                DrawEffect::TapStrongest { untapped_only } => {
                    if untapped_only {
                        t.push(read(Selected, R::Tapped, Absent));
                    }
                    t.extend([
                        read(Selected, R::Power, Observe)
                            .when("strongest eligible minion of drawing player"),
                        choice(Any).when("active player breaks strongest-minion ties, if any"),
                        write(Selected, R::Tapped, Set).when("strongest minion of drawing player"),
                    ]);
                }
                DrawEffect::NearbyLifeLoss { per_draw } => t.extend([
                    read(Each, R::Location, Observe)
                        .at(Scope::Nearby)
                        .when("Avatar of drawing player"),
                    read(Each, R::Counter, Observe).when("drawing player's accumulated draws this turn"),
                    write(Each, R::Life, Add)
                        .n(-i32::from(per_draw))
                        .branch(Branch::PerItem)
                        .when("each draw triggers loss for that player's accumulated draws so far this turn"),
                ]),
            }
        }
        "opening_hand" => match *core::occurrence(c, key, clause, core::OPENING_HAND)? {
            OpeningRule::Hand {
                sites,
                spells,
                sites_in_spellbook,
            } => {
                t.push(
                    read(
                        Controller,
                        R::Atlas,
                        if sites_in_spellbook { Absent } else { Observe },
                    )
                    .when("setup"),
                );
                if sites > 0 {
                    t.push(
                        transfer(Controller, R::Atlas, R::Hand, sites.into()).when("opening hand"),
                    );
                }
                t.push(
                    transfer(Controller, R::Spellbook, R::Hand, spells.into()).when(
                        if sites_in_spellbook {
                            "opening hand includes spells and sites"
                        } else {
                            "opening spells"
                        },
                    ),
                );
                if sites_in_spellbook {
                    t.push(write(Controller, R::Spellbook, Grant).when("sites allowed in deck"));
                }
            }
        },
        "start_reveal" => {
            let (_, prefix) = REVEAL_PHASES[0];
            let rule = reveal_top(clause.strip_prefix(prefix)?)?;
            if !c.clause(clause) {
                return None;
            }
            let owner = match rule.deck {
                DeckOwner::Controller => Controller,
                DeckOwner::Opponent => Opponent,
            };
            t.extend([
                read(owner, R::Spellbook, Present).at(Scope::Top),
                Term::new(owner, Op::Reveal).at(Scope::Top),
                emit(owner, E::Reveal).at(Scope::Top),
            ]);
            if matches!(rule.entry, Entry::MaySummonHere) {
                t.push(choice(Controller).branch(Branch::Optional));
            }
            t.push(
                transfer(owner, R::Spellbook, R::Realm, 1)
                    .at(Scope::Here)
                    .branch(Branch::Success)
                    .when(format!("eligible minion {:?}", rule.filter)),
            );
            t.push(
                write(Selected, R::Control, Set)
                    .branch(Branch::Success)
                    .when("summoner"),
            );
            t.extend(summon(Selected).map(|term| term.at(Scope::Here).branch(Branch::Success)));
            if matches!(rule.rest, Rest::Bottom) {
                t.push(
                    write(owner, R::DeckOrder, Reorder)
                        .branch(Branch::Alternative)
                        .when("put revealed card on bottom"),
                );
            }
        }
        "archive_cycle" => {
            match *core::occurrence(c, key, clause, core::ARCHIVE_CYCLE)? {
                ArchiveCycle::CaptureOnEntryRestoreOnDeath { banish_source } => {
                    if key.starts_with("Genesis/") {
                        for resource in [
                            R::Realm,
                            R::Control,
                            R::Owner,
                            R::Location,
                            R::Region,
                            R::Tapped,
                            R::Damage,
                            R::Equipment,
                            R::Site,
                            R::Form,
                            R::Ward,
                            R::Stealth,
                            R::Disabled,
                            R::Abilities,
                            R::Expiry,
                            R::Activation,
                        ] {
                            t.push(
                                read(Each, resource, Observe)
                                    .at(Scope::Realm)
                                    .when("record archived card state"),
                            );
                        }
                        t.push(write(Source, R::Realm, Grant).when("remember archive snapshot"));
                    } else {
                        for resource in [
                            R::Realm,
                            R::Control,
                            R::Owner,
                            R::Location,
                            R::Region,
                            R::Tapped,
                            R::Damage,
                            R::Equipment,
                            R::Site,
                            R::Form,
                            R::Ward,
                            R::Stealth,
                            R::Disabled,
                            R::Abilities,
                            R::Expiry,
                            R::Activation,
                        ] {
                            t.push(
                                write(Each, resource, Replace)
                                    .at(Scope::Realm)
                                    .when("restore recorded archived card state"),
                            );
                        }
                        for zone in [R::Cemetery, R::Hand, R::Atlas, R::Spellbook, R::Collection] {
                            t.push(transfer(Any, zone, R::Realm, 1).branch(Branch::PerItem)
                            .when("retrieve the exact archived occurrence if still accessible"));
                        }
                        t.extend([
                        write(Each, R::DeckOrder, Replace).when("clear known order information for a deck searched during retrieval"),
                        write(Each, R::Equipment, Clear).when("detach live newcomer if its carrier is restored"),
                        transfer(Owner, R::Realm, R::Banished, 1).branch(Branch::PerItem)
                            .when("physical site or foundation displaced by an archived site"),
                    ]);
                        if banish_source {
                            t.push(
                                write(Owner, R::Banished, Add)
                                    .n(1)
                                    .when("banish source after restore"),
                            );
                        }
                    }
                }
            }
        }
        "top_access" => match *core::occurrence(c, key, clause, core::TOP_ACCESS)? {
            TopAccess::ReadOwnMagic { include_start } => {
                t.extend([
                    read(Controller, R::Spellbook, Observe).at(Scope::Top),
                    Term::new(Controller, Op::Hidden)
                        .at(Scope::Top)
                        .when("controller can inspect top spell"),
                    continuous(write(Controller, R::Spellbook, Grant), Layer::Restriction)
                        .at(Scope::Top)
                        .when("may cast Magic directly from top of spellbook"),
                ]);
                if include_start {
                    t.push(
                        listen(Controller, E::Start).when("offer top spell access at turn start"),
                    );
                }
            }
            TopAccess::RevealMinionsHere { evil_only } => t.extend([
                read(Controller, R::Spellbook, Observe).at(Scope::Top),
                Term::new(Controller, Op::Reveal)
                    .at(Scope::Top)
                    .when("reveal eligible top spell"),
                continuous(write(Controller, R::Spellbook, Grant), Layer::Restriction)
                    .at(Scope::Top)
                    .when(if evil_only {
                        "may cast Evil minion from top here"
                    } else {
                        "may cast minion from top here"
                    }),
            ]),
        },
        "deck_look_rule" => {
            let rule = slots.printed.deck_look.filter(|r| r.text == clause)?.op;
            let (deck, scope, count, destination) = match rule {
                d::DeckLookSpec::OrderTopSpells => (
                    R::Spellbook,
                    Scope::Top,
                    3,
                    "reorder viewed cards into any order on top",
                ),
                d::DeckLookSpec::KeepTopSite => (
                    R::Atlas,
                    Scope::Top,
                    4,
                    "keep one on top, put the others on bottom",
                ),
                d::DeckLookSpec::RaiseBottomSpell => (
                    R::Spellbook,
                    Scope::Unspecified,
                    3,
                    "look at bottom cards and move one to top",
                ),
            };
            t.extend([
                read(Controller, deck, Observe)
                    .range(0, Some(count))
                    .at(scope)
                    .when(destination),
                Term::new(Controller, Op::Hidden)
                    .at(scope)
                    .when("private look"),
                choice(Controller),
                write(Controller, R::DeckOrder, Reorder)
                    .at(scope)
                    .when(destination),
            ]);
        }
        "reveal_genesis" => match *core::occurrence(c, key, clause, core::REVEAL_GENESIS)? {
            RevealGenesis::HideCarriableUnderSite { diagonal } => {
                let scope = if diagonal {
                    Scope::Nearby
                } else {
                    Scope::Adjacent
                };
                select(t, Selected);
                t.extend([
                    read(Selected, R::Type, Present)
                        .at(scope)
                        .when("carriable artifact"),
                    write(Selected, R::Location, Set)
                        .at(Scope::Here)
                        .when("hidden beneath source site"),
                    write(Selected, R::Equipment, Clear)
                        .at(Scope::Here)
                        .when("detach hidden artifact from bearer if any"),
                    Term::new(Selected, Op::Hidden).at(Scope::Here),
                ]);
            }
            RevealGenesis::RevealOpponentHand { may_banish } => {
                t.extend([
                    choice(Controller).when("target opponent"),
                    read(Opponent, R::Hand, Observe),
                    Term::new(Opponent, Op::Reveal).when("opponent's hand"),
                    emit(Opponent, E::Reveal),
                ]);
                if may_banish {
                    t.extend([
                        choice(Controller)
                            .branch(Branch::Optional)
                            .when("revealed card"),
                        transfer(Opponent, R::Hand, R::Banished, 1).branch(Branch::Optional),
                    ]);
                }
            }
        },
        "summon_when_seen" => match *core::occurrence(c, key, clause, core::SUMMON_WHEN_SEEN)? {
            SightTrigger::OpponentSees { hand, book } => {
                t.extend([
                    listen(Source, E::Reveal).when("seen by opponent"),
                    choice(Controller)
                        .branch(Branch::Optional)
                        .when("summon destination"),
                ]);
                for (enabled, zone) in [(hand, R::Hand), (book, R::Spellbook)] {
                    if enabled {
                        t.push(
                            transfer(Owner, zone, R::Realm, 1)
                                .branch(Branch::Success)
                                .when("this card if seen in indicated zone"),
                        );
                    }
                }
                t.extend(summon(Source).map(|term| term.branch(Branch::Success)));
            }
        },
        "start_turn_policy" => {
            let policy = slots.printed.start_turn.filter(|r| r.text == clause)?.op;
            start(t, policy);
        }
        "end_turn_policy" => {
            let policy = slots.printed.end_turn.filter(|r| r.text == clause)?.op;
            end(t, policy);
        }
        "search_rule" => {
            let rule = slots.printed.search.filter(|r| r.text == clause)?.op;
            search(t, rule);
        }
        _ => return None,
    }
    Some(true)
}

fn start(t: &mut Vec<Term>, rule: d::StartTurnPolicySpec) {
    use d::StartTurnPolicySpec::*;
    match rule {
        AttackOrStepTowardClosestMinion => {
            t.extend([
                listen(Each, E::Start),
                read(Each, R::Location, Observe).when("closest minions and available attacks"),
                read(Source, R::Attack, Present).when("can attack a minion in range of motion"),
                read(Source, R::Form, Present).when("existing automaton minion"),
            ]);
            random(t);
            t.extend([
                emit(Source, E::Attack)
                    .branch(Branch::Success)
                    .when("random eligible minion"),
                write(Selected, R::Damage, Add)
                    .branch(Branch::Success)
                    .when("attack combat damage"),
                choice(Controller)
                    .branch(Branch::Alternative)
                    .when("multiple steps toward the closest minion"),
            ]);
            t.extend(movement(Source).map(|term| {
                term.branch(Branch::Alternative)
                    .when("one step toward closest minion if unable to attack")
            }));
        }
        PullNearbyEnemyOneStep => {
            select(t, Enemy);
            t.extend(
                forced_step(Enemy)
                    .map(|term| term.at(Scope::Nearby).when("one step toward source")),
            );
        }
        TapNearbyEnemy => {
            select(t, Enemy);
            t.extend(
                [write(Enemy, R::Tapped, Set), emit(Enemy, E::Tap)]
                    .map(|term| term.at(Scope::Nearby)),
            );
        }
        EachPlayerDrawPerFaerie | EachPlayerDiscardPerFaerie => {
            t.push(
                read(Each, R::Type, Observe)
                    .at(Scope::Realm)
                    .when("count Faeries"),
            );
            for role in [Controller, Opponent] {
                if rule == EachPlayerDrawPerFaerie {
                    t.extend(draw(role, 1).map(|term| term.branch(Branch::PerItem)));
                } else {
                    t.extend([
                        choice(role)
                            .branch(Branch::PerItem)
                            .when("spell to discard"),
                        transfer(role, R::Hand, R::Cemetery, 1)
                            .branch(Branch::PerItem)
                            .when("spell"),
                        emit(role, E::Discard).branch(Branch::PerItem),
                    ]);
                }
            }
        }
        PeekTopSiteOrSpellMayBottom => t.extend([
            choice(Controller).when("atlas or spellbook"),
            read(Controller, R::Atlas, Observe).at(Scope::Top),
            read(Controller, R::Spellbook, Observe).at(Scope::Top),
            Term::new(Controller, Op::Hidden).at(Scope::Top),
            choice(Controller).branch(Branch::Optional),
            write(Controller, R::DeckOrder, Reorder)
                .branch(Branch::Optional)
                .when("move viewed card to bottom of chosen deck"),
        ]),
        MaySacrificeSelfAndOtherArtifactDraw { count } => {
            t.extend([
                read(Bearer, R::Equipment, AtLeast).n(2),
                choice(Controller)
                    .branch(Branch::Optional)
                    .when("other carried artifact"),
                write(Source, R::Existence, Remove).branch(Branch::Optional),
                write(Secondary, R::Existence, Remove).branch(Branch::Optional),
                emit(Source, E::Sacrifice).branch(Branch::Success),
                emit(Secondary, E::Sacrifice).branch(Branch::Success),
            ]);
            t.extend(draw(Controller, count.into()).map(|term| term.branch(Branch::Success)));
        }
        WinWithGuests => t.extend([
            read(Each, R::Existence, Present)
                .at(Scope::Here)
                .when("Arthur and Guinevere"),
            write(Controller, R::Victory, Set).branch(Branch::Success),
        ]),
    }
}

fn end(t: &mut Vec<Term>, rule: d::EndTurnPolicySpec) {
    use d::EndTurnPolicySpec::*;
    match rule {
        ClaimUnoccupiedSite => t.extend([
            read(Location, R::Site, Present).at(Scope::Here),
            read(Enemy, R::Existence, Absent)
                .at(Scope::Here)
                .when("no enemy occupants"),
            write(Location, R::Control, Replace)
                .at(Scope::Here)
                .until(Lifetime::Permanent)
                .branch(Branch::Success)
                .when("source controller"),
        ]),
        MayBurrow => t.extend([
            choice(Controller).branch(Branch::Optional),
            write(Source, R::Region, Set)
                .when("Underground")
                .branch(Branch::Optional),
        ]),
        UntapIfCastNonFireSpell => t.extend([
            listen(Controller, E::Cast).when("non-fire spell this turn"),
            write(Source, R::Tapped, Clear).when("non-fire spell was cast this turn"),
            emit(Source, E::Untap).branch(Branch::Success),
        ]),
        ReturnToOwnerHand => t.extend([
            listen(Each, E::End),
            transfer(Owner, R::Realm, R::Hand, 1).when("this artifact"),
        ]),
        DelayedDestroyTarget => t.extend([
            read(Selected, R::Existence, Present).branch(Branch::Delayed),
            write(Selected, R::Existence, Remove)
                .branch(Branch::Delayed)
                .when("previously affected minion"),
            emit(Selected, E::Death)
                .branch(Branch::Success)
                .branch(Branch::Delayed),
        ]),
    }
}

fn search(t: &mut Vec<Term>, rule: d::SearchRuleSpec) {
    use d::SearchRuleSpec::*;
    if let LimitOpponentSearchTop { count } = rule {
        t.extend([
            read(Opponent, R::Search, Present).when("opponent would search a deck"),
            continuous(
                write(Opponent, R::Search, Replace)
                    .at(Scope::Top)
                    .n(count as i32),
                Layer::Replacement,
            ),
        ]);
        return;
    }
    t.extend([
        read(Controller, R::Search, Observe).when("spellbook, subject to search replacement"),
        Term::new(Controller, Op::Hidden).when("private search"),
        choice(Controller),
    ]);
    let (limit, criterion) = match rule {
        DistinctBeastsUpToCostX => (None, "distinct Beasts with total cost at most X"),
        CheapArtifact => (Some(1), "artifact costing at most one"),
        ExceptionalMortal => (Some(1), "Exceptional Mortal"),
        LimitOpponentSearchTop { .. } => unreachable!(),
    };
    t.extend([
        emit(Selected, E::Reveal)
            .branch(Branch::Success)
            .when("selected matching cards"),
        Term::new(Controller, Op::Transfer(R::Spellbook, R::Hand))
            .range(0, limit)
            .when(criterion),
        write(Controller, R::DeckOrder, Reorder).when("shuffle spellbook"),
    ]);
    random(t);
}

#[cfg(test)]
mod binding_tests {
    use super::*;
    #[test]
    fn the_golem_hunts_as_an_existing_automaton() {
        let mut terms = Vec::new();
        start(
            &mut terms,
            d::StartTurnPolicySpec::AttackOrStepTowardClosestMinion,
        );
        assert!(terms.iter().all(|t| !matches!(t.op, Op::Write(R::Form, _))));
        assert!(
            terms
                .iter()
                .any(|t| t.role == Source && t.op == Op::Read(R::Form, Present))
        );
        assert!(terms.iter().any(|t| {
            t.role == Controller && t.op == Op::Choice && t.branch == Branch::Alternative
        }));
    }

    #[test]
    #[should_panic(expected = "duplicate turn policy on Repeated")]
    fn repeated_turn_line_cannot_silently_drop_a_trigger() {
        let &(kind, text, _) = &d::START_TURN_POLICY_RULES[0];
        let card: Card = serde_json::from_value(serde_json::json!({
            "name": "Repeated", "type": kind, "text": format!("{0}\n\n{0}", text.line),
            "keywords": {}, "script": {},
        })).unwrap();
        text.on(&card);
    }

    #[test]
    fn exact_turn_occurrences_reject_prefixes_and_ambiguous_rules() {
        for &(kind, text, rule) in d::START_TURN_POLICY_RULES {
            let mut card:Card=serde_json::from_value(serde_json::json!({"name":"renamed","type":kind,"text":text.line,"keywords":{},"script":{}})).unwrap();
            let mut terms = Vec::new();
            assert_eq!(
                project(
                    &mut terms,
                    &card,
                    &crate::catalog::instructions(&card),
                    text.clause(kind),
                    "StartOfTurn/0",
                    "start_turn_policy"
                ),
                Some(true)
            );
            assert!(!terms.is_empty());
            let mut expected = vec![];
            start(&mut expected, rule);
            assert_eq!(terms, expected);
            let duplicate = [(kind, text, rule); 2];
            assert!(
                std::panic::catch_unwind(|| crate::catalog::PrintedRule::turn(&card, &duplicate))
                    .is_err()
            );
            card.text.insert_str(0, "different condition ");
            assert_eq!(
                crate::catalog::instructions(&card).printed.start_turn.map(|r| r.op),
                None
            );
        }
    }
}
