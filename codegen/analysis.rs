//! Offline occurrence analysis. Only the compiler sees these indexes.
use crate::{Card, catalog, domain::*, effects::ProgramEvidence};
mod query;
pub(crate) use query::Query;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::Path,
};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, Eq, PartialEq)]
enum Route {
    Native,
    Program,
    Inert,
    Characteristics,
}

use crate::domain::EffectSummary as Effects;

fn summarize(a: &Ability, route: Route) -> Effects {
    use Resource as R;
    let active = matches!(route, Route::Native | Route::Program);
    assert_eq!(
        active,
        matches!(a.coverage, Coverage::Exact | Coverage::Conservative),
        "unresolved {}#{} ({:?})",
        a.card,
        a.key,
        a.coverage
    );
    if !active {
        assert!(a.terms.is_empty());
        return Effects::default();
    }
    assert!(
        !matches!(a.binding.as_str(), "" | "-" | "missing"),
        "missing binding {}#{}",
        a.card,
        a.key
    );
    let mut body = false;
    for t in &a.terms {
        assert!(
            t.mode != Mode::Unknown && t.duration != Lifetime::Unknown && t.op != Op::Unknown,
            "unknown effect {}#{}",
            a.card,
            a.key
        );
        if !matches!(t.op, Op::Listen(_))
            && !(a.key.starts_with("Cast/")
                && matches!(t.op, Op::Read(R::Threshold | R::Mana, Need::AtLeast)))
        {
            body = true
        }
        if let Some(link) = &t.application {
            match (link, t.op) {
                (Application::Begin, Op::Write(..)) => {}
                (Application::RequireSame { .. }, Op::Read(..)) => {}
                _ => panic!("invalid application link {}#{}", a.card, a.key),
            }
        }
    }
    assert!(body, "listener or payment only {}#{}", a.card, a.key);
    a.effect_summary()
}

#[derive(Serialize, Deserialize)]
struct Occurrence {
    route: Route,
    effects: Effects,
    ability: Ability,
}

#[derive(Default, Serialize)]
pub(crate) struct Report {
    version: u8,
    occurrences: BTreeMap<String, Occurrence>,
    writers: BTreeMap<Resource, Vec<String>>,
    invalidated_by: BTreeMap<Resource, Vec<String>>,
    emitters: BTreeMap<Event, Vec<String>>,
    listeners: BTreeMap<Event, Vec<String>>,
}

// The supported application protocol is cast -> successful scheduling ->
// next start -> optional consumption. Reject unknown paths until modelled.
fn scheduled_application(
    from: &Ability,
    to: &Ability,
    position: usize,
    resource: Resource,
) -> bool {
    let read = &to.terms[position];
    let same = |t: &Term| t.role == read.role && t.scope == read.scope && t.enclosing.is_empty();
    let mut origins = from.terms.iter().enumerate().filter(|(_, t)| {
        t.role == read.role
            && t.application == Some(Application::Begin)
            && matches!(t.op, Op::Write(r, _) if r == resource)
    });
    let Some((index, begin)) = origins.next() else {
        return false;
    };
    origins.next().is_none()
        && same(begin)
        && same(read)
        && begin.op == Op::Write(resource, Change::Set)
        && begin.duration == Lifetime::Delayed
        && begin.branch == Branch::Always
        && read.op == Op::Read(resource, Need::Present)
        && read.branch == Branch::Always
        && from.terms[..index]
            .iter()
            .any(|t| t.op == Op::Listen(Event::Cast))
        && from.terms[index + 1..].iter().any(|t| {
            same(t)
                && t.op == Op::Write(Resource::Activation, Change::Set)
                && t.duration == Lifetime::NextTurn
                && t.branch == Branch::Success
        })
        && to.terms[..position]
            .iter()
            .any(|t| t.op == Op::Listen(Event::Start))
        && to.terms[position + 1..].iter().any(|t| {
            same(t) && t.op == Op::Write(resource, Change::Clear) && t.branch == Branch::Optional
        })
}

impl Report {
    fn validate_links(&self) {
        for (key, row) in &self.occurrences {
            for (position, term) in row.ability.terms.iter().enumerate() {
                let Some(Application::RequireSame { origin }) = &term.application else {
                    continue;
                };
                let Op::Read(r, _) = term.op else {
                    unreachable!()
                };
                let source = format!("{}#{origin}", row.ability.card);
                assert!(
                    source != *key
                        && self.occurrences.get(&source).is_some_and(|from| {
                            scheduled_application(&from.ability, &row.ability, position, r)
                        }),
                    "invalid application origin {source} for {key}"
                );
            }
        }
    }

