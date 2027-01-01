//! Index publisher Codex sections and reconcile block references with Rust scenarios.
use crate::{
    files::{read, sha256},
    official::Rulings,
    tables::{Clause, Link, Review, Section, table, writer},
};
use anyhow::{Context, Result, bail, ensure};
use regex::Regex;
use serde_json::Value;
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fmt::Write,
    sync::LazyLock,
};

pub const BASE: &str = "https://sorcerytcg.com/codex/";

/// A section title and block key.
type Block<'a> = (&'a str, &'a str);

pub fn text<'a>(value: &'a Value, name: &str) -> Result<&'a str> {
    value
        .get(name)
        .and_then(Value::as_str)
        .with_context(|| format!("Missing {name} in a publisher document"))
}

/// Reassemble streamed Next.js chunks before decoding individual documents.
pub fn documents(html: &str, kind: &str) -> Result<Vec<(String, Value)>> {
    static CHUNK: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"self\.__next_f\.push\(\[1,("(?:[^"\\]|\\.)*")\]\)"#).unwrap()
    });
    let mut stream = String::new();
    for chunk in CHUNK.captures_iter(html) {
        stream += &serde_json::from_str::<String>(&chunk[1])?;
    }
    let spans = long_spans(&stream)?;

    let mut docs: Vec<(String, Value)> = Vec::new();
    for (start, _) in stream.match_indices(r#"{"_createdAt""#) {
        let mut values = serde_json::Deserializer::from_str(&stream[start..]).into_iter::<Value>();
        let Some(Ok(mut doc)) = values.next() else {
            continue; // Other streamed objects may contain non-JSON references.
        };
        resolve(&mut doc, &spans)?;
        if doc["_type"] != kind {
            continue;
        }
        let id = text(&doc, "_id")?;
        match docs.iter().find(|(known, _)| known == id) {
            Some((_, known)) => ensure!(*known == doc, "Conflicting {kind} documents for {id}"),
            None => docs.push((id.to_owned(), doc)),
        }
    }
    ensure!(!docs.is_empty(), "No {kind} documents found");
    Ok(docs)
}

/// Long spans are emitted separately with a hexadecimal UTF-8 byte length.
fn long_spans(stream: &str) -> Result<HashMap<String, &str>> {
    static SPAN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new("(?m)^([a-f0-9]+):T([a-f0-9]+),").unwrap());
    SPAN.captures_iter(stream)
        .map(|found| {
            let start = found.get(0).unwrap().end();
            let length = usize::from_str_radix(&found[2], 16)?;
            let text = stream
                .get(start..start + length)
                .with_context(|| format!("Truncated span {}", &found[1]))?;
            Ok((format!("${}", &found[1]), text))
        })
        .collect()
}

