use super::*;
use zone_plan::ops::ZonePlan as Z;
use crate::catalog::flow::Step;

fn form(t: &mut Vec<Term>, from: R, guard: &str) {
    t.extend(
        [
            read(Controller, from, Present),
            read(Selected, R::Existence, Present),
            read(Selected, R::Control, Observe).when("unchanged"),
            read(Selected, R::Owner, Observe),
            read(Secondary, R::Type, Observe),
            choice(Controller).when("extra location if new footprint requires it"),
            write(Selected, R::Location, Replace).when("new footprint"),
            transfer(Controller, from, R::Realm, 1),
            transfer(Owner, R::Realm, R::Banished, 1).when("non-token original"),
            write(Selected, R::Owner, Replace).when("new form belongs to caster"),
            write(Selected, R::Form, Replace),
            emit(Selected, E::Transform),
        ]
        .map(|x| x.when(guard).branch(Branch::Success)),
    );
}
// Some operations choose one pile for the whole draw. A declared split
// permits any combination with the same total, including just one pile.
pub(super) fn choose_draw(t: &mut Vec<Term>, count: u8) {
    if count == 0 {
        return;
    }
    t.extend(pile_choice(count));
}

fn draw_terms(role: Role, count: u8, split: bool) -> [Term; 5] {
    let pile = |from, branch| {
        if split {
            Term::new(role, Op::Transfer(from, R::Hand)).range(0, Some(count.into()))
        } else {
            transfer(role, from, R::Hand, count.into()).branch(branch)
        }
    };
    [
        choice(role),
        pile(R::Spellbook, Branch::Always),
        pile(R::Atlas, Branch::Alternative),
        Term::new(role, Op::Hidden),
        emit(role, E::Draw).n(count),
    ]
}

pub(super) fn pile_choice(count: u8) -> [Term; 5] {
    draw_terms(Controller, count, false)
}

/// A declaration of several cards permits a split, including zero from
/// either pile. The draw event still carries the exact combined count.
pub(super) fn declared_for(role: Role, count: u8) -> [Term; 5] {
    draw_terms(role, count, count > 1)
}

pub(super) fn declared_draw(t: &mut Vec<Term>, count: u8) {
    if count > 0 {
        t.extend(declared_for(Controller, count));
    }
}