    fn insert(&mut self, ability: Ability, route: Route) {
        let key = format!("{}#{}", ability.card, ability.key);
        let effects = summarize(&ability, route);
        for r in &effects.writes {
            self.writers.entry(*r).or_default().push(key.clone());
        }
        for r in &effects.depends_on {
            self.invalidated_by.entry(*r).or_default().push(key.clone());
        }
        for e in &effects.emits {
            self.emitters.entry(*e).or_default().push(key.clone());
        }
        for e in &effects.listens {
            self.listeners.entry(*e).or_default().push(key.clone());
        }
        assert!(
            self.occurrences
                .insert(
                    key.clone(),
                    Occurrence {
                        route,
                        effects,
                        ability
                    }
                )
                .is_none(),
            "duplicate {key}"
        );
    }
}

fn select<'a>(text: &'a str, selector: &'a str) -> &'a str {
    if selector == "TEXT" {
        text
    } else if let Some(n) = selector.strip_prefix("LINE_") {
        text.lines().nth(n.parse::<usize>().unwrap() - 1).unwrap()
    } else if let Some(s) = selector.strip_prefix('=') {
        s
    } else {
        let (start, end) = selector
            .split_once("..")
            .expect("invalid occurrence selector");
        &text[start.parse::<usize>().unwrap()..end.parse::<usize>().unwrap()]
    }
}

fn unquote(s: &str) -> String {
    s.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .map_or_else(|| s.to_owned(), |s| s.replace("\"\"", "\""))
}