fn resolve(value: &mut Value, spans: &HashMap<String, &str>) -> Result<()> {
    static REFERENCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\$[a-f0-9]+$").unwrap());
    match value {
        Value::Array(items) => items.iter_mut().try_for_each(|item| resolve(item, spans)),
        Value::Object(fields) => {
            for item in fields.values_mut() {
                resolve(item, spans)?;
            }
            let span = fields.get("_type").is_some_and(|kind| kind == "span");
            if span
                && let Some(Value::String(text)) = fields.get_mut("text")
                && REFERENCE.is_match(text)
            {
                *text = spans
                    .get(text.as_str())
                    .with_context(|| format!("Missing span {text}"))?
                    .to_string();
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

struct Page {
    title: String,
    url: String,
    content: Value,
}

impl Page {
    fn blocks(&self) -> Result<&Vec<Value>> {
        self.content
            .as_array()
            .with_context(|| format!("Missing content in {}", self.title))
    }
}

fn sections(html: &str) -> Result<Vec<Page>> {
    let mut docs = documents(html, "codex")?;
    for (_, doc) in &docs {
        text(doc, "title")?;
    }
    docs.sort_by(|(_, a), (_, b)| a["title"].as_str().cmp(&b["title"].as_str()));
    let mut pages = Vec::new();
    for (id, doc) in docs {
        let title = text(&doc, "title")?;
        pages.push(Page {
            title: title.to_owned(),
            url: format!("{BASE}{id}"),
            content: doc["content"].clone(),
        });
        for section in doc["subcodexes"].as_array().into_iter().flatten() {
            pages.push(Page {
                title: format!("{title} / {}", text(section, "title")?.trim()),
                url: format!("{BASE}{id}?sub={}", text(section, "_key")?),
                content: section["content"].clone(),
            });
        }
    }
    Ok(pages)
}

/// The recorded digests cover this exact layout: sorted keys, ASCII only, and a
/// space after each comma and colon. Changing it invalidates every digest.
fn canonical_json(value: &Value, out: &mut String) {
    match value {
        Value::Object(fields) => {
            let mut fields: Vec<_> = fields.iter().collect();
            fields.sort_by_key(|(key, _)| *key);
            out.push('{');
            for (index, (key, item)) in fields.into_iter().enumerate() {
                out.push_str(if index > 0 { ", " } else { "" });
                quote(key, out);
                out.push_str(": ");
                canonical_json(item, out);
            }
            out.push('}');
        }
        Value::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                out.push_str(if index > 0 { ", " } else { "" });
                canonical_json(item, out);
            }
            out.push(']');
        }
        Value::String(text) => quote(text, out),
        other => out.push_str(&other.to_string()),
    }
}

fn quote(text: &str, out: &mut String) {
    out.push('"');
    for char in text.chars() {
        match char {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            ' '..='~' => out.push(char),
            _ => {
                for unit in char.encode_utf16(&mut [0; 2]) {
                    write!(out, "\\u{unit:04x}").unwrap();
                }
            }
        }
    }
    out.push('"');
}

pub fn section_digest(blocks: &Value) -> String {
    let mut text = String::new();
    canonical_json(blocks, &mut text);
    sha256(text)
}

fn inventory(html: &str) -> Result<Vec<Vec<String>>> {
    let mut rows = Vec::new();
    for page in sections(html)? {
        let (mut keys, mut diagrams) = (Vec::new(), Vec::new());
        for block in page.blocks()? {
            let key = text(block, "_key")?;
            keys.push(key);
            if block["_type"] == "damageGrid" {
                diagrams.push(key);
            }
        }
        let digest = section_digest(&page.content);
        let (diagrams, keys) = (diagrams.join(","), keys.join(","));
        rows.push(vec![page.title, page.url, digest, diagrams, keys]);
    }
    Ok(rows)
}

/// Locate engine paths for explicit card examples without treating them as evidence.
fn review_rows(
    html: &str,
    clauses: &[Clause],
    links: &[Link],
    snapshot: &[Section],
) -> Result<Vec<Vec<String>>> {
    static CARD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\]]+)\]\]").unwrap());
    let mut paths: HashMap<&str, BTreeSet<String>> = HashMap::new();
    for row in clauses.iter().filter(|row| row.is_routed()) {
        let path = format!("{}#{}", row.source, row.handler);
        paths.entry(&row.card).or_default().insert(path);
    }
    let mut evidence: HashMap<Block, Vec<&str>> = HashMap::new();
    for row in links {
        evidence
            .entry((&row.section, &row.block))
            .or_default()
            .push(&row.evidence);
    }
    let digests: HashMap<_, _> = snapshot
        .iter()
        .map(|row| (row.url.as_str(), row.sha256.as_str()))
        .collect();
    let mut rows = Vec::new();
    for page in sections(html)? {
        let status = match digests.get(page.url.as_str()) {
            None => "new",
            Some(digest) if *digest == section_digest(&page.content) => "current",
            Some(_) => "changed",
        };
        for (index, block) in page.blocks()?.iter().enumerate() {
            let key = text(block, "_key")?;
            let children = block["children"].as_array().into_iter().flatten();
            let content: String = children.filter_map(|span| span["text"].as_str()).collect();
            let cards: BTreeSet<_> = CARD
                .captures_iter(&content)
                .map(|found| found.get(1).unwrap().as_str())
                .collect();
            let handlers: BTreeSet<_> = cards
                .iter()
                .filter_map(|card| paths.get(card))
                .flatten()
                .map(String::as_str)
                .collect();
            let refs = evidence
                .get(&(page.title.as_str(), key))
                .filter(|_| status == "current")
                .map(|refs| refs.join(", "));
            rows.push(vec![
                page.title.clone(),
                page.url.clone(),
                status.to_owned(),
                (index + 1).to_string(),
                key.to_owned(),
                text(block, "style")
                    .or_else(|_| text(block, "_type"))?
                    .to_owned(),
                Vec::from_iter(cards).join(", "),
                Vec::from_iter(handlers).join(", "),
                refs.unwrap_or_default(),
            ]);
        }
    }
    Ok(rows)
}

