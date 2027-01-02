//! Offline occurrence analysis. Only the compiler sees these indexes.
use crate::{Card, catalog, domain::*, effects::ProgramEvidence};
#[path = "cycles.rs"]
mod cycles;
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
    for t in &a.terms {
        assert!(
            t.mode != Mode::Unknown && t.duration != Lifetime::Unknown && t.op != Op::Unknown,
            "unknown effect {}#{}",
            a.card,
            a.key
        );
        assert!(t.valid_boundary(), "invalid exact operation on {}#{}", a.card, a.key);
        assert!(t.valid_input(), "invalid input scope or timing on {}#{}", a.card, a.key);
        if let Some(link) = &t.application {
            match (link, t.op) {
                (Application::Begin, Op::Write(..)) => {}
                (Application::RequireSame { .. }, Op::Read(..)) => {}
                _ => panic!("invalid application link {}#{}", a.card, a.key),
            }
        }
    }
    assert!(a.has_effect_body(), "listener or payment only {}#{}", a.card, a.key);
    a.effect_summary()
}

#[derive(Serialize, Deserialize)]
struct Occurrence {
    route: Route,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    does: Vec<Act>,
    effects: Effects,
    ability: Ability,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    paths: Vec<crate::paths::Path>,
}

#[derive(Default, Serialize)]
pub(crate) struct Report {
    #[serde(skip)]
    instructions: Vec<(String, String)>,
    #[serde(skip)]
    binding_audit: String,
    #[serde(skip)]
    plans: BTreeMap<String, catalog::rule::Plan>,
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
        use catalog::flow::Outcome;
        for (id, plan) in &self.plans {
            let Some(flow) = &plan.flow else { continue };
            let row = &self.occurrences[id];
            assert!(flow.inspected_at.is_none() || flow.private_to.is_some(),
                "private window without a viewer on {id}");
            if let Some(viewer) = flow.private_to {
                let origin = match flow.inspected_at {
                    // Selecting from a captured window is not a second look.
                    Some(key) => {
                        let from = format!("{}#{key}", row.ability.card);
                        let prior = self.plans[&from].flow.as_ref().expect("missing inspection");
                        assert!(prior.private_to == Some(viewer) && prior.inspected_at.is_none(),
                            "private window from {from} has another viewer or origin on {id}");
                        assert!(prior.paths.iter().any(|p| {
                            matches!(p.outcome, Outcome::Continue(next) if next == row.ability.key)
                        }), "private window from {from} does not reach {id}");
                        &self.occurrences[&from]
                    }
                    None => row,
                };
                assert!(origin.ability.terms.iter().any(|t| t.op == Op::Hidden && t.role == viewer),
                    "unauthorized private read by {viewer:?} on {id}");
            }
            let mut guards = std::collections::BTreeSet::new();
            for path in &flow.paths {
                assert!(guards.insert(path.when), "duplicate guard {:?} on {id}", path.when);
                let key = match path.outcome {
                    Outcome::Schedule(key) | Outcome::Continue(key) => key,
                    Outcome::Cancel | Outcome::Finish | Outcome::Unavailable => continue,
                };
                let next = format!("{}#{key}", row.ability.card);
                let to = self.occurrences.get(&next)
                    .unwrap_or_else(|| panic!("dangling continuation from {id} to {next}"));
                assert!(id != &next && row.ability.program == to.ability.program,
                    "invalid continuation from {id} to {next}");
                let current = plan.execution.as_ref().expect("missing source execution");
                let following = self.plans[&next].execution.as_ref().expect("missing continuation execution");
                let forward = match path.outcome {
                    Outcome::Continue(_) => current.hooks == following.hooks
                        && current.slot == following.slot
                        && current.operations.last().zip(following.operations.first())
                            .is_some_and(|(a, b)| a.0 < b.0),
                    Outcome::Schedule(_) => current.hooks != following.hooks,
                    _ => unreachable!(),
                };
                assert!(forward, "invalid execution order from {id} to {next}");
            }
        }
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

    fn insert(&mut self, mut ability: Ability, route: Route) {
        ability.terms.iter_mut().for_each(place_in_layer);
        let key = format!("{}#{}", ability.card, ability.key);
        let effects = summarize(&ability, route);
        let paths = self.plans.get(&key)
            .and_then(|plan| plan.flow.as_ref())
            .map(|flow| flow.paths.iter().copied().map(crate::paths::Path::into_owned).collect())
            .unwrap_or_default();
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
                        does: ability.does(),
                        effects,
                        paths,
                        ability
                    }
                )
                .is_none(),
            "duplicate {key}"
        );
    }
}

