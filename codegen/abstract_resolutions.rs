//! Project the typed minion instructions at their printed boundaries.
use super::*;

use crate::declarations::resolutions::Fragment;

#[cfg(test)]
pub(super) fn resolution(t: &mut Vec<Term>, p: Program) -> bool {
    project(t, p, "")
}

pub(super) fn project(t: &mut Vec<Term>, p: Program, key: &str) -> bool {
    let Some(part) = p.fragment(key) else {
        return false;
    };
    project_part(t, p, part)
}

fn project_part(t: &mut Vec<Term>, p: Program, part: Fragment) -> bool {
    let includes = |effect| part == Fragment::Whole || part == effect;
    match p {
        Program::Select(c) => {
            let at = match c.reach {
                Reach::Adjacent => Scope::Adjacent,
                Reach::Nearby => Scope::Nearby,
            };
            t.push(
                read(Selected, R::Location, Observe)
                    .at(at)
                    .when(format!("{:?}", c.select.subject())),
            );
            if c.select.targeted() {
                t.push(read(Selected, R::Existence, Present).at(at));
            }
            t.push(choice(Controller));
            target_checks(t, c.select, at, Branch::Always);
            match c.select.subject() {
                Subject::TappedAlly => t.extend([
                    read(Selected, R::Tapped, Present),
                    read(Selected, R::Control, Present).when("ally"),
                ]),
                Subject::EnemyMinion => t.push(read(Selected, R::Control, Present).when("enemy")),
                Subject::WoundedMinion => t.push(read(Selected, R::Damage, Present)),
                Subject::Warded => t.push(read(Selected, R::Ward, Present)),
                Subject::Monster => t.push(read(Selected, R::Type, Present).when("Monster")),
                Subject::SpellcasterMinion => {
                    t.push(read(Selected, R::Keyword, Present).when("Spellcaster"))
                }
                Subject::AnyUnit => {}
            }
            if let Some(n) = c.heal_instead {
                t.push(
                    write(Controller, R::Life, Add)
                        .n(n)
                        .branch(Branch::Alternative),
                );
            }
            match c.outcome {
                Outcome::Untap => {
                    t.extend([write(Selected, R::Tapped, Clear), emit(Selected, E::Untap)])
                }
                Outcome::TapAndPull => {
                    t.extend([write(Selected, R::Tapped, Set), emit(Selected, E::Tap)]);
                    t.extend(movement(Selected));
                }
                Outcome::Damage(n) => t.extend(damage(Selected, n.into())),
                Outcome::Kill => kill(t, Selected),
                Outcome::Ward => t.push(write(Selected, R::Ward, Set)),
                Outcome::TransferWard => {
                    t.extend([write(Selected, R::Ward, Clear), write(Source, R::Ward, Set)])
                }
            }
        }
        Program::Order(ops) => {
            for op in ops {
                match op {
                    DeckOp::MayBottom | DeckOp::OpponentMayExchange => {
                        let chooser = if matches!(op, DeckOp::MayBottom) {
                            Controller
                        } else {
                            Opponent
                        };
                        if chooser == Controller {
                            t.push(read(Controller, R::Spellbook, Observe).at(Scope::Top).n(1));
                        }
                        t.extend([
                            choice(chooser).branch(Branch::Optional),
                            Term::new(chooser, Op::Hidden),
                            write(Controller, R::DeckOrder, Reorder)
                                .at(Scope::Top)
                                .branch(Branch::Optional),
                        ])
                    }
                    DeckOp::Draw(n) => zones::choose_draw(t, *n),
                }
            }
        }
        Program::Banish(b) => {
            let zone = match b.access {
                PileAccess::SearchSpellbook => R::Spellbook,
                PileAccess::LookAtCollection => R::Collection,
            };
            t.extend([
                choice(Controller).when("choose pile owner"),
                Term::new(Controller, Op::Hidden),
                read(Owner, zone, Observe),
                choice(Controller).branch(Branch::PerItem),
            ]);
            if b.eligible == PickFilter::Beasts {
                t.push(read(Selected, R::Type, Present).when("Beast"));
            }
            t.push(
                Term::new(Owner, Op::Transfer(zone, R::Banished))
                    .range(0, Some(b.count.limit().into()))
                    .when(if b.count.allows_stop() {
                        "may stop early"
                    } else {
                        "until count reached or no eligible cards"
                    }),
            );
            if b.access == PileAccess::SearchSpellbook {
                t.extend([
                    read(Owner, R::Search, Observe),
                    Term::new(Owner, Op::Rng),
                    emit(Owner, E::Random),
                    write(Owner, R::DeckOrder, Reorder),
                ]);
            }
        }
        Program::Meet(c) => {
            let area = match c.select.subject() {
                Participants::WeakerAllyInRegion => Scope::Region,
                Participants::AdjacentMinion => Scope::Adjacent,
                Participants::OtherHere => Scope::Here,
            };
            let branch = if c.optional { Branch::Optional } else { Branch::Always };
            t.push(choice(Controller).when(format!("{:?}", c.select.subject())).branch(branch));
            if c.select.targeted() {
                t.push(read(Selected, R::Existence, Present).at(area).branch(branch));
            }
            target_checks(t, c.select, area, branch);
            match c.select.subject() {
                Participants::WeakerAllyInRegion => t.extend([
                    read(Source, R::Power, Observe),
                    read(Selected, R::Power, Observe),
                    read(Selected, R::Control, Present)
                        .when("weaker allied minion")
                        .at(Scope::Region),
                ]),
                Participants::AdjacentMinion | Participants::OtherHere => {
                    t.push(read(Selected, R::Location, Observe).at(area).when("other minion"));
                }
            }
            match c.travel {
                Travel::FlyTo => {
                    t.extend(movement(Source).map(|x| x.when("shortest flight to selected minion")))
                }
                Travel::PullHere => t.extend(forced_step(Selected).map(|x| x.at(Scope::Here))),
                Travel::AlreadyHere => {}
            }
            let contact = |x: Term| {
                x.branch(Branch::OnArrival)
                    .when("both still present and sharing location")
            };
            match c.then {
                ContactEffect::GiveWard => t.push(contact(write(Selected, R::Ward, Set))),
                ContactEffect::CarryDisabled => t.extend(
                    [
                        write(Selected, R::Cargo, Set),
                        write(Selected, R::Disabled, Set),
                    ]
                    .map(|x| contact(x.until(Lifetime::SourcePresent))),
                ),
                ContactEffect::Cocoon => t.extend([
                    contact(write(Selected, R::Disabled, Set).until(Lifetime::UntilReplaced)),
                    read(Secondary, R::Tapped, Absent)
                        .at(Scope::Here)
                        .when("unit at cocoon"),
                    write(Secondary, R::Tapped, Set)
                        .branch(Branch::Optional)
                        .when("tap to release"),
                    write(Selected, R::Disabled, Clear)
                        .branch(Branch::Delayed)
                        .when("cocoon released"),
                ]),
            }
        }
        Program::Find(s) | Program::TapToFind(s) => {
            if includes(Fragment::FindAndSummon) {
                if matches!(p, Program::TapToFind(_)) {
                    tap(t)
                };
                t.extend([
                    choice(Controller).branch(Branch::Optional),
                    read(Controller, R::Search, Observe),
                    read(Selected, R::Type, Observe).when(format!("{:?}", s.filter)),
                ]);
                if let Filter::Beast { airborne, max_cost } = s.filter {
                    t.push(read(Selected, R::CastCost, AtMost).n(max_cost));
                    if airborne {
                        t.push(read(Selected, R::Keyword, Present).when("Airborne"));
                    }
                }
                if s.zones.iter().any(|&zone| zone != SearchZone::Cemetery) {
                    t.push(Term::new(Controller, Op::Hidden));
                }
                for zone in s.zones {
                    let resource = match zone {
                        SearchZone::Hand => R::Hand,
                        SearchZone::Cemetery => R::Cemetery,
                        SearchZone::SpellbookOnRequest => R::Spellbook,
                        SearchZone::TopThenShuffle(n) => {
                            t.push(read(Controller, R::Spellbook, Observe)
                                .at(Scope::Top).range(0, Some((*n).into())));
                            R::Spellbook
                        }
                    };
                    t.push(
                        transfer(Controller, resource, R::Realm, 1)
                            .branch(Branch::Alternative)
                            .when("one legal card from a single searched zone"),
                    );
                }
                let at = match s.summon {
                    Placement::Here => Scope::Here,
                    Placement::WithinRegion => Scope::Nearby,
                    Placement::Anywhere => Scope::Realm,
                };
                t.extend(summon(Selected).map(|x| x.at(at).branch(Branch::Success)));
                let shuffle = if s.top().is_some() {
                    Some("after search, even if declined")
                } else {
                    s.zones.contains(&SearchZone::SpellbookOnRequest).then_some("spellbook searched")
                };
                if let Some(guard) = shuffle {
                    t.extend(
                        [
                            Term::new(Controller, Op::Rng),
                            emit(Controller, E::Random),
                            write(Controller, R::DeckOrder, Reorder),
                        ]
                        .map(|x| x.when(guard)),
                    );
                }
            }
            if s.bound_to_source && includes(Fragment::SourceLeaves) {
                t.extend([
                    read(Source, R::Existence, Observe),
                    write(Selected, R::Existence, Remove)
                        .branch(Branch::Delayed)
                        .when("source leaves realm"),
                    transfer(Owner, R::Realm, R::Banished, 1)
                        .branch(Branch::Delayed)
                        .when("bound summon remains"),
                ]);
            }
        }
        Program::ForwardStrike { steps } => {
            t.extend(forced_step(Source).map(|x| {
                x.at(Scope::Forward)
                    .range(0, Some(steps.into()))
                    .branch(Branch::PerItem)
            }));
            t.extend(
                [
                    choice(Controller),
                    read(Selected, R::Location, Observe).at(Scope::Here),
                    read(Source, R::Power, Observe),
                    emit(Source, E::Strike),
                    emit(Selected, E::Damage).range(0, None),
                    write(Selected, R::Damage, Add).range(0, None),
                    emit(Selected, E::Death).when("lethal"),
                ]
                .map(|x| {
                    x.branch(Branch::OnArrival)
                        .when("other unit at each entered location")
                }),
            );
        }
        Program::MayReturnAttackedAllyHere { weaker_only, other } => {
            t.extend([
                Term::new(Ally, Op::Listen(E::Attack)).at(Scope::Here),
                read(Ally, R::Control, Present).when(format!("other={other}")),
                read(Ally, R::Owner, Observe),
            ]);
            if weaker_only {
                t.extend([
                    read(Source, R::Power, Observe),
                    read(Ally, R::Power, Observe),
                ])
            }
            t.extend([
                choice(Controller).branch(Branch::Optional),
                transfer(Owner, R::Realm, R::Hand, 1).branch(Branch::Optional),
                write(Ally, R::Existence, Remove).branch(Branch::Success),
            ]);
            t.push(
                write(Ally, R::Cargo, Clear)
                    .when("detach cargo if returned")
                    .branch(Branch::Success),
            );
        }
        Program::MayPushHereAfterMagic {
            include_caster,
            allow_void,
        } => {
            t.extend([
                Term::new(Source, Op::Listen(E::Cast)).when("magic"),
                choice(Controller).branch(Branch::Optional),
                read(Selected, R::Location, Observe)
                    .at(Scope::Here)
                    .when(format!("include caster={include_caster}")),
            ]);
            t.extend(forced_step(Selected).map(|x| {
                x.at(Scope::Adjacent)
                    .branch(Branch::Optional)
                    .when(format!("push, void={allow_void}"))
            }));
            t.push(
                read(Location, R::Region, Observe)
                    .at(Scope::Adjacent)
                    .when("legal push destination after cast"),
            );
        }
        Program::FromCollectionOnDeath {
            summon: token,
            death_token,
        } => {
            if includes(Fragment::SummonFromCollection) {
                t.push(transfer(Controller, R::Collection, R::Realm, 1).when(format!("{token:?}")));
                t.extend(summon(Selected).map(|x| x.at(Scope::Here)));
            }
            if includes(Fragment::GrantDeathTrigger) {
                t.push(
                    write(Selected, R::Abilities, Grant)
                        .when("death token trigger on summoned occurrence")
                        .until(Lifetime::SourcePresent),
                );
                t.push(Term::new(Selected, Op::Listen(E::Death)).branch(Branch::Delayed));
                t.extend(
                    summon(Secondary)
                        .map(|x| x.branch(Branch::Delayed).when(format!("{death_token:?}"))),
                );
            }
        }
        Program::RiseOnAllyDeath {
            mortal_only,
            land_only,
            tapped,
        } => {
            t.extend([
                Term::new(Ally, Op::Listen(E::Death)),
                read(Ally, R::Type, Observe).when(format!("mortal={mortal_only}")),
                read(Location, R::Region, Observe).when(format!("land={land_only}")),
                read(Source, R::Control, Observe),
                choice(Controller).branch(Branch::Optional),
                transfer(Controller, R::Cemetery, R::Realm, 1).branch(Branch::Optional),
            ]);
            t.push(read(Ally, R::Location, Observe).when("last location at death"));
            if tapped {
                t.push(
                    write(Source, R::Tapped, Set)
                        .branch(Branch::Success)
                        .when("before arrival reactions"),
                )
            }
            t.extend(summon(Source).map(|x| x.branch(Branch::Optional).at(Scope::AtDestination)));
        }
        Program::DeployAdjacent {
            top, eligible, ..
        } => {
            if includes(Fragment::Inspect) {
                let limit = Some(i32::from(top));
                t.extend([
                    read(Controller, R::Search, Observe),
                    read(Controller, R::Spellbook, Observe)
                        .at(Scope::Top)
                        .range(0, limit),
                    Term::new(Controller, Op::Hidden)
                        .at(Scope::Top)
                        .range(0, limit),
                ]);
            }
            if includes(Fragment::Deploy) {
                t.extend([
                    choice(Controller).branch(Branch::Optional),
                    read(Location, R::Site, Present)
                        .at(Scope::Adjacent)
                        .when("distinct sites"),
                    read(Selected, R::Type, Observe).when(eligible.describe()),
                    Term::new(Controller, Op::Transfer(R::Spellbook, R::Realm))
                        .range(0, Some(top.into()))
                        .when(eligible.describe()),
                ]);
                t.extend(summon(Selected).map(|x| x.at(Scope::Adjacent).branch(Branch::PerItem)));
            }
            if includes(Fragment::Bottom) {
                if top > 1 {
                    t.push(choice(Controller).when("distinct unselected cards"));
                }
                t.push(
                    write(Controller, R::DeckOrder, Reorder)
                        .range(0, Some(top.into()))
                        .when("unselected cards to bottom"),
                );
            }
        }
        Program::ReturnAtStart {
            underground,
            banish_on_repeat,
        } => {
            if includes(Fragment::Return) {
                t.extend([
                    read(Location, R::Site, Observe).when("starting square"),
                    read(Source, R::Owner, Observe),
                    write(Source, R::Region, Replace)
                        .when(format!("underground={underground}"))
                        .branch(Branch::Success),
                ]);
                t.extend(
                    summon(Source)
                        .map(|x| x.when("legal starting location").branch(Branch::Success)),
                );
                if banish_on_repeat {
                    t.push(
                        write(Source, R::Expiry, Set)
                            .until(Lifetime::Turn)
                            .branch(Branch::Success)
                            .when("remember returned occurrence"),
                    );
                }
            }
            if banish_on_repeat && includes(Fragment::RepeatDeath) {
                t.extend([
                    read(Source, R::Expiry, Present).until(Lifetime::Turn),
                    transfer(Source, R::Realm, R::Banished, 1)
                        .branch(Branch::Alternative)
                        .when("repeat death this turn"),
                ]);
            }
        }
        Program::OnTurn(timing, action) => {
            let guard = format!("{timing:?}");
            for (applies, event) in [
                (timing != Timing::End, E::Start),
                (timing != Timing::Start, E::End),
            ] {
                if applies && !t.iter().any(|x| x.op == Op::Listen(event)) {
                    t.push(Term::new(Controller, Op::Listen(event)));
                }
            }
            match action {
                TurnAction::PullAdjacentEnemies { require_submerged } => {
                    if require_submerged {
                        t.push(read(Source, R::Region, Present).when("submerged"))
                    }
                    t.push(read(Enemy, R::Location, Observe).at(Scope::Adjacent));
                    t.extend(
                        forced_step(Enemy)
                            .map(|x| x.branch(Branch::PerItem).when(format!("{guard} pull"))),
                    )
                }
                TurnAction::MayPushEachEnemyHere { allow_void } => {
                    t.extend([
                        read(Enemy, R::Location, Observe).at(Scope::Here),
                        choice(Controller).branch(Branch::PerItem),
                    ]);
                    t.extend(forced_step(Enemy).map(|x| {
                        x.branch(Branch::Optional)
                            .branch(Branch::PerItem)
                            .when(format!("{guard} push, void={allow_void}"))
                    }))
                }
                TurnAction::MayTransferWard {
                    reach,
                    include_sites,
                } => t.extend([
                    choice(Controller).branch(Branch::Optional),
                    read(Selected, R::Ward, Present).when(format!("{guard} {reach:?}")),
                    write(Selected, R::Ward, Clear).branch(Branch::Optional),
                    write(Secondary, R::Ward, Set)
                        .branch(Branch::Success)
                        .when(format!("{reach:?}, sites={include_sites}")),
                ]),
                TurnAction::ChooseFlightOrMonument => {
                    if includes(Fragment::Flight) {
                        t.push(choice(Controller).when(guard));
                        t.push(
                            write(Source, R::Keyword, Grant)
                                .when("Airborne")
                                .until(Lifetime::UntilReplaced),
                        );
                    }
                    if includes(Fragment::Monument) {
                        t.push(
                            write(Source, R::Type, Replace)
                                .when("Monument")
                                .branch(Branch::Alternative)
                                .until(Lifetime::UntilReplaced),
                        );
                    }
                }
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn printed_parts_partition_mutations_and_extra_triggers_repeat_them() {
        let mutations = |terms: Vec<Term>| {
            terms
                .into_iter()
                .filter(|x| matches!(x.op, Op::Write(..) | Op::Transfer(..)))
                .collect::<Vec<_>>()
        };
        for &(text, program) in DEFINITIONS {
            if program.fragments().is_empty() {
                continue;
            }
            let mut whole = vec![];
            assert!(project_part(&mut whole, program, Fragment::Whole));
            let mut joined = vec![];
            let mut seen = std::collections::BTreeSet::new();
            for &(key, _) in program.fragments() {
                assert!(seen.insert(key));
                let start = joined.len();
                assert!(project(&mut joined, program, key), "{text} {key}");
                assert!(joined.len() > start, "{text} {key}");
            }
            let expected = mutations(whole);
            assert_eq!(mutations(joined), expected, "{text}");
            let mut repeated = vec![];
            assert!(!project(&mut repeated, program, "Genesis/99"));
            assert!(repeated.is_empty());
            if let Some((_, trigger)) = program.repeated_trigger() {
                assert!(seen.insert(trigger));
                assert!(project(&mut repeated, program, trigger));
                assert_eq!(mutations(repeated), expected, "{text}");
            }
        }
    }

    #[test]
    fn banishment_composes_pile_filter_and_demand_independently() {
        use PickCount::*;
        use PickFilter::*;
        use PileAccess::*;
        for (access, zone) in [(SearchSpellbook, R::Spellbook), (LookAtCollection, R::Collection)] {
            for (count, limit, optional) in [(UpTo(1), 1, true), (Required(4), 4, false)] {
                for eligible in [Beasts, AnyCard] {
                    let mut terms = Vec::new();
                    assert!(resolution(&mut terms, access.banish(count, eligible)));
                    let has = |op| terms.iter().any(|t| t.op == op);
                    assert!(has(Op::Hidden));
                    assert_eq!(has(Op::Read(R::Type, Present)), eligible == Beasts);
                    assert_eq!(has(Op::Rng), zone == R::Spellbook);
                    assert_eq!(has(Op::Write(R::DeckOrder, Reorder)), zone == R::Spellbook);
                    let transfer = terms.iter().find(|t| t.op == Op::Transfer(zone, R::Banished)).unwrap();
                    assert_eq!(transfer.quantity, Some(Bounds { min: 0, max: Some(limit) }));
                    assert_eq!(transfer.conditions.iter().any(|s| s == "may stop early"), optional);
                }
            }
        }
    }

    #[test]
    fn search_sources_control_visibility_shuffle_and_transfer_operands() {
        use SearchZone::*;
        let projected = |zones| {
            let mut terms = vec![];
            let rule = Search {
                zones, filter: Filter::SameName, summon: Placement::Here, bound_to_source: false,
            };
            assert!(resolution(&mut terms, Program::Find(rule)));
            terms
        };
        let public = projected(&[Cemetery]);
        assert!(public.iter().any(|t| t.op == Op::Transfer(R::Cemetery, R::Realm)));
        assert!(!public.iter().any(|t| matches!(t.op, Op::Hidden | Op::Rng |
            Op::Write(R::DeckOrder, _) | Op::Transfer(R::Spellbook | R::Hand, _))));
        let book = projected(&[TopThenShuffle(4)]);
        assert!(book.iter().any(|t| t.op == Op::Rng));
        assert!(book.iter().any(|t| t.op == Op::Hidden));
        assert!(book.iter().any(|t| t.op == Op::Read(R::Spellbook, Observe)
            && t.quantity == Some(Bounds { min: 0, max: Some(4) })));
        let hand = projected(&[Hand]);
        assert!(hand.iter().any(|t| t.op == Op::Transfer(R::Hand, R::Realm)));
        assert!(!hand.iter().any(|t| t.op == Op::Rng));
    }

    #[test]
    fn a_search_only_repeats_when_the_program_declares_it() {
        let plan = |also_on_death| Program::DeployAdjacent {
            top: 3,
            eligible: crate::declarations::resolutions::ordinary_named(&["Beetle"]),
            also_on_death,
        };
        let mut t = vec![];
        assert!(!project(&mut t, plan(false), "Deathrite/3"));
        assert!(project(&mut t, plan(true), "Genesis/0"));
        assert!(t.iter().all(|x| matches!(x.op, Op::Read(..) | Op::Hidden)));
        assert!(t.iter().any(|x| x.op == Op::Hidden
            && x.quantity
                == Some(Bounds {
                    min: 0,
                    max: Some(3)
                })));
        t.clear();
        assert!(project(&mut t, plan(true), "Genesis/2"));
        assert_eq!(t.len(), 2);
        assert_eq!(t[0].op, Op::Choice);
        assert_eq!(t[1].op, Op::Write(R::DeckOrder, Reorder));
        assert_eq!(t[1].quantity.unwrap().max, Some(3));
    }
}