/// Returns the number of blocks without an evidence link.
pub fn check_codex(
    sections: &[Section],
    links: &[Link],
    rules: &Rulings,
    cases: &BTreeSet<String>,
    gaps: bool,
) -> Result<usize> {
    static DIGEST: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[0-9a-f]{64}$").unwrap());
    let mut blocks: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut urls: HashMap<&str, &str> = HashMap::new();
    for row in sections {
        let title = row.section.as_str();
        let keys: Vec<_> = row.blocks.split(',').collect();
        let distinct: HashSet<_> = keys.iter().collect();
        ensure!(
            !title.is_empty()
                && !blocks.contains_key(title)
                && !urls.contains_key(row.url.as_str())
                && row.url.starts_with(BASE)
                && !keys.contains(&"")
                && distinct.len() == keys.len()
                && DIGEST.is_match(&row.sha256),
            "Invalid or duplicate Codex section {title}"
        );
        if !row.diagrams.is_empty() {
            let mut seen = HashSet::new();
            ensure!(
                row.diagrams
                    .split(',')
                    .all(|key| keys.contains(&key) && seen.insert(key)),
                "Invalid or duplicate Codex diagram in {title}"
            );
        }
        blocks.insert(title, keys);
        urls.insert(&row.url, title);
    }
    ensure!(!blocks.is_empty(), "Empty Codex inventory");
    for (name, rule) in &rules.0 {
        ensure!(
            !rule.source.starts_with(BASE) || urls.contains_key(rule.source.as_str()),
            "Unknown Codex section for {name}"
        );
    }

    let mut linked: HashSet<Block> = HashSet::new();
    let mut seen = HashSet::new();
    for row in links {
        let (title, key) = (row.section.as_str(), row.block.as_str());
        ensure!(
            blocks.get(title).is_some_and(|keys| keys.contains(&key))
                && seen.insert((title, key, &row.evidence)),
            "Unknown or duplicate Codex link {row:?}"
        );
        match rules.0.get(&row.evidence) {
            Some(rule) => ensure!(
                urls.get(rule.source.as_str()) == Some(&title),
                "Wrong Codex section for {}",
                row.evidence
            ),
            None => ensure!(
                cases.contains(&row.evidence),
                "Unregistered Codex scenario {}",
                row.evidence
            ),
        }
        linked.insert((title, key));
    }

    if gaps {
        for row in sections {
            let missing: Vec<_> = row
                .blocks
                .split(',')
                .filter(|key| !linked.contains(&(row.section.as_str(), *key)))
                .collect();
            if !missing.is_empty() {
                println!("{}\t{}", row.section, missing.join(","));
            }
        }
    }
    let total: usize = blocks.values().map(Vec::len).sum();
    let reached: HashSet<_> = linked.iter().map(|(title, _)| title).collect();
    println!(
        "Codex evidence links reach {}/{total} blocks in {}/{} sections.",
        linked.len(),
        reached.len(),
        blocks.len()
    );
    Ok(total - linked.len())
}