#[test]
fn declared_draw_bounds_each_pile_and_preserves_the_total() {
    for n in [0, 1, 3] {
        let mut t = vec![];
        declared_draw(&mut t, n);
        if n == 0 {
            assert!(t.is_empty());
            continue;
        }
        for pile in [R::Atlas, R::Spellbook] {
            let take = t.iter().find(|x| x.op == Op::Transfer(pile, R::Hand)).unwrap();
            assert_eq!(take.quantity, Some(Bounds { min: i32::from(n == 1), max: Some(n.into()) }));
        }
        let draw = t.iter().find(|x| x.op == Op::Emit(E::Draw)).unwrap();
        assert_eq!(draw.quantity, Some(Bounds { min: n.into(), max: Some(n.into()) }));
        t.clear();
        choose_draw(&mut t, n);
        let atlas = t.iter().find(|x| x.op == Op::Transfer(R::Atlas, R::Hand)).unwrap();
        assert_eq!(atlas.branch, Branch::Alternative);
        assert_eq!(atlas.quantity, Some(Bounds { min: n.into(), max: Some(n.into()) }));
    }
}
pub(super) fn apply(t: &mut Vec<Term>, key: &str, plan: Z) {
    match plan {
        Z::CollectionForm { water, form: target } => {
            t.extend([
                read(Controller, R::Threshold, AtLeast)
                    .n(water)
                    .when("Water"),
                read(Selected, R::Location, Observe).at(Scope::Here),
                choice(Controller),
            ]);
            form(t, R::Collection, &format!("minion here into {}", target.name()));
        }
        Z::MortalToEvilFromHand => {
            t.extend([
                choice(Controller),
                read(Selected, R::Type, Present)
                    .when("Mortal")
                    .at(Scope::Here),
                read(Selected, R::CastCost, Observe),
                read(Secondary, R::CastCost, Observe),
                write(Controller, R::Mana, Spend)
                    .range(0, None)
                    .when("pay positive cost difference"),
            ]);
            form(t, R::Hand, "Evil minion");
        }
        Z::BindUntilSpellcaster { on_entry } => {
            let victim = if on_entry {
                Source
            } else {
                select(t, Selected);
                super::spells::ward(t);
                t.push(
                    read(Selected, R::Type, Present)
                        .when("Evil minion")
                        .at(Scope::Nearby),
                );
                Selected
            };
            t.extend([
                write(victim, R::Disabled, Set).until(Lifetime::UntilReplaced),
                read(Secondary, R::Keyword, Present)
                    .at(Scope::Adjacent)
                    .when("Spellcaster"),
                read(Secondary, R::Tapped, Absent),
                choice(Any).branch(Branch::Optional),
                write(Secondary, R::Tapped, Set)
                    .when("pay release cost")
                    .branch(Branch::Delayed),
                write(victim, R::Disabled, Clear)
                    .when("release this binding only")
                    .branch(Branch::Delayed),
            ]);
        }
        Z::DrawDistinctEvilMinions { top, up_to } => match key {
            "Cast/0" => t.extend([
                read(Controller, R::Search, Observe),
                Term::new(Controller, Op::Hidden).n(top),
            ]),
            "Cast/1" => t.extend([
                read(Selected, R::Type, Present).when("different Evil minions"),
                choice(Controller),
                Term::new(Controller, Op::Reveal).range(0, Some(up_to.into())),
                emit(Controller, E::Reveal).range(0, Some(up_to.into())),
                Term::new(Controller, Op::Transfer(R::Spellbook, R::Hand))
                    .range(0, Some(up_to.into())),
                emit(Controller, E::Draw).range(0, Some(up_to.into())),
            ]),
            "Cast/2" => t.push(write(Controller, R::DeckOrder, Reorder).when("rest to bottom")),
            _ => panic!("unexpected distinct search clause {key}"),
        },
        Z::LinkContiguousSites { water } => {
            t.extend([
                choice(Controller),
                read(Location, R::Water, Observe),
                read(Location, R::Site, Present),
                write(Ally, R::Movement, Grant)
                    .until(Lifetime::Turn)
                    .when(if water {
                        "adjacent within selected water body"
                    } else {
                        "adjacent within selected land span"
                    }),
            ]);
        }
        Z::LinkTwoSites => match key {
            "Cast/0" => t.extend([
                choice(Controller).n(2),
                read(Location, R::Site, Present).when("distinct locations"),
            ]),
            "Cast/1" => t.push(
                write(Each, R::Movement, Grant)
                    .until(Lifetime::Turn)
                    .when("chosen sites treated as adjacent"),
            ),
            _ => panic!("unexpected movement link clause {key}"),
        },
        Z::RevealAndBanish { caster_chooses_if_evil } => match key {
            "Cast/0" => t.extend([
                read(Opponent, R::Hand, Observe),
                Term::new(Opponent, Op::Reveal),
                emit(Opponent, E::Reveal),
                choice(Opponent),
                committed_transfer(Opponent, R::Hand, R::Banished).when("nonempty hand"),
            ]),
            "Cast/1" if caster_chooses_if_evil => t.extend([
                read(Enemy, R::Type, Observe).when("Evil card or ally"),
                choice(Controller)
                    .branch(Branch::Alternative)
                    .when("may choose if Evil"),
            ]),
            _ => panic!("unexpected hand banishment clause {key}"),
        },
        Z::BanishNamedSpellFromOpponentZones => match key {
            "Cast/0" => t.push(choice(Controller).when("name a spell")),
            "Cast/1" => {
                t.extend([
                    read(Opponent, R::Search, Observe),
                    Term::new(Controller, Op::Hidden),
                ]);
                for z in [R::Hand, R::Spellbook, R::Cemetery] {
                    t.push(
                        Term::new(Opponent, Op::Transfer(z, R::Banished))
                            .range(0, None)
                            .when("all matching copies in searchable range"),
                    );
                }
            }
            "Cast/2" => {
                random_for(t, Opponent);
                t.push(write(Opponent, R::DeckOrder, Reorder));
            }
            _ => panic!("unexpected named banishment clause {key}"),
        },
        Z::DestroyChosenAlliedSitesAndContents => match key {
            "Cast/0" => t.extend([
                read(Location, R::Control, Present),
                choice(Controller).branch(Branch::PerItem),
            ]),
            "Cast/1" => {
                t.push(write(Location, R::Site, Replace).when("chosen allied sites to rubble"));
                super::spells::remove(
                    t,
                    Scope::AtDestination,
                    "chosen allied sites and contents",
                    R::Cemetery,
                );
            }
            _ => panic!("unexpected site destruction clause {key}"),
        },
        Z::Sequence { first, then } => match first.step(then, key) {
            Step::Zone(zone_plan::ops::ZoneAction::PullAdjacent(pull), _) => policies::pull(t, pull),
            Step::Zone(zone_plan::ops::ZoneAction::RecycleUniques, _) => {
                t.extend([
                    choice(Controller).branch(Branch::PerItem),
                    read(Selected, R::Type, Observe).when("Unique"),
                ]);
                for zone in [R::Atlas, R::Spellbook] {
                    t.push(
                        Term::new(Controller, Op::Transfer(R::Cemetery, zone))
                            .range(0, None)
                            .when("sites to Atlas, spells to Spellbook"),
                    );
                }
                random(t);
                t.push(write(Controller, R::DeckOrder, Reorder).when("shuffle affected decks"));
            },
            Step::Draw(count) => choose_draw(t, count),
            _ => unreachable!("non-draw operation in a draw sequence"),
        },
        Z::MayTransformFromTop { look } => match key {
            "Cast/0" => t.extend([read(Ally, R::Existence, Present), choice(Controller)]),
            "Cast/1" => {
                t.extend([
                    Term::new(Controller, Op::Hidden).range(0, Some(look.into())),
                    read(Controller, R::Spellbook, Observe).at(Scope::Top),
                    choice(Controller).branch(Branch::Optional),
                ]);
                form(
                    t,
                    R::Spellbook,
                    "chosen top minion, allied recipient still valid",
                );
            }
            "Cast/2" => {
                random(t);
                t.push(
                    write(Controller, R::DeckOrder, Reorder)
                        .when("unselected spells to bottom in random order"),
                );
            }
            _ => panic!("unexpected top transformation clause {key}"),
        },
        Z::DisableThenMayTransformAtStart { form: target } => {
            if key == "Cast/0" {
                select(t, Selected);
                super::spells::ward(t);
                t.extend([
                    write(Selected, R::Disabled, Set)
                        .at(Scope::Nearby)
                        .until(Lifetime::NextTurn),
                    write(Selected, R::Expiry, Set)
                        .when("remember unwarded, modifiable minion for next start"),
                ]);
            } else if key == "StartOfTurn/1" {
                t.extend([
                    Term::new(Controller, Op::Listen(E::Start)),
                    read(Selected, R::Expiry, Present),
                    choice(Controller).branch(Branch::Optional),
                ]);
                let start = t.len();
                form(
                    t,
                    R::Hand,
                    "Monster, previously marked minion still present",
                );
                form(
                    t,
                    R::Collection,
                    &format!("alternative {}, previously marked minion still present", target.name()),
                );
                for term in &mut t[start..] {
                    term.enclosing.push(term.branch);
                    term.branch = Branch::Delayed;
                }
            } else {
                panic!("unexpected delayed transformation clause {key}");
            }
        }
        Z::MatchSacrificesByType => {
            let (player, owned, guard) = match key {
                "Cast/0" => (Controller, Ally, "optional"),
                "Cast/1" => (Opponent, Enemy, "matching prior sacrifice when possible"),
                _ => panic!("unexpected reciprocal sacrifice clause {key}"),
            };
            for kind in ["minion", "artifact", "aura"] {
                t.extend(
                    [
                        read(owned, R::Control, Present),
                        read(owned, R::Type, Observe),
                        choice(player),
                        emit(owned, E::Sacrifice),
                        write(owned, R::Existence, Remove),
                        transfer(Owner, R::Realm, R::Cemetery, 1),
                    ]
                    .map(|x| x.when(kind).when(guard).branch(Branch::PerItem)),
                );
                if kind == "minion" {
                    t.push(emit(owned, E::Death).when(guard));
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use zone_plan::ops::{AdjacentPull, PullSite, PullSubject, ZoneAction, ZoneContinuation};
    const PULL: ZoneAction = ZoneAction::PullAdjacent(AdjacentPull {
        destination: PullSite::Water,
        subject: PullSubject::AbovegroundUnit,
    });

    fn terms(plan: Z, ordinal: u8) -> Vec<Term> {
        let mut t = vec![];
        apply(&mut t, &format!("Cast/{ordinal}"), plan);
        t
    }

    #[test]
    fn a_standalone_pull_has_one_occurrence_and_no_draw() {
        let plan = Z::Sequence { first: PULL, then: None };
        assert_eq!(plan.keys(), &["Cast/0"]);
        let first = terms(plan, 0);
        assert!(first.iter().any(|t| t.op == Op::ForceStep));
        assert!(!first.iter().any(|t| t.op == Op::Emit(E::Draw)));
    }

    #[test]
    fn draw_continuation_is_private_only_after_the_first_action() {
        for action in [PULL, ZoneAction::RecycleUniques] {
            let plan = Z::Sequence { first: action, then: Some(ZoneContinuation::Draw) };
            let first = terms(plan, 0);
            let draw = terms(plan, 1);
            assert!(first.iter().any(|x| x.op == Op::ForceStep) == (action == PULL));
            assert!(!first.iter().any(|x| matches!(x.op, Op::Hidden | Op::Transfer(_, R::Hand) | Op::Emit(E::Draw))));
            assert_eq!(draw.iter().filter(|x| x.op == Op::Hidden).count(), 1);
            assert_eq!(draw.iter().filter(|x| x.op == Op::Emit(E::Draw)).count(), 1);
            assert!(!draw.iter().any(|x| matches!(x.op, Op::ForceStep | Op::Write(..) | Op::Rng)));
        }
    }

    #[test]
    fn choosing_does_not_also_commit_the_result() {
        for plan in [Z::LinkTwoSites, Z::DestroyChosenAlliedSitesAndContents,
                     Z::BanishNamedSpellFromOpponentZones, Z::MayTransformFromTop { look: 3 }] {
            let pick = terms(plan, 0);
            assert!(pick.iter().any(|x| x.op == Op::Choice));
            assert!(!pick.iter().any(|x| matches!(x.op, Op::Transfer(..) | Op::Write(..) | Op::Rng)));
            let effect = terms(plan, 1);
            assert!(effect.iter().any(|x| matches!(x.op, Op::Transfer(..) | Op::Write(..))));
            assert!(!effect.iter().any(|x| x.op == Op::Write(R::DeckOrder, Reorder)));
        }
        for (plan, shuffler) in [(Z::BanishNamedSpellFromOpponentZones, Opponent),
                                (Z::MayTransformFromTop { look: 3 }, Controller)] {
            let shuffle = terms(plan, 2);
            assert!(shuffle.iter().all(|x| x.role == shuffler));
            assert_eq!(shuffle.iter().filter(|x| x.op == Op::Write(R::DeckOrder, Reorder)).count(), 1);
        }
        for (ordinal, role) in [(0, Controller), (1, Opponent)] {
            let stage = terms(Z::MatchSacrificesByType, ordinal);
            let choosers: Vec<_> = stage.iter().filter(|x| x.op == Op::Choice).map(|x| x.role).collect();
            assert_eq!(choosers, [role; 3]);
        }
    }

    #[test]
    #[should_panic(expected = "unexpected zone sequence clause Cast/2")]
    fn unbound_draw_clause_fails_closed() {
        terms(Z::Sequence { first: PULL, then: Some(ZoneContinuation::Draw) }, 2);
    }

    #[test]
    fn later_form_never_grants_control() {
        let mut t = vec![];
        apply(&mut t, "StartOfTurn/1", Z::DisableThenMayTransformAtStart { form: crate::catalog::OutputCard::HorribleHybrids });
        assert!(t.iter().any(|x| x.op == Op::Read(R::Control, Observe)));
        assert!(t.iter().any(|x| x.op == Op::Write(R::Owner, Replace)));
        assert!(!t.iter().any(|x| matches!(x.op, Op::Write(R::Control, _))));
    }
}
