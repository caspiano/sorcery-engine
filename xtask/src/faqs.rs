//! Track the publisher's card FAQs, when each was read and what the engine does about it.
use crate::{
    codex::{documents, section_digest, text},
    files::{ROOT, read},
    official::Rulings,
    process::stdout,
    tables::{Faq, is_date, table, writer},
};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    process::Command,
};

const STATUSES: [&str; 5] = ["context", "open", "red", "tested", "unclear"];

#[derive(Debug, Default, PartialEq)]
struct Changes {
    new: Vec<String>,
    removed: Vec<String>,
    changed: Vec<String>,
}

/// The page of any card carries every FAQ. The digest ignores ordering and revisions.
fn published(html: &str) -> Result<Vec<Faq>> {
    documents(html, "faq")?
        .into_iter()
        .map(|(id, doc)| {
            let mut cards = doc["cards"]
                .as_array()
                .and_then(|cards| cards.iter().map(Value::as_str).collect::<Option<Vec<_>>>())
                .with_context(|| format!("Missing cards for FAQ {id}"))?;
            cards.sort();
            let wording = json!([field(&doc, "question")?, field(&doc, "answer")?]);
            Ok(Faq {
                cards: cards.join(","),
                updated: text(&doc, "_updatedAt")?.chars().take(10).collect(),
                sha256: section_digest(&wording),
                id,
                ..Faq::default()
            })
        })
        .collect()
}

fn field<'a>(doc: &'a Value, name: &str) -> Result<&'a Value> {
    doc.get(name).with_context(|| format!("Missing {name}"))
}

/// Date every FAQ as read today. New or reworded ones reopen, and lose nothing but their status.
fn refresh(rows: &[Faq], mut live: Vec<Faq>, accessed: &str) -> Result<(Vec<Faq>, Changes)> {
    ensure!(is_date(accessed), "Invalid access date {accessed:?}");
    let old: BTreeMap<_, _> = rows.iter().map(|row| (&row.id, row)).collect();
    let ids: BTreeSet<_> = live.iter().map(|faq| faq.id.clone()).collect();
    let mut changes = Changes {
        removed: old
            .keys()
            .filter(|id| !ids.contains(**id))
            .map(|id| id.to_string())
            .collect(),
        ..Changes::default()
    };
    live.sort_by(|a, b| (&a.cards, &a.id).cmp(&(&b.cards, &b.id)));
    for faq in &mut live {
        faq.accessed = accessed.to_owned();
        faq.status = "open".to_owned();
        let Some(before) = old.get(&faq.id) else {
            changes.new.push(faq.id.clone());
            continue;
        };
        faq.evidence = before.evidence.clone();
        if (&faq.cards, &faq.sha256) == (&before.cards, &before.sha256) {
            faq.status = before.status.clone();
        } else {
            changes.changed.push(faq.id.clone());
        }
    }
    changes.new.sort();
    changes.changed.sort();
    Ok((live, changes))
}

pub fn check_faqs(
    rows: &[Faq],
    rules: &Rulings,
    cases: &BTreeSet<String>,
    gaps: bool,
) -> Result<HashMap<&'static str, usize>> {
    let mut seen = HashSet::new();
    for row in rows {
        let id = &row.id;
        let refs: Vec<_> = row
            .evidence
            .split(',')
            .filter(|name| !name.is_empty())
            .collect();
        ensure!(
            seen.insert(id)
                && !row.cards.is_empty()
                && STATUSES.contains(&row.status.as_str())
                && row.sha256.len() == 64,
            "Invalid or duplicate FAQ {id}"
        );
        ensure!(
            is_date(&row.accessed) && is_date(&row.updated),
            "Invalid date for FAQ {id}"
        );
        ensure!(
            row.accessed >= row.updated,
            "FAQ {id} changed after it was read"
        );
        ensure!(
            row.status != "tested" || !refs.is_empty(),
            "FAQ {id} needs evidence"
        );
        for name in refs {
            ensure!(
                rules.0.contains_key(name) || cases.contains(name),
                "Unknown evidence {name} for FAQ {id}"
            );
        }
    }
    let count = |status| rows.iter().filter(|row| row.status == status).count();
    let counts = STATUSES.map(|status| (status, count(status)));
    if gaps {
        for row in rows {
            if ["open", "red", "unclear"].contains(&row.status.as_str()) {
                println!("{}\t{}\t{}", row.status, row.cards, row.id);
            }
        }
    }
    let oldest = rows
        .iter()
        .map(|row| row.accessed.as_str())
        .min()
        .unwrap_or("never");
    let summary: Vec<_> = counts
        .iter()
        .filter(|(_, count)| *count > 0)
        .map(|(status, count)| format!("{count} {status}"))
        .collect();
    println!(
        "Card FAQs: {} read, the oldest on {oldest}. {}.",
        rows.len(),
        summary.join(", ")
    );
    Ok(counts.into())
}