/// Classify each publisher block once, independently of how many tests refer to it.
/// Returns the number of rule blocks that still need coverage.
pub fn check_review(
    sections: &[Section],
    links: &[Link],
    reviews: &[Review],
    rules: &Rulings,
    gaps: bool,
) -> Result<usize> {
    let mut expected: BTreeSet<Block> = BTreeSet::new();
    for row in sections {
        expected.extend(row.blocks.split(',').map(|key| (row.section.as_str(), key)));
    }
    let urls: HashMap<_, _> = sections
        .iter()
        .map(|row| (row.section.as_str(), row.url.as_str()))
        .collect();
    let mut linked: HashMap<Block, HashSet<&str>> = HashMap::new();
    for link in links {
        linked
            .entry((&link.section, &link.block))
            .or_default()
            .insert(&link.evidence);
    }
    let mut states: HashMap<Block, &str> = HashMap::new();
    for row in reviews {
        let title = row.section.as_str();
        let (status, decision) = match row.status.split_once(':') {
            Some((status, decision)) => (status, Some(decision)),
            None => (row.status.as_str(), None),
        };
        let evident = match status {
            "tested" | "override" | "red" | "partial" => true,
            "gap" | "context" | "external" => false,
            _ => bail!("Unknown Codex review status {row:?}"),
        };
        ensure!(!row.scope.trim().is_empty(), "Missing scope {row:?}");
        let mut examples = None;
        if status == "override" {
            let rule = decision
                .and_then(|name| rules.0.get(name))
                .filter(|rule| Some(&rule.source.as_str()) != urls.get(title))
                .with_context(|| format!("Missing independent ruling for {row:?}"))?;
            examples = Some(&rule.examples);
        } else {
            ensure!(decision.is_none(), "Unexpected decision for {row:?}");
        }
        for key in row.blocks.split(',') {
            let block = (title, key);
            ensure!(
                expected.contains(&block) && !states.contains_key(&block),
                "Unknown or duplicate reviewed block {block:?}"
            );
            let refs = linked.get(&block);
            ensure!(
                refs.is_some() == evident,
                "Evidence disagrees with review status {status} for {block:?}"
            );
            if let (Some(examples), Some(refs)) = (examples, refs) {
                ensure!(
                    examples
                        .iter()
                        .any(|example| refs.contains(example.3.as_str())),
                    "Missing linked scenario for {} at {block:?}",
                    row.status
                );
            }
            states.insert(block, status);
        }
        if gaps && ["red", "partial", "gap", "override"].contains(&status) {
            println!("{title}\t{}\t{}\t{}", row.blocks, row.status, row.scope);
        }
    }
    expected.retain(|block| !states.contains_key(block));
    ensure!(expected.is_empty(), "Unreviewed Codex blocks {expected:?}");

    let count = |wanted| states.values().filter(|status| **status == wanted).count();
    let open = count("red") + count("partial") + count("gap");
    println!(
        "Engine review of {} rule blocks. \
         {} tested against the Codex, {} follow other publisher rulings. \
         {} failing, {} partial, {} without evidence. \
         {} contextual and {} external blocks.",
        count("tested") + count("override") + open,
        count("tested"),
        count("override"),
        count("red"),
        count("partial"),
        count("gap"),
        count("context"),
        count("external")
    );
    Ok(open)
}

