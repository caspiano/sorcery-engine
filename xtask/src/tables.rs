//! The tab-separated registers in spec/.
use crate::files::{ROOT, read};
use anyhow::{Context, Result};
use regex::Regex;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{path::Path, sync::LazyLock};

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Clause {
    pub card: String,
    pub hook: String,
    pub ordinal: String,
    pub route: String,
    pub source: String,
    pub handler: String,
    pub source_sha256: String,
    pub scenarios: String,
    pub external_scenarios: String,
}

impl Clause {
    pub fn key(&self) -> (&str, &str, &str) {
        (&self.card, &self.hook, &self.ordinal)
    }

    /// Whether the clause names engine code, as opposed to an inert builder exception.
    pub fn is_routed(&self) -> bool {
        matches!(self.route.as_str(), "Native" | "Program")
    }
}

#[derive(Debug, Deserialize)]
pub struct Scenario {
    pub suite: String,
    pub test: String,
}

impl Scenario {
    pub fn name(&self) -> String {
        format!("{}::{}", self.suite, self.test)
    }
}

#[derive(Debug, Deserialize)]
pub struct Action {
    pub variant: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Issue {
    pub item: String,
    pub commit: String,
    pub scope: String,
    pub scenarios: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Section {
    pub section: String,
    pub url: String,
    pub sha256: String,
    pub diagrams: String,
    pub blocks: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Link {
    pub section: String,
    pub block: String,
    pub evidence: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Review {
    pub section: String,
    pub blocks: String,
    pub status: String,
    pub scope: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Faq {
    pub id: String,
    pub cards: String,
    pub updated: String,
    pub accessed: String,
    pub sha256: String,
    pub status: String,
    pub evidence: String,
}

pub fn parse<T: DeserializeOwned>(text: &str) -> Result<Vec<T>> {
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(b'\t')
        .from_reader(text.as_bytes());
    Ok(reader.deserialize().collect::<csv::Result<_>>()?)
}

pub fn table<T: DeserializeOwned>(name: &str) -> Result<Vec<T>> {
    parse(&read(ROOT.join("spec").join(name))?).with_context(|| format!("Invalid table {name}"))
}

pub fn writer(path: &Path) -> Result<csv::Writer<std::fs::File>> {
    csv::WriterBuilder::new()
        .delimiter(b'\t')
        .from_path(path)
        .with_context(|| format!("Could not write {}", path.display()))
}

/// Whether the text is a real calendar date as YYYY-MM-DD. Such dates sort as text.
pub fn is_date(text: &str) -> bool {
    static DATE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^([0-9]{4})-([0-9]{2})-([0-9]{2})$").unwrap());
    let Some(parts) = DATE.captures(text) else {
        return false;
    };
    let [year, month, day] = [1, 2, 3].map(|part| parts[part].parse::<u32>().unwrap());
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        2 => 28 + u32::from(leap),
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return false,
    };
    year > 0 && (1..=days).contains(&day)
}

#[test]
fn dates_must_exist() {
    for date in ["2026-03-01", "2024-02-29", "2000-02-29"] {
        assert!(is_date(date), "{date}");
    }
    for date in [
        "",
        "2026-3-1",
        "2026-02-29",
        "1900-02-29",
        "2026-13-01",
        "2026-04-31",
        "2026-01-00",
        "2026-01-01T00",
    ] {
        assert!(!is_date(date), "{date}");
    }
}
