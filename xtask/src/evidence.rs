//! Check the standalone clause index and reconcile it with the output of the Rust suites.
use crate::{
    codex::{check_codex, check_review},
    decisions::check_decisions,
    faqs::check_faqs,
    files::{ROOT, read, sha256},
    official::{Rulings, load_rulings},
    process::{combined, stdout},
    tables::{Clause, Issue, Link, Scenario, parse, table},
};
use anyhow::{Context, Result, bail, ensure};
use regex::Regex;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    fs, io,
    path::{Component, Path, PathBuf},
    process::Command,
    sync::LazyLock,
};

/// A catalogue row by column name.
type Card = HashMap<String, String>;

const INERT_CARDS: [&str; 4] = [
    "Grey Wolves",
    "Relentless Crowd",
    "Duplicator",
    "Pathfinder",
];

/// Resolve parent directories even when the named file is missing.
fn resolve(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| {
        let mut resolved = PathBuf::new();
        for part in path.components() {
            match part {
                Component::ParentDir => {
                    resolved.pop();
                }
                part => resolved.push(part),
            }
        }
        resolved
    })
}

/// Validate every handler against the same bytes used for its source digest.
fn check_sources(
    rows: &[Clause],
    root: &Path,
    mut read: impl FnMut(&Path) -> io::Result<Vec<u8>>,
) -> Result<()> {
    let mut groups: BTreeMap<PathBuf, Vec<&Clause>> = BTreeMap::new();
    for row in rows.iter().filter(|row| row.is_routed()) {
        let path = resolve(&root.join(&row.source));
        ensure!(
            path.starts_with(ROOT.join("src")),
            "Invalid engine path {}",
            path.display()
        );
        groups.entry(path).or_default().push(row);
    }

    let mut errors = Vec::new();
    for (path, clauses) in groups {
        let name = path.strip_prefix(&*ROOT)?.display();
        if !path.is_file() {
            errors.push(format!("Missing source {name} ({} clauses)", clauses.len()));
            continue;
        }
        let data = read(&path)?;
        let digest = sha256(&data);
        let text = String::from_utf8(data).with_context(|| format!("Invalid text in {name}"))?;
        let stale = clauses
            .iter()
            .filter(|row| row.source_sha256 != digest)
            .count();
        if stale > 0 {
            errors.push(format!("Review changed source {name} ({stale} clauses)"));
        }
        for row in clauses {
            let handler = row.handler.as_str();
            if handler.is_empty() || handler == "-" || !text.contains(handler) {
                errors.push(format!(
                    "Missing handler {:?} in {name}: {handler:?}",
                    row.key()
                ));
            }
        }
    }
    ensure!(errors.is_empty(), "{}", errors.join("\n"));
    Ok(())
}

fn cargo(args: &[&str]) -> Command {
    let mut command = Command::new("cargo");
    command.args(args).current_dir(&*ROOT);
    command
}

fn library_case(path: &str) -> String {
    let (parent, test) = path.rsplit_once("::").unwrap_or(("", path));
    let module = parent.replace("::", "/");
    let module = module.strip_suffix("/tests").unwrap_or(&module);
    format!("core/{module}::{test}")
}

/// The suite named by a line such as `Running tests/layers.rs (target/...)`.
fn suite_name(header: &str) -> Option<String> {
    if header.starts_with("Running unittests src/lib.rs ") {
        return Some("core/".to_owned());
    }
    let source = Path::new(header.split_whitespace().nth(1)?);
    let directory = source.parent()?;
    if !source.starts_with("tests") {
        return None;
    }
    let name = if source.ends_with("main.rs") && directory != Path::new("tests") {
        directory.file_name()?
    } else {
        source.file_stem()?
    };
    Some(name.to_str()?.to_owned())
}

/// Each reported scenario, and whether it passed or was ignored.
fn scenario_results(log: &str) -> Vec<(String, bool)> {
    static RESULT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^test ([\w:]+) \.\.\. (ok|ignored(?:, .*)?)$").unwrap());
    let mut suite = None;
    let mut results = Vec::new();
    for line in log.lines() {
        let header = line.trim_start();
        if header.starts_with("Running ") {
            suite = suite_name(header);
        } else if header.starts_with("Doc-tests ") {
            suite = None;
        }
        if let (Some(suite), Some(found)) = (&suite, RESULT.captures(line)) {
            let case = match suite.as_str() {
                "core/" => library_case(&found[1]),
                suite => format!("{suite}::{}", &found[1]),
            };
            results.push((case, &found[2] == "ok"));
        }
    }
    results
}