pub fn run(args: &[&str]) -> Result<()> {
    let (flags, paths): (Vec<&str>, Vec<&str>) = args.iter().partition(|arg| arg.starts_with('-'));
    let (review, html, output) = match (flags.as_slice(), paths.as_slice()) {
        ([], [html, output]) => (false, html, output),
        (["--review"], [html, output]) => (true, html, output),
        _ => bail!("Usage: cargo xtask codex HTML OUTPUT [--review]"),
    };
    let html = read(html)?;
    let (fields, rows) = if review {
        let (clauses, links) = (table("clauses.tsv")?, table("codex-links.tsv")?);
        (
            "section url status position block kind cards candidate_handlers evidence",
            review_rows(&html, &clauses, &links, &table("codex.tsv")?)?,
        )
    } else {
        ("section url sha256 diagrams blocks", inventory(&html)?)
    };
    let mut writer = writer(output.as_ref())?;
    writer.write_record(fields.split(' '))?;
    for row in rows {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::official::Ruling;
    use serde_json::json;

    fn section() -> Section {
        Section {
            section: "Carry".into(),
            url: format!("{BASE}id"),
            blocks: "a,b".into(),
            sha256: "a".repeat(64),
            diagrams: String::new(),
        }
    }

    fn link(section: &str, block: &str, evidence: &str) -> Link {
        Link {
            section: section.into(),
            block: block.into(),
            evidence: evidence.into(),
        }
    }

    fn drop_link() -> Link {
        link("Carry", "a", "cargo::drop")
    }

    fn review(blocks: &str, status: &str) -> Review {
        Review {
            section: "Carry".into(),
            blocks: blocks.into(),
            status: status.into(),
            scope: "Cargo.".into(),
        }
    }

    fn rulings(name: &str, source: &str, scenario: &str) -> Rulings {
        let rule = Ruling {
            source: source.into(),
            examples: vec![("Steed".into(), "Static".into(), 0, scenario.into())],
            ..Ruling::default()
        };
        Rulings([(name.to_owned(), rule)].into())
    }

    fn cases() -> BTreeSet<String> {
        BTreeSet::from(["cargo::drop".to_owned()])
    }

    fn push(text: &str) -> String {
        format!("self.__next_f.push([1,{}])", json!(text))
    }

    #[test]
    fn split_stream_and_repeated_documents() {
        let doc = json!({"_createdAt": "date", "_type": "codex", "_id": "id", "title": "Carry",
            "content": [{"_key": "a", "children": [{"_type": "span", "text": "$10"}]}],
            "subcodexes": [{"_key": "child", "title": "Units",
                            "content": [{"_key": "b", "_type": "damageGrid"}]}]});
        let stream = format!("10:T2,é\n{doc}{doc}");
        let (first, second) = stream.split_at(31);
        let rows = inventory(&(push(first) + &push(second))).unwrap();
        let resolved = json!([{"_key": "a", "children": [{"_type": "span", "text": "é"}]}]);
        let root = [
            "Carry",
            &format!("{BASE}id"),
            &section_digest(&resolved),
            "",
            "a",
        ];
        assert_eq!(rows[0], root);
        assert_eq!(
            rows[1][..2],
            ["Carry / Units".to_owned(), format!("{BASE}id?sub=child")]
        );
        assert_eq!(rows[1][3..], ["b", "b"]);
        inventory("empty").unwrap_err();
    }

    #[test]
    fn digests_keep_the_layout_of_the_recorded_snapshots() {
        let value = json!([{"b": "é😀\u{7f}\"\\/\n\u{1}", "a": [1, true, null, {}]}, []]);
        let mut text = String::new();
        canonical_json(&value, &mut text);
        let expected =
            r#"[{"a": [1, true, null, {}], "b": "\u00e9\ud83d\ude00\u007f\"\\/\n\u0001"}, []]"#;
        assert_eq!(text, expected);
    }

    #[test]
    fn distinct_links_count_a_block_once_and_leave_other_blocks_open() {
        let rules = rulings("carry", &section().url, "cargo::drop");
        let links = [drop_link(), link("Carry", "a", "carry")];
        let open = check_codex(&[section()], &links, &rules, &cases(), false).unwrap();
        assert_eq!(open, 1);
    }

    #[test]
    fn reject_unknown_duplicate_and_misdirected_evidence() {
        let url = format!("{BASE}other");
        let other = Section {
            section: "Other".into(),
            url: url.clone(),
            ..section()
        };
        let sections = [section(), other];
        let rules = rulings("other", &url, "cargo::drop");
        for row in [
            drop_link(),
            link("Carry", "missing", "cargo::drop"),
            link("Carry", "a", "missing"),
            link("missing", "a", "cargo::drop"),
            link("Carry", "a", "other"),
        ] {
            check_codex(
                &sections,
                &[drop_link(), row.clone()],
                &rules,
                &cases(),
                false,
            )
            .expect_err(&format!("{row:?}"));
        }
    }

    #[test]
    fn block_and_diagram_keys_must_be_distinct_and_present() {
        let error = |row| {
            check_codex(&[row], &[], &Rulings::default(), &BTreeSet::new(), false)
                .unwrap_err()
                .to_string()
        };
        for keys in ["", "a,", ",a", "a,a"] {
            let row = Section {
                blocks: keys.into(),
                ..section()
            };
            assert!(error(row).contains("section"), "{keys}");
        }
        for keys in ["a,a", "c", "b,"] {
            let row = Section {
                diagrams: keys.into(),
                ..section()
            };
            assert!(error(row).contains("diagram"), "{keys}");
        }
    }

    #[test]
    fn open_rules_and_non_rules_are_distinct() {
        let check = |links: &[Link], reviews: &[Review]| {
            check_review(&[section()], links, reviews, &Rulings::default(), false).unwrap()
        };
        for (status, open) in [("tested", 0), ("partial", 1), ("red", 1)] {
            let reviews = [review("a", status), review("b", "context")];
            assert_eq!(check(&[drop_link()], &reviews), open);
        }
        let reviews = [review("a", "tested"), review("b", "gap")];
        assert_eq!(check(&[drop_link()], &reviews), 1);
        assert_eq!(check(&[], &[review("a,b", "external")]), 0);
    }

    #[test]
    fn an_override_requires_a_distinct_authority_and_its_executable_example() {
        let faq = "https://sorcerytcg.com/cards/steed";
        let check = |status, rules| {
            let reviews = [review("a", status), review("b", "context")];
            check_review(&[section()], &[drop_link()], &reviews, &rules, false)
        };
        for rules in [
            Rulings::default(),
            rulings("transfer", &section().url, "cargo::drop"),
            rulings("transfer", faq, "cargo::pick_up"),
        ] {
            check("override:transfer", rules).unwrap_err();
        }
        let rules = || rulings("transfer", faq, "cargo::drop");
        assert_eq!(check("override:transfer", rules()).unwrap(), 0);
        check("override", rules()).unwrap_err();
        check("tested:transfer", rules()).unwrap_err();
    }

    #[test]
    fn reviews_reject_stale_blocks_and_inconsistent_claims() {
        let (a, b) = (review("a", "tested"), review("b", "context"));
        let blank = Review {
            scope: " ".into(),
            ..b.clone()
        };
        for reviews in [
            vec![a.clone()],
            vec![a.clone(), b.clone(), b.clone()],
            vec![a.clone(), review("a,b", "context")],
            vec![a.clone(), review("c", "context")],
            vec![a.clone(), review("b", "tested")],
            vec![a.clone(), review("b", "partial")],
            vec![a.clone(), review("b", "other")],
            vec![a.clone(), blank],
            vec![review("a", "gap"), b.clone()],
            vec![review("a", "external"), b.clone()],
        ] {
            check_review(
                &[section()],
                &[drop_link()],
                &reviews,
                &Rulings::default(),
                false,
            )
            .expect_err(&format!("{reviews:?}"));
        }
    }

    #[test]
    fn card_examples_are_leads_only() {
        let doc = json!({"_createdAt": "date", "_type": "codex", "_id": "id", "title": "Carry",
            "content": [{"_key": "a", "_type": "block", "children": [{"text": "[[Steed]]"}]}]});
        let html = push(&doc.to_string());
        let clause = Clause {
            route: "Native".into(),
            card: "Steed".into(),
            source: "src/carry.rs".into(),
            handler: "drop".into(),
            ..Clause::default()
        };
        let rows = |links: &[Link], snapshot: &[Section]| {
            let mut rows =
                review_rows(&html, std::slice::from_ref(&clause), links, snapshot).unwrap();
            assert_eq!(rows.len(), 1);
            rows.remove(0)
        };
        let new = rows(&[], &[]);
        assert_eq!(new[2], "new");
        assert_eq!(new[6..], ["Steed", "src/carry.rs#drop", ""]);
        let changed = rows(&[drop_link()], &[section()]);
        assert_eq!([&changed[2], &changed[8]], ["changed", ""]);
        let sha256 = inventory(&html).unwrap()[0][2].clone();
        let current = rows(
            &[drop_link()],
            &[Section {
                sha256,
                ..section()
            }],
        );
        assert_eq!([&current[2], &current[8]], ["current", "cargo::drop"]);
    }
}