pub fn run(args: &[&str]) -> Result<()> {
    let (mut html, mut accessed, mut output) = (None, None, None);
    let mut args = args.iter().copied();
    while let Some(arg) = args.next() {
        let slot = match arg {
            "--accessed" => &mut accessed,
            "--write" => &mut output,
            _ if !arg.starts_with('-') && html.is_none() => {
                html = Some(arg);
                continue;
            }
            _ => bail!("Unexpected argument {arg}"),
        };
        *slot = Some(
            args.next()
                .with_context(|| format!("{arg} needs a value"))?,
        );
    }
    let html = html.context("Name the saved publisher card page")?;
    let accessed = match accessed {
        Some(date) => date.to_owned(),
        None => stdout(Command::new("date").arg("+%F"))?.0.trim().to_owned(),
    };
    let register = if ROOT.join("spec/faqs.tsv").exists() {
        table("faqs.tsv")?
    } else {
        Vec::new()
    };
    let (rows, changes) = refresh(&register, published(&read(html)?)?, &accessed)?;
    for (kind, ids) in [
        ("new", changes.new),
        ("removed", changes.removed),
        ("changed", changes.changed),
    ] {
        println!("{} {kind}", ids.len());
        for id in ids {
            println!("  {id}");
        }
    }
    if let Some(path) = output {
        let mut writer = writer(path.as_ref())?;
        for row in rows {
            writer.serialize(row)?;
        }
        writer.flush()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(faqs: &[Value]) -> String {
        let stream: String = faqs.iter().map(Value::to_string).collect();
        format!("self.__next_f.push([1,{}])", json!(stream))
    }

    fn faq(id: &str, answer: &str, updated: &str) -> Value {
        json!({"_createdAt": "date", "_type": "faq", "_id": id, "_updatedAt": format!("{updated}T00:00:00Z"),
               "cards": ["zap", "bury"], "question": "May I?", "answer": answer})
    }

    #[test]
    fn a_reworded_faq_reopens_and_every_faq_gets_the_new_access_date() {
        let first = ["a", "b", "c"].map(|id| faq(id, "Yes", "2026-02-05"));
        let (mut rows, changes) =
            refresh(&[], published(&page(&first)).unwrap(), "2026-03-01").unwrap();
        assert_eq!(changes.new, ["a", "b", "c"]);
        for row in &mut rows {
            assert_eq!(row.cards, "bury,zap");
            row.status = "tested".into();
            row.evidence = "magic::zap".into();
        }
        let live = published(&page(&[
            faq("a", "Yes", "2026-04-01"),
            faq("b", "No", "2026-02-05"),
            faq("d", "Yes", "2026-02-05"),
        ]))
        .unwrap();
        let (rows, changes) = refresh(&rows, live, "2026-05-01").unwrap();
        let expected = Changes {
            new: vec!["d".into()],
            removed: vec!["c".into()],
            changed: vec!["b".into()],
        };
        assert_eq!(changes, expected);
        let states: Vec<_> = rows
            .iter()
            .map(|row| [&row.id, &row.status, &row.evidence, &row.accessed].map(String::as_str))
            .collect();
        assert_eq!(
            states,
            [
                ["a", "tested", "magic::zap", "2026-05-01"],
                ["b", "open", "magic::zap", "2026-05-01"],
                ["d", "open", "", "2026-05-01"],
            ]
        );
    }

    #[test]
    fn a_row_needs_known_evidence_and_an_access_date_no_older_than_its_text() {
        let live = published(&page(&[faq("a", "Yes", "2026-02-05")])).unwrap();
        let (rows, _) = refresh(&[], live, "2026-03-01").unwrap();
        let good = Faq {
            status: "tested".into(),
            evidence: "magic::zap".into(),
            ..rows[0].clone()
        };
        let cases = BTreeSet::from(["magic::zap".to_owned()]);
        let check = |rows: &[Faq]| check_faqs(rows, &Rulings::default(), &cases, false);
        assert_eq!(check(std::slice::from_ref(&good)).unwrap()["tested"], 1);
        for bad in [
            Faq {
                evidence: "".into(),
                ..good.clone()
            },
            Faq {
                evidence: "magic::missing".into(),
                ..good.clone()
            },
            Faq {
                status: "done".into(),
                ..good.clone()
            },
            Faq {
                accessed: "2026-01-01".into(),
                ..good.clone()
            },
            Faq {
                accessed: "2026-3-1".into(),
                ..good.clone()
            },
        ] {
            check(std::slice::from_ref(&bad)).expect_err(&format!("{bad:?}"));
        }
        check(&[good.clone(), good]).unwrap_err();
    }

    #[test]
    fn the_register_is_readable() {
        assert!(!table::<Faq>("faqs.tsv").unwrap().is_empty());
    }
}