fn check_program(row: &Clause, card: &Card) -> Result<()> {
    let key = row.key();
    let column = |name: &str| {
        card.get(name)
            .map(String::as_str)
            .with_context(|| format!("Missing catalogue column {name}"))
    };
    if row.source == "src/ecs/program.rs" {
        // The replay-enabled Rust test checks the private cast instruction table.
        ensure!(row.hook == "Cast", "Invalid typed cast hook {key:?}");
        return Ok(());
    }
    if row.hook == "Static" {
        let mut modified = false;
        for name in ["static_mana", "aura_mana", "static_power"] {
            modified |= column(name)?.parse::<i64>()? != 0;
        }
        ensure!(modified, "Empty static program {key:?}");
        return Ok(());
    }
    let name = match row.hook.as_str() {
        "Cast" => "cast",
        "Genesis" => "genesis",
        "Deathrite" => "deathrite",
        "StartTrigger" => "start",
        "EndOfTurn" => "end",
        _ => bail!("Unknown program hook {key:?}"),
    };
    ensure!(
        !["", "[]"].contains(&column(name)?),
        "Empty compiled program {key:?}"
    );
    ensure!(
        !column("hooks")?.split(',').any(|hook| hook == name),
        "Native hook shadows program {key:?}"
    );
    Ok(())
}

fn check_clauses(
    cards: &BTreeMap<&str, &Card>,
    rows: &[Clause],
    cases: &BTreeSet<String>,
) -> Result<()> {
    check_sources(rows, &ROOT, |path| fs::read(path))?;
    let base = read(ROOT.join("tests/base-cards.txt"))?;
    let base: BTreeSet<&str> = base.lines().collect();
    let mut routed = BTreeSet::new();
    let mut identities = HashSet::new();
    let mut external = HashSet::new();
    for row in rows {
        let key = row.key();
        ensure!(identities.insert(key), "Duplicate clause {key:?}");
        routed.insert(row.card.as_str());
        if row.route == "Inert" {
            ensure!(
                INERT_CARDS.contains(&row.card.as_str()),
                "Unreviewed builder exception {key:?}"
            );
            continue;
        }
        ensure!(row.is_routed(), "Unknown route {key:?}");
        if row.route == "Program" {
            let card = cards
                .get(row.card.as_str())
                .with_context(|| format!("Unknown program card {key:?}"))?;
            check_program(row, card)?;
        }
        for case in row.scenarios.split(',') {
            ensure!(
                cases.contains(case),
                "Missing engine scenario {case} for {key:?}"
            );
        }
        if !row.external_scenarios.is_empty() {
            external.extend(row.external_scenarios.split(','));
        }
    }
    let both: Vec<_> = base.intersection(&routed).collect();
    ensure!(both.is_empty(), "Base cards also routed: {both:?}");
    let known: BTreeSet<_> = base.union(&routed).copied().collect();
    let catalogue: BTreeSet<_> = cards.keys().copied().collect();
    let mismatch: Vec<_> = known.symmetric_difference(&catalogue).collect();
    ensure!(mismatch.is_empty(), "Catalogue mismatch: {mismatch:?}");
    println!(
        "{} cards, {} clauses, {} base cards, {} registered scenarios. {} external cases excluded.",
        cards.len(),
        rows.len(),
        base.len(),
        cases.len(),
        external.len()
    );
    Ok(())
}

fn codex_cases(links: &[Link], rules: &Rulings) -> BTreeSet<String> {
    let mut cases = BTreeSet::new();
    for link in links {
        match rules.0.get(&link.evidence) {
            Some(rule) => cases.extend(rule.examples.iter().map(|example| example.3.clone())),
            None => {
                cases.insert(link.evidence.clone());
            }
        }
    }
    cases
}

/// Every scenario in a Codex suite needs a path back to a reviewed block.
fn check_codex_suites<'a>(
    cases: impl IntoIterator<Item = &'a String>,
    linked: &BTreeSet<String>,
) -> Result<()> {
    let missing: BTreeSet<_> = cases
        .into_iter()
        .filter(|case| case.starts_with("codex_") && !linked.contains(*case))
        .collect();
    ensure!(
        missing.is_empty(),
        "Codex scenarios without evidence links: {missing:?}"
    );
    Ok(())
}