pub(crate) fn compile(
    root: &Path,
    cards: &[Card],
    slots: &[catalog::Slots],
    ev: &[ProgramEvidence],
    app: Option<&Path>,
) -> Report {
    let printed: BTreeMap<_, _> = cards
        .iter()
        .map(|c| (c.name.as_str(), c.text.as_str()))
        .collect();
    let fragments = fs::read_to_string(root.join("spec/occurrences.tsv")).unwrap();
    let mut selectors = BTreeMap::new();
    for line in fragments.lines().skip(1) {
        let r: Vec<_> = line.split('\t').collect();
        assert_eq!(r.len(), 5);
        assert!(
            selectors.insert((r[0], r[1], r[2]), (r[3], r[4])).is_none(),
            "duplicate selector {line}"
        );
    }
    let external = app.map(|p| fs::read_to_string(p.join("reports/ecs/clauses.tsv")).unwrap());
    let mut reference: BTreeMap<_, _> = external
        .iter()
        .flat_map(|s| catalog::app_clauses(s))
        .map(|c| ((c.card, c.hook, c.ordinal), c))
        .collect();
    // Different consumers may implement separate parts of the same printed line.
    // Multiple regression tests for one consumer belong to a single occurrence.
    let mut instructions = BTreeMap::new();
    let mut routes = BTreeMap::new();
    let mut sources = BTreeMap::new();
    let spec = fs::read_to_string(root.join("spec/clauses.tsv")).unwrap();
    let mut ledger = Vec::new();
    for line in spec.lines().skip(1) {
        let r: Vec<_> = line.split('\t').collect();
        let (card, hook, ordinal) = (r[0], r[1], r[2]);
        let key = format!("{card}#{hook}/{ordinal}");
        let (checkpoint, selector) = selectors
            .remove(&(card, hook, ordinal))
            .unwrap_or_else(|| panic!("missing selector {key}"));
        let clause = select(printed[card], selector);
        let instruction = (card, hook, selector, checkpoint, r[3], r[4], r[6]);
        if let Some(first) = instructions.insert(instruction, ordinal) {
            panic!("duplicate instruction {key} already tracked as {hook}/{first}");
        }
        let route = match r[3] {
            "Native" => Route::Native,
            "Program" => Route::Program,
            "Inert" => Route::Inert,
            _ => panic!("unresolved route {key}"),
        };
        if route != Route::Inert {
            assert!(
                !matches!(r[4], "" | "-") && !matches!(r[6], "" | "-"),
                "missing consumer {key}"
            );
        }
        if route == Route::Native {
            let src = sources
                .entry(r[4])
                .or_insert_with(|| fs::read_to_string(root.join(r[4])).unwrap());
            assert!(
                src.contains(&unquote(r[6])),
                "missing native consumer for {key} in {}",
                r[4]
            );
        }
        if external.is_some() {
            let other = reference
                .remove(&(card, hook, ordinal))
                .unwrap_or_else(|| panic!("missing application occurrence {key}"));
            assert_eq!(
                (clause, checkpoint, r[3], r[6]),
                (other.clause, other.checkpoint, other.route, other.handler),
                "occurrence drift {key}"
            );
        }
        assert!(routes.insert(key, route).is_none());
        ledger.push(catalog::Clause {
            card,
            hook,
            ordinal,
            clause,
            checkpoint,
            route: r[3],
            source: r[4],
            handler: r[6],
            scenarios: r[9],
            rulings: r[7],
            policy: "",
        });
    }
    assert!(
        selectors.is_empty() && reference.is_empty(),
        "unused occurrence selectors"
    );
    let (_, rows, _) = catalog::project(cards, slots, ledger, &[], ev);
    let mut report = Report {
        version: 1,
        ..Report::default()
    };
    for mut row in rows {
        if let Some((file, handler)) = row.consumer.split_once('#') {
            row.consumer = format!("{file}#{}", unquote(handler));
        }
        let route = if row.key == "-" {
            Route::Characteristics
        } else {
            routes
                .remove(&format!("{}#{}", row.card, row.key))
                .expect("unknown occurrence")
        };
        report.insert(row, route);
    }
    assert!(routes.is_empty(), "unprojected occurrences");
    report.validate_links();
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    pub(super) fn ability(op: Op) -> Ability {
        Ability {
            card: "Synthetic".into(),
            kind: "Magic".into(),
            printed_cost: None,
            thresholds: [0; 4],
            key: "Cast/0".into(),
            binding: "test".into(),
            program: "test".into(),
            printed_keywords: 0,
            consumer: "test".into(),
            checkpoint: "test".into(),
            tests: String::new(),
            coverage: Coverage::Conservative,
            terms: vec![Term::new(Role::Selected, op)],
        }
    }

    #[test]
    #[should_panic(expected = "invalid application origin")]
    fn a_flag_read_cannot_stand_in_for_an_application() {
        let mut report = Report::default();
        let mut wake = ability(Op::Read(Resource::Disabled, Need::Present));
        wake.key = "StartOfTurn/1".into();
        wake.terms[0].application = Some(Application::RequireSame {
            origin: "Cast/0".into(),
        });
        report.insert(
            ability(Op::Write(Resource::Disabled, Change::Set)),
            Route::Native,
        );
        report.insert(wake, Route::Native);
        report.validate_links();
    }

    #[test]
    fn forced_step_bypasses_voluntary_movement() {
        let mut a = ability(Op::ForceStep);
        a.terms = forced_step(Role::Selected).to_vec();
        let f = summarize(&a, Route::Native);
        assert!(f.forced_step && f.writes.contains(&Resource::Location));
        assert!(!f.reads.contains(&Resource::SelfMovement));
    }

    #[test]
    fn arithmetic_reads_prior_values_but_layer_contributions_do_not() {
        for change in [Change::Spend, Change::Add, Change::Multiply, Change::Set] {
            let mut a = ability(Op::Write(Resource::Power, change));
            for duration in [
                Lifetime::Instant,
                Lifetime::Continuous,
                Lifetime::SourcePresent,
            ] {
                a.terms[0].duration = duration;
                let f = summarize(&a, Route::Native);
                assert!(f.writes.contains(&Resource::Power));
                assert_eq!(
                    f.reads.contains(&Resource::Power),
                    change == Change::Spend
                        || (duration == Lifetime::Instant && change != Change::Set)
                );
            }
        }
    }

    #[test]
    fn transfer_reads_source_and_mutates_both_zones() {
        use Resource::*;
        let f = summarize(&ability(Op::Transfer(Spellbook, Hand)), Route::Program);
        assert_eq!(f.reads, BTreeSet::from([Spellbook]));
        assert_eq!(f.writes, BTreeSet::from([Spellbook, Hand]));
        assert!(f.depends_on.is_empty());
    }

    #[test]
    fn unknown_or_empty_native_bodies_are_not_complete() {
        for op in [
            Op::Unknown,
            Op::Listen(Event::Cast),
            Op::Read(Resource::Mana, Need::AtLeast),
        ] {
            assert!(std::panic::catch_unwind(|| summarize(&ability(op), Route::Native)).is_err());
        }
        let mut a = ability(Op::Choice);
        a.coverage = Coverage::Partial;
        assert!(std::panic::catch_unwind(|| summarize(&a, Route::Native)).is_err());
    }

    #[test]
    fn persistent_scope_and_source_create_separate_dependencies() {
        let mut a = ability(Op::Write(Resource::Power, Change::Add));
        a.terms[0].scope = Scope::Here;
        assert!(summarize(&a, Route::Native).depends_on.is_empty());
        a.terms[0].duration = Lifetime::SourcePresent;
        assert_eq!(
            summarize(&a, Route::Native).depends_on,
            BTreeSet::from([Resource::Existence, Resource::Location])
        );
    }

    #[test]
    fn catalogue_projects_actual_consumers_and_movement_dependencies() {
        let mut cards = crate::catalogue();
        crate::declarations::apply_printing_corrections(&mut cards);
        let ids = cards
            .iter()
            .enumerate()
            .map(|(id, c)| (c.name.as_str(), id))
            .collect();
        let slots = catalog::bind_cards(&cards);
        let (_, _, ev) = crate::effects::emit_with_evidence(&cards, &ids, &slots);
        let report = compile(
            Path::new(env!("CARGO_MANIFEST_DIR")),
            &cards,
            &slots,
            &ev,
            None,
        );
        for key in ["Lavamancer#Activate/0", "Persecutor#Activated/0", "Witch#Activated/0"] {
            let terms = &report.occurrences[key].ability.terms;
            assert!(terms.iter().any(|term| {
                term.role == Role::Source
                    && term.op == Op::Write(Resource::Cargo, Change::Prevent)
                    && term.duration == Lifetime::Turn
            }), "missing Drop restriction for {key}");
            assert!(!terms.iter().any(|term| {
                term.role == Role::Source && term.op == Op::Write(Resource::Stealth, Change::Clear)
            }), "an Avatar cannot gain Stealth: {key}");
        }
        for (name, resource, role, change) in [
            ("Sugarplum Pixies", Resource::Tapped, Role::Ally, Change::Clear),
            ("Questing Beast", Resource::Location, Role::Source, Change::Replace),
            ("Vatn Draconis", Resource::Region, Role::Each, Change::Replace),
            ("Quarrelsome Kobolds", Resource::Ward, Role::Selected, Change::Clear),
        ] {
            let key = format!("{name}#EndOfTurn/0");
            let terms = &report.occurrences[&key].ability.terms;
            assert!(terms.iter().any(|term| term.role == Role::Controller && term.op == Op::Choice), "{key}");
            assert!(terms.iter().any(|term| term.role == role && term.op == Op::Write(resource, change)), "{key}");
        }
        let swap = &report.occurrences["Mover of Mountains#Activated/0"].ability.terms;
        assert!(swap.iter().any(|term| {
            term.role == Role::Location
                && term.op == Op::Read(Resource::Site, Need::Present)
                && term.scope == Scope::Nearby
                && term.conditions == ["empty movable sites"]
        }), "empty Rubble is a legal site to swap");
        let writer = "Dodge Roll#AttackResponse/1";
        let field = "Permafrost#Static/0";
        assert!(
            report.writers[&Resource::Location]
                .iter()
                .any(|k| k == writer)
        );
        assert!(
            report.invalidated_by[&Resource::Location]
                .iter()
                .any(|k| k == field)
        );
        assert!(report.emitters[&Event::Move].iter().any(|k| k == writer));
        assert!(report.listeners[&Event::Move].iter().any(|k| k == field));
        let scout = &report.occurrences["Swiven Scout#Static/0"];
        assert!(scout.effects.reveal && scout.effects.depends_on.contains(&Resource::Hand));
        assert!(!scout.effects.listens.contains(&Event::Start));
        let wake = &report.occurrences["Dream-Quest#StartOfTurn/1"];
        let cast = &report.occurrences["Dream-Quest#Cast/0"].ability;
        let check = |a: &Ability, b: &Ability| {
            let pos = b
                .terms
                .iter()
                .position(|t| t.application.is_some())
                .unwrap();
            scheduled_application(a, b, pos, Resource::Disabled)
        };
        assert!(check(cast, &wake.ability));
        let mut expired = cast.clone();
        expired
            .terms
            .iter_mut()
            .find(|t| t.application.is_some())
            .unwrap()
            .duration = Lifetime::Turn;
        assert!(!check(&expired, &wake.ability));
        let mut unscheduled = cast.clone();
        unscheduled
            .terms
            .retain(|t| t.duration != Lifetime::NextTurn);
        assert!(!check(&unscheduled, &wake.ability));
        let mut other = wake.ability.clone();
        other
            .terms
            .iter_mut()
            .find(|t| t.application.is_some())
            .unwrap()
            .branch = Branch::Alternative;
        assert!(!check(cast, &other));
        let mut early = wake.ability.clone();
        early.terms.reverse();
        assert!(!check(cast, &early));
        assert!(wake.effects.depends_on.contains(&Resource::Disabled));
        assert!(wake.effects.depends_on.contains(&Resource::Existence));
        assert!(
            wake.effects.choice
                && wake.effects.hidden
                && wake.effects.reads.contains(&Resource::Disabled)
        );
    }
}

#[cfg(test)]
mod interactions;