pub(crate) fn select<'a>(text: &'a str, selector: &'a str) -> &'a str {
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

pub(crate) fn unquote(s: &str) -> String {
    s.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .map_or_else(|| s.to_owned(), |s| s.replace("\"\"", "\""))
}

pub(crate) fn compile(
    root: &Path,
    cards: &[Card],
    slots: &[catalog::Slots],
    ev: &[ProgramEvidence],
    app: Option<&str>,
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
    let mut reference: BTreeMap<_, _> = app
        .into_iter()
        .flat_map(catalog::app_clauses)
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
        if app.is_some() {
            let other = reference
                .remove(&(card, hook, ordinal))
                .unwrap_or_else(|| panic!("missing application occurrence {key}"));
            assert_eq!(
                (clause, checkpoint, r[3]),
                (other.clause, other.checkpoint, other.route),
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
    // Keep ledger order and the exact selected fragment, including repeated instructions.
    let instructions: Vec<_> = ledger.iter().map(|row| (
        format!("{}#{}/{}", row.card, row.hook, row.ordinal),
        unquote(row.clause),
    )).collect();
    let catalog::Projection { rows, audit: binding_audit, plans, .. } = catalog::project(cards, slots, ledger, &[], ev);
    crate::dsl::cards::check_bindings(&rows, cards, slots, &instructions);
    let mut report = Report {
        instructions,
        binding_audit,
        plans,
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
    report.audit_custom();
    report
}

#[cfg(test)]
fn catalogue_report() -> (Vec<Card>, Report) {
    let mut cards = crate::catalogue();
    crate::declarations::apply_printing_corrections(&mut cards);
    let (slots, evidence) = crate::audit::bound_evidence(&cards);
    let report = compile(Path::new(env!("CARGO_MANIFEST_DIR")), &cards, &slots, &evidence, None);
    (cards, report)
}

/// An ongoing change to a unit that names no layer belongs to the usual one for
/// its value. Without a layer, the review of effect order would not see it.
fn place_in_layer(term: &mut Term) {
    let Op::Write(resource, change) = term.op else { return };
    if term.layer.is_some() || !matches!(term.duration, Lifetime::Continuous | Lifetime::SourcePresent) { return; }
    term.layer = match (resource, change) {
        (Resource::Disabled, _) | (Resource::Abilities, Change::Clear | Change::Remove | Change::Prevent) => Some(Layer::Restriction),
        (Resource::Type | Resource::Form | Resource::Abilities, _) => Some(Layer::Ability),
        (Resource::Control, _) => Some(Layer::Control),
        (Resource::Power, _) => Some(Layer::Power),
        _ => None,
    };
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
    fn ongoing_changes_to_a_unit_always_have_a_layer() {
        let terms = |duration| {
            [Resource::Type, Resource::Disabled, Resource::Control, Resource::Power].map(|resource| {
                let mut term = write(Role::Source, resource, Change::Set).until(duration);
                place_in_layer(&mut term);
                term.layer
            })
        };
        assert_eq!(terms(Lifetime::Continuous),
            [Some(Layer::Ability), Some(Layer::Restriction), Some(Layer::Control), Some(Layer::Power)]);
        assert_eq!(terms(Lifetime::Instant), [None; 4]);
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

    fn assert_program_explanations(explain: impl Fn(&str) -> serde_json::Value) {
        use serde_json::json;
        let flanking = explain("Flanking Maneuver");
        let ops = flanking["executions"][0]["operations"].as_array().unwrap();
        assert_eq!(ops.len(), 5);
        assert!(ops[..4].iter().all(|op| op["keys"] == json!(["Cast/0"])));
        assert_eq!(ops[4], json!({"index": 4, "operand": "Draw(1)", "keys": ["Cast/1"]}));

        let sphinx = explain("Riddle Sphinx");
        assert_eq!(sphinx["executions"][0]["operations"], json!([
            {"index": 0, "operand": "MayBottom", "keys": ["Genesis/0"]},
            {"index": 1, "operand": "OpponentMayExchange", "keys": ["Genesis/0"]},
            {"index": 2, "operand": "Draw(1)", "keys": ["Genesis/0"]},
        ]));
        for (name, hooks) in [
            ("Rat King", [
                ("Genesis", json!(["Genesis/0", "Genesis/1", "Genesis/2"])),
                ("Deathrite", json!(["Deathrite/3"])),
            ]),
            ("Monastery Gargoyle", [
                ("StartOfTurn", json!(["Triggered/0", "Triggered/1"])),
                ("EndOfTurn", json!(["Triggered/0", "Triggered/1"])),
            ]),
        ] {
            let card = explain(name);
            let groups = card["executions"].as_array().unwrap();
            assert_eq!(groups.len(), hooks.len());
            for (hook, keys) in hooks {
                let group = groups.iter().find(|g| g["hook"] == hook).unwrap();
                assert_eq!(group["operations"].as_array().unwrap().len(), 1);
                assert_eq!(group["operations"][0]["keys"], keys);
            }
        }
    }

    #[test]
    fn printed_cast_requirements_do_not_feed_granted_effects() {
        let (_, report) = catalogue_report();
        let mut checked = 0;
        for (id, plan) in &report.plans {
            if !matches!(plan.rule, catalog::rule::Rule::Cast) {
                continue;
            }
            let a = &report.occurrences[id].ability;
            let quote = |r| a.terms.iter().filter(move |t| {
                t.op == Op::Read(r, Need::AtLeast) && t.local_read
                    && t.read_at == Some(ReadAt::BeforePayment)
            }).count();
            assert_eq!(quote(Resource::Mana), usize::from(a.printed_cost.is_some()), "{id}");
            assert_eq!(quote(Resource::Threshold), a.thresholds.iter().filter(|&&n| n != 0).count(), "{id}");
            let requirements = a.terms.iter().filter(|t| {
                t.op == Op::Read(Resource::CastThreshold, Need::Observe)
                    && t.local_read && t.read_at == Some(ReadAt::BeforePayment)
            }).count();
            assert_eq!(requirements, usize::from(a.thresholds != [0; 4]), "{id}");
            assert!(a.layer_dependencies().all(|d| !a.terms[d.input].local_read), "{id}");
            checked += 1;
        }
        assert!(checked > 0);
    }

    /// Codex, Target: a choice is a target only if the card says so.
    #[test]
    fn only_a_clause_that_says_target_can_be_stopped_by_ward() {
        let (_, report) = catalogue_report();
        let mut checked = 0;
        for (id, clause) in &report.instructions {
            let targets = report.occurrences[id].ability.terms.iter().any(|t| {
                t.op == Op::Read(Resource::Targetable, Need::Present)
                    || t.op == Op::Write(Resource::Ward, Change::Clear) && t.branch == Branch::Alternative
            });
            if targets {
                assert!(clause.to_lowercase().contains("target"), "{id} chooses without targeting: {clause}");
                checked += 1;
            }
        }
        assert!(checked > 0);
    }

    #[test]
    fn catalogue_projects_actual_consumers_and_movement_dependencies() {
        let (cards, report) = catalogue_report();
        #[cfg(feature = "analysis")]
        {
            let bytes = serde_json::to_vec(&report).unwrap();
            let api = sorcery_engine::analysis::Analysis::from_slice(&bytes).unwrap();
            assert_eq!(api.occurrences().len(), report.occurrences.len());
            for (id, row) in api.occurrences() {
                assert_eq!(serde_json::to_value(&row.paths).unwrap(),
                    serde_json::to_value(&report.occurrences[id].paths).unwrap(), "{id}");
                assert_eq!(serde_json::to_value(row.ability.does()).unwrap(),
                    serde_json::to_value(&report.occurrences[id].does).unwrap(), "{id}");
            }
            assert!(api.occurrences().values().any(|row| !row.paths.is_empty()));
            assert_eq!(
                serde_json::to_value(api.layer_cycles()).unwrap(),
                serde_json::to_value(report.layer_cycles()).unwrap()
            );
            let card = cards.iter().find(|c| c.name == "Riptide").unwrap();
            assert_eq!(
                serde_json::to_value(api.impact("Riptide")).unwrap(),
                report.impact(card, None)
            );
        }
        let explain = |name: &str| report.explain(cards.iter().find(|c| c.name == name).unwrap());
        let inventory = report.inventory(&cards);
        assert_eq!(inventory.len(), cards.len());
        for card in &cards {
            let row = &inventory[card.name.as_str()];
            assert_eq!(row["kind"], card.kind);
            let tags = row["declarations"].as_array().unwrap();
            let has_rules = tags.iter().any(|tag| tag["tag"] != "printing");
            assert_eq!(row["mode"] == "body", has_rules, "{}", card.name);
            for tag in tags {
                for field in ["tag", "selector", "owner", "table", "rust_type"] {
                    assert!(!tag[field].as_str().unwrap().is_empty(), "{} {field}", card.name);
                }
            }
        }
        assert_eq!(inventory["Amazon Warriors"]["mode"], "vanilla");
        assert_eq!(inventory["Apprentice Wizard"]["mode"], "from_text");
        assert_eq!(inventory["Blacksmith Family"]["mode"], "intrinsic");
        assert_eq!(inventory["Pit Vipers"]["mode"], "keywords");
        assert_eq!(inventory["Pit Vipers"]["keywords"], serde_json::json!(["Burrowing", "Lethal"]));
        assert_eq!(inventory["Magic Missiles"]["shared_from"], "Firebolts");
        assert_eq!(inventory["Spike Trap"]["disguise"], "Valley");
        assert!(inventory["Valley"]["disguise"].is_null());
        assert_eq!(inventory["Skeleton"]["token"], true);
        assert_eq!(inventory["Spike Trap"]["token"], false);
        let deck_rules: Vec<_> = inventory.iter()
            .flat_map(|(name, row)| row["deck_rules"].as_array().unwrap().iter().map(|rule| (*name, rule.as_str().unwrap())))
            .collect();
        assert_eq!(deck_rules, [
            ("Duplicator", "requires_unique_pairs"),
            ("Grey Wolves", "unlimited_copies"),
            ("Magician", "sites_in_spellbook"),
            ("Pathfinder", "requires_unique_atlas"),
            ("Relentless Crowd", "unlimited_copies"),
            ("Seeker", "distinct_marks"),
            ("Treasure Map", "marked"),
        ]);
        let aim = &inventory["Cherubim"]["declarations"][0];
        assert_eq!(aim["tag"], "aim");
        assert_eq!(aim["selector"], "paragraph");
        assert!(aim["rust_type"].as_str().unwrap().contains("Aim"));
        assert_eq!(inventory["Riptide"]["declarations"].as_array().unwrap().len(), 1);
        assert_eq!(inventory["Riptide"]["instructions"], explain("Riptide")["instructions"]);
        let instruction = |name: &str, key: &str| {
            inventory[name]["instructions"].as_array().unwrap().iter()
                .find(|row| row["key"] == key).unwrap()
        };
        for (name, key, event) in [
            ("Bottomless Pit", "Trigger/0", "Entry"),
            ("Sylvan Splendor", "CastReaction/0", "Cast"),
            ("Sylvan Splendor", "Trigger/0", "Attack"),
        ] {
            let row = instruction(name, key);
            assert_eq!(row["plan"]["event"], event);
            assert_eq!(row["effects"]["listens"], serde_json::json!([event]));
            assert_eq!(row["terms"].as_array().unwrap().iter()
                .filter(|term| term["op"]["Listen"] == event).count(), 1);
        }
        let both = instruction("Briar Patch", "SiteMovement/0");
        assert_eq!(both["plan"]["events"], serde_json::json!(["Entry", "Move"]));
        assert!(both["plan"].get("event").is_none());
        let alias = instruction("Lavamancer", "Activate/0");
        assert_eq!(alias["plan"]["event"], "Activated");
        assert_eq!(alias["effects"]["listens"], serde_json::json!(["Activated"]));
        assert_eq!(instruction("Rift Valley", "Ability/0")["plan"]["family"], "Policy");
        for (name, method) in [
            ("Duplicator", "requires_unique_pairs"),
            ("Pathfinder", "requires_unique_atlas"),
        ] {
            let row = instruction(name, "Static/0");
            assert_eq!(row["binding"], method);
            assert_eq!(row["plan"]["operand"], format!("CardId::{method}()"));
            assert_eq!(row["consumer"], "src/deck.rs#DeckRules::constructed");
            assert_eq!(row["route"], "Inert");
            assert_eq!(instruction(name, "Setup/0")["binding"], "opening_hand");
            assert_eq!(inventory[name]["instructions"], explain(name)["instructions"]);
        }
        assert_program_explanations(&explain);
        let exceptions = report.audit_custom();
        assert_eq!(exceptions["Bedrock"]["permission"], "immutable_site");
        assert!(exceptions.get("Riptide").is_none());
        assert_eq!(exceptions["Druid"]["occurrences"].as_object().unwrap().len(), 4);
        assert_eq!(exceptions["Druid"]["handler"], "Companion");
        let riptide = explain("Riptide");
        let steps = riptide["instructions"].as_array().unwrap();
        assert_eq!(steps.len(), 2);
        assert_eq!(steps[0]["key"], "Cast/0");
        assert_eq!(steps[0]["binding"], "zone_plan");
        assert_eq!(steps[0]["effects"]["forced_step"], true);
        assert_eq!(steps[1]["key"], "Cast/1");
        assert_eq!(steps[1]["instruction"], "Draw a card.");
        assert_eq!(steps[1]["effects"]["forced_step"], false);
        assert_eq!(explain("Amazon Warriors")["instructions"], serde_json::json!([]));
        assert_eq!(report.instructions.len(), report.occurrences.values()
            .filter(|o| o.route != Route::Characteristics).count());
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
mod acts;
#[cfg(test)]
mod interactions;