/// Keep the review of the fork reproducible even when tests move or change names.
fn issue_cases(rows: &[Issue], registered: &BTreeSet<String>) -> Result<BTreeSet<String>> {
    static COMMIT: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[a-f0-9]{7,40}$").unwrap());
    let mut selected = BTreeSet::new();
    let mut seen = HashSet::new();
    for row in rows {
        let tests: Vec<_> = row
            .scenarios
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        ensure!(
            !row.item.is_empty()
                && seen.insert(&row.item)
                && !row.scope.trim().is_empty()
                && !tests.is_empty()
                && COMMIT.is_match(&row.commit),
            "Invalid issue 1 item {row:?}"
        );
        let missing: Vec<_> = tests
            .iter()
            .filter(|test| !registered.contains(*test))
            .collect();
        ensure!(
            missing.is_empty(),
            "Unregistered issue 1 scenario for {}: {missing:?}",
            row.item
        );
        selected.extend(tests);
    }
    Ok(selected)
}

/// Cargo accepts multiple target selectors. Libtest filters by substring,
/// so reconcile the fully qualified names in the output for every case.
fn codex_targets(cases: &BTreeSet<String>) -> Vec<&str> {
    let suites: BTreeSet<_> = cases
        .iter()
        .map(|case| case.split("::").next().unwrap())
        .collect();
    let mut targets = Vec::new();
    for suite in suites {
        if !suite.starts_with("core/") {
            targets.extend(["--test", suite]);
        } else if !targets.contains(&"--lib") {
            targets.push("--lib");
        }
    }
    targets.push("--");
    let names: BTreeSet<_> = cases
        .iter()
        .map(|case| case.rsplit("::").next().unwrap())
        .collect();
    targets.extend(names);
    targets
}

#[derive(Clone, Copy, PartialEq)]
enum Selection {
    All,
    Codex,
    IssueOne,
}

#[derive(Default)]
struct Options {
    run: Option<Selection>,
    codex_gaps: bool,
    require_codex: bool,
    faq_gaps: bool,
    engine_gaps: bool,
    require_engine: bool,
}

impl Options {
    fn parse(args: &[&str]) -> Result<Self> {
        let mut options = Self::default();
        for arg in args {
            let selection = match *arg {
                "--run" => Selection::All,
                "--run-codex" => Selection::Codex,
                "--run-issue-1" => Selection::IssueOne,
                flag => {
                    *match flag {
                        "--codex-gaps" => &mut options.codex_gaps,
                        "--require-codex" => &mut options.require_codex,
                        "--faq-gaps" => &mut options.faq_gaps,
                        "--engine-gaps" => &mut options.engine_gaps,
                        "--require-engine" => &mut options.require_engine,
                        _ => bail!("Unexpected argument {flag}"),
                    } = true;
                    continue;
                }
            };
            ensure!(
                options.run.is_none_or(|run| run == selection),
                "Choose one of --run, --run-codex and --run-issue-1"
            );
            options.run = Some(selection);
        }
        Ok(options)
    }
}

pub fn run(args: &[&str]) -> Result<()> {
    let options = Options::parse(args)?;
    let strict = options.require_engine || options.require_codex;

    let inventory = ["run", "--quiet", "--locked", "--example", "ecs_inventory"];
    let (output, built) = stdout(&mut cargo(&inventory))?;
    ensure!(built, "Could not build catalogue");
    let rows: Vec<Card> = parse(&output)?;
    let mut cards = BTreeMap::new();
    for row in &rows {
        let name = row.get("name").context("Missing catalogue column name")?;
        ensure!(
            cards.insert(name.as_str(), row).is_none(),
            "Duplicate catalogue name {name}"
        );
    }
    let titles: Vec<_> = cards.keys().copied().collect();
    check_decisions(&ROOT, &titles, &table("actions.tsv")?)?;
    let registered: Vec<Scenario> = table("cases.tsv")?;
    let cases: BTreeSet<_> = registered.iter().map(Scenario::name).collect();
    ensure!(cases.len() == registered.len(), "Duplicate scenario");
    let issue = issue_cases(&table::<Issue>("audit/issue-1.tsv")?, &cases)?;
    let clauses: Vec<Clause> = table("clauses.tsv")?;
    check_clauses(&cards, &clauses, &cases)?;
    let rules = load_rulings(&clauses)?;
    println!(
        "{} official decisions linked to registered scenarios.",
        rules.0.len()
    );
    let links: Vec<Link> = table("codex-links.tsv")?;
    let sections = table("codex.tsv")?;
    let missing_blocks = check_codex(&sections, &links, &rules, &cases, options.codex_gaps)?;
    let reviews = table("codex-review.tsv")?;
    let open_blocks = check_review(&sections, &links, &reviews, &rules, options.engine_gaps)?;
    check_faqs(
        &table::<crate::tables::Faq>("faqs.tsv")?,
        &rules,
        &cases,
        options.faq_gaps,
    )?;
    let linked = codex_cases(&links, &rules);
    if strict {
        check_codex_suites(&cases, &linked)?;
    }
    ensure!(
        !options.require_codex || missing_blocks == 0,
        "{missing_blocks} Codex blocks have no evidence link"
    );
    ensure!(
        !options.require_engine || open_blocks == 0,
        "{open_blocks} engine rule blocks still need coverage"
    );

    let Some(run) = options.run else {
        return Ok(());
    };
    let (selected, label) = match run {
        Selection::All => (&cases, "registered"),
        Selection::Codex => (&linked, "Codex"),
        Selection::IssueOne => (&issue, "issue 1"),
    };
    ensure!(!selected.is_empty(), "No scenarios selected");
    let mut args = vec!["test", "--locked", "--features", "serde", "--no-fail-fast"];
    if run != Selection::All {
        args.extend(codex_targets(selected));
    }
    let (log, succeeded) = combined(cargo(&args))?;
    ensure!(succeeded, "{log}");
    let results: BTreeMap<_, _> = scenario_results(&log).into_iter().collect();
    if strict {
        check_codex_suites(results.keys(), &linked)?;
    }
    let passed = |case: &str| results.get(case) == Some(&true);
    ensure!(
        run != Selection::All
            || passed("core/ecs/program::cast_handlers_match_the_standalone_index"),
        "Missing compiled cast handler comparison"
    );
    let missing: Vec<_> = selected.iter().filter(|case| !passed(case)).collect();
    ensure!(
        missing.is_empty(),
        "Scenarios without passing results: {missing:?}"
    );
    println!("All {} {label} scenarios passed.", selected.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{official::Ruling, tables::Section};

    fn names(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    fn registered() -> BTreeSet<String> {
        let rows: Vec<Scenario> = table("cases.tsv").unwrap();
        rows.iter().map(Scenario::name).collect()
    }

    fn passing(log: &str) -> Vec<String> {
        let results = scenario_results(log).into_iter();
        results
            .filter(|(_, ok)| *ok)
            .map(|(case, _)| case)
            .collect()
    }

    #[test]
    fn issue_one_keeps_each_item_and_the_whole_fork() {
        let rows: Vec<Issue> = table("audit/issue-1.tsv").unwrap();
        let mut expected = BTreeSet::new();
        for (label, count) in [("fix", 42), ("follow-up", 41), ("later", 90), ("gap", 10)] {
            expected.extend((1..=count).map(|n| format!("{label}-{n:02}")));
        }
        expected.extend((1..=6).map(|n| format!("ruling-{n}")));
        let items: BTreeSet<_> = rows.iter().map(|row| row.item.clone()).collect();
        assert_eq!(items, expected);
        let commits: HashSet<_> = rows
            .iter()
            .filter(|row| !row.item.starts_with("gap-"))
            .map(|row| &row.commit)
            .collect();
        assert_eq!(commits.len(), 179);
        assert!(issue_cases(&rows, &registered()).unwrap().len() >= 355);
    }

    #[test]
    fn issue_items_cannot_be_empty_duplicated_or_unregistered() {
        let row = |scenarios: &str| Issue {
            item: "fix-01".into(),
            commit: "1234abc".into(),
            scope: "Entry".into(),
            scenarios: scenarios.into(),
        };
        let known = names(&["travel::step"]);
        issue_cases(&[row("travel::step")], &known).unwrap();
        for rows in [
            vec![row("travel::step"), row("travel::step")],
            vec![row("")],
            vec![row("travel::missing")],
        ] {
            issue_cases(&rows, &known).expect_err(&format!("{rows:?}"));
        }
    }

    fn source_row() -> Clause {
        Clause {
            card: "First".into(),
            hook: "Genesis".into(),
            ordinal: "0".into(),
            route: "Native".into(),
            source: "src/lib.rs".into(),
            handler: "first".into(),
            source_sha256: sha256("first"),
            ..Clause::default()
        }
    }

    #[test]
    fn checks_all_handlers_against_one_read_and_refreshes_between_runs() {
        let mut reads = 0;
        let again = Clause {
            ordinal: "1".into(),
            ..source_row()
        };
        check_sources(&[source_row(), again], &ROOT, |_| {
            reads += 1;
            Ok(b"first".to_vec())
        })
        .unwrap();
        assert_eq!(reads, 1);
        let second = Clause {
            card: "Second".into(),
            handler: "second".into(),
            route: "Program".into(),
            ..source_row()
        };
        let error = check_sources(&[source_row(), second], &ROOT, |_| Ok(b"changed".to_vec()))
            .unwrap_err()
            .to_string();
        assert_eq!(error.matches("Review changed source src/lib.rs").count(), 1);
        for card in ["First", "Second"] {
            let expected = format!("Missing handler (\"{card}\", \"Genesis\", \"0\")");
            assert!(error.contains(&expected), "{error}");
        }
    }

    #[test]
    fn app_paths_must_stay_inside_engine_sources() {
        let name = ROOT.file_name().unwrap().to_str().unwrap();
        for file in ["Cargo.toml", "missing.rs"] {
            let row = Clause {
                source: format!("{name}/src/../{file}"),
                ..source_row()
            };
            let error = check_sources(&[row], ROOT.parent().unwrap(), |path| fs::read(path))
                .unwrap_err()
                .to_string();
            assert!(error.contains("Invalid engine path"), "{error}");
        }
    }

    #[test]
    fn library_paths_preserve_submodules_and_exclude_other_targets() {
        let log = "test early::control ... ok
Running unittests src/lib.rs (target/debug/deps/engine)
test ecs::layers::tests::control ... ok
test ecs::layers::nested::tests::control ... ok
test casting::permanent::copy_tests::copy ... ok
Running unittests src/main.rs (target/debug/deps/cli)
test ecs::layers::tests::control ... ok
Running tests/layers.rs (target/debug/deps/layers)
Doc-tests engine
test control ... ok";
        let expected = [
            "core/ecs/layers::control",
            "core/ecs/layers/nested::control",
            "core/casting/permanent/copy_tests::copy",
        ];
        assert_eq!(passing(log), expected);
    }

    #[test]
    fn nested_names_cannot_replace_missing_top_level_scenarios() {
        let log = "     Running tests/layers.rs (target/debug/deps/layers-example)
test nested::control ... ok
test control ... ignored
test broken ... FAILED
test grant ... ok";
        assert_eq!(passing(log), ["layers::nested::control", "layers::grant"]);
    }

    #[test]
    fn directory_suites_keep_their_own_names() {
        let log = "Running tests/properties/main.rs (target/debug/deps/properties-abc)
test marks ... ok
Running tests/lean/main.rs (target/debug/deps/lean-abc)
test marks ... ok";
        assert_eq!(passing(log), ["properties::marks", "lean::marks"]);
    }

    fn rejected(row: &Clause, card: &[(&str, &str)], message: &str) {
        let error = check_program(row, &catalogue_row(card))
            .unwrap_err()
            .to_string();
        assert!(error.contains(message), "{error}");
    }

    fn catalogue_row(columns: &[(&str, &str)]) -> Card {
        let columns = columns.iter();
        columns
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect()
    }

    fn program(hook: &str) -> Clause {
        Clause {
            hook: hook.into(),
            source: "src/generated/effects.rs".into(),
            ..source_row()
        }
    }

    #[test]
    fn programs_need_their_own_hook_without_a_native_shadow() {
        let row = program("Genesis");
        let other = [
            ("genesis", "[]"),
            ("deathrite", "[DrawSpellbook]"),
            ("hooks", "-"),
        ];
        rejected(&row, &other, "Empty compiled program");
        let card = |hooks| [("genesis", "[DrawSpellbook]"), ("hooks", hooks)];
        check_program(&row, &catalogue_row(&card("ability0,deathrite"))).unwrap();
        rejected(&row, &card("ability0,genesis"), "Native hook shadows");
        rejected(&row, &[("hooks", "-")], "Missing catalogue column genesis");
    }

    #[test]
    fn static_needs_a_modifier() {
        let card = |mana| {
            [
                ("static_mana", "0"),
                ("aura_mana", mana),
                ("static_power", "0"),
            ]
        };
        rejected(&program("Static"), &card("0"), "Empty static program");
        check_program(&program("Static"), &catalogue_row(&card("1"))).unwrap();
    }

    #[test]
    fn cast_table_cannot_supply_genesis() {
        let row = Clause {
            source: "src/ecs/program.rs".into(),
            ..program("Genesis")
        };
        rejected(&row, &[], "Invalid typed cast hook");
    }

    #[test]
    fn a_new_codex_property_requires_a_link_even_if_it_passes() {
        let covered = names(&["codex_movement::paths::step"]);
        let mut cases = names(&["codex_movement::paths::step", "session::replay"]);
        check_codex_suites(&cases, &covered).unwrap();
        cases.insert("codex_story::timing::resolve".into());
        let error = check_codex_suites(&cases, &covered)
            .unwrap_err()
            .to_string();
        assert!(error.contains("codex_story::timing::resolve"), "{error}");
    }

    #[test]
    fn ignored_codex_properties_cannot_escape_review_or_count_as_passing() {
        let log = "Running tests/codex_story/main.rs (target/debug/deps/codex_story-abc)
test timing::resolve ... ignored, awaiting a fix
test timing::declare ... ok";
        let results: BTreeMap<_, _> = scenario_results(log).into_iter().collect();
        let expected = [
            ("codex_story::timing::resolve", false),
            ("codex_story::timing::declare", true),
        ];
        assert_eq!(
            results,
            expected.map(|(name, ok)| (name.to_owned(), ok)).into()
        );
        let linked = names(&["codex_story::timing::declare"]);
        let error = check_codex_suites(results.keys(), &linked)
            .unwrap_err()
            .to_string();
        assert!(error.contains("codex_story::timing::resolve"), "{error}");
    }

    #[test]
    fn snapshot_preserves_the_review_denominator() {
        let sections: Vec<Section> = table("codex.tsv").unwrap();
        let pages = sections
            .iter()
            .filter(|row| !row.url.contains("?sub="))
            .count();
        let blocks: usize = sections
            .iter()
            .map(|row| row.blocks.split(',').count())
            .sum();
        assert_eq!((pages, sections.len(), blocks), (217, 286, 1274));
        let links: Vec<Link> = table("codex-links.tsv").unwrap();
        let linked: HashSet<_> = links
            .iter()
            .map(|row| (row.section.as_str(), row.block.as_str()))
            .collect();
        assert!(linked.len() >= 1136);
        let mut diagrams = HashSet::new();
        for row in sections.iter().filter(|row| !row.diagrams.is_empty()) {
            diagrams.extend(
                row.diagrams
                    .split(',')
                    .map(|key| (row.section.as_str(), key)),
            );
        }
        assert_eq!(diagrams.len(), 36);
        assert!(diagrams.is_subset(&linked));
        let rules = load_rulings(&table::<Clause>("clauses.tsv").unwrap()).unwrap();
        check_review(
            &sections,
            &links,
            &table("codex-review.tsv").unwrap(),
            &rules,
            false,
        )
        .unwrap();
        check_codex_suites(&registered(), &codex_cases(&links, &rules)).unwrap();
    }

    #[test]
    fn selected_cases_include_all_ruling_examples_and_direct_links() {
        let rule = Ruling {
            examples: vec![
                ("A".into(), "Cast".into(), 0, "core/a::first".into()),
                ("B".into(), "Cast".into(), 1, "cargo::second".into()),
            ],
            ..Ruling::default()
        };
        let link = |evidence: &str| Link {
            evidence: evidence.into(),
            ..Link::default()
        };
        let rules = Rulings([("carry".to_owned(), rule)].into());
        let cases = codex_cases(&[link("cargo::drop"), link("carry")], &rules);
        assert_eq!(
            cases,
            names(&["cargo::drop", "core/a::first", "cargo::second"])
        );
        let expected = ["--test", "cargo", "--lib", "--", "drop", "first", "second"];
        assert_eq!(codex_targets(&cases), expected);
    }

    #[test]
    fn options_reject_typos_and_competing_runs() {
        assert!(
            Options::parse(&["--run", "--require-engine"])
                .unwrap()
                .require_engine
        );
        for args in [
            &["--require-engin"][..],
            &["--run", "--run-codex"],
            &["extra"],
        ] {
            assert!(Options::parse(args).is_err(), "{args:?}");
        }
    }
}
