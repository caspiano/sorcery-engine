//! Validate the official-source register against executable engine clauses.
use crate::{
    files::{ROOT, read},
    tables::{Clause, is_date},
};
use anyhow::{Result, ensure};
use regex::Regex;
use serde::{
    Deserialize, Deserializer,
    de::{Error, MapAccess, Visitor},
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fmt,
};

/// A card, hook, ordinal and the scenario that exercises it.
pub type Example = (String, String, u32, String);

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ruling {
    pub source: String,
    pub section: String,
    pub reviewed: String,
    pub decision: String,
    pub examples: Vec<Example>,
}

#[derive(Debug, Default)]
pub struct Rulings(pub BTreeMap<String, Ruling>);

/// An ordinary map keeps the last of two rulings that share a key.
impl<'de> Deserialize<'de> for Rulings {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Unique;
        impl<'de> Visitor<'de> for Unique {
            type Value = Rulings;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("rulings with distinct keys")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Rulings, M::Error> {
                let mut rules = BTreeMap::new();
                while let Some((key, rule)) = map.next_entry::<String, Ruling>()? {
                    if rules.contains_key(&key) {
                        return Err(M::Error::custom(format!("Duplicate ruling key {key}")));
                    }
                    rules.insert(key, rule);
                }
                Ok(Rulings(rules))
            }
        }
        deserializer.deserialize_map(Unique)
    }
}

pub fn load_rulings(clauses: &[Clause]) -> Result<Rulings> {
    let rules: Rulings = serde_json::from_str(&read(ROOT.join("spec/rulings.json"))?)?;
    check_rulings(&rules, clauses)?;
    Ok(rules)
}

fn check_rulings(rules: &Rulings, clauses: &[Clause]) -> Result<()> {
    let routes: HashMap<_, Vec<_>> = clauses
        .iter()
        .filter(|row| row.is_routed())
        .map(|row| (row.key(), row.scenarios.split(',').collect()))
        .collect();
    let name = Regex::new("^[a-z][a-z0-9_]*$")?;
    let official = Regex::new("^https://sorcerytcg\\.com/+[^/?#]")?;
    ensure!(!rules.0.is_empty(), "Expected official rulings");
    for (key, rule) in &rules.0 {
        ensure!(
            name.is_match(key) && !rule.examples.is_empty(),
            "Check ruling name and examples for {key}"
        );
        for (field, value) in [
            ("source", &rule.source),
            ("section", &rule.section),
            ("reviewed", &rule.reviewed),
            ("decision", &rule.decision),
        ] {
            ensure!(!value.trim().is_empty(), "Missing {field} for {key}");
        }
        ensure!(
            official.is_match(&rule.source),
            "Link the official source for {key}"
        );
        ensure!(is_date(&rule.reviewed), "Invalid review date for {key}");
        let mut seen = HashSet::new();
        for example in &rule.examples {
            let (card, hook, ordinal, scenario) = example;
            ensure!(
                routes
                    .get(&(card.as_str(), hook.as_str(), ordinal.to_string().as_str()))
                    .is_some_and(|scenarios| scenarios.contains(&scenario.as_str())),
                "{key}: no executable {card} {hook} {ordinal} example {scenario}"
            );
            ensure!(seen.insert(example), "{key}: duplicate example {scenario}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULE: &str = r#"{"source": "https://sorcerytcg.com/codex/id", "section": "Carry",
        "reviewed": "2026-03-01", "decision": "Drop it.", "examples": [["Steed", "Static", 0, "cargo::drop"]]}"#;

    fn check(text: &str) -> Result<()> {
        let clause = Clause {
            card: "Steed".into(),
            hook: "Static".into(),
            ordinal: "0".into(),
            route: "Native".into(),
            scenarios: "cargo::pick_up,cargo::drop".into(),
            ..Clause::default()
        };
        check_rulings(&serde_json::from_str(text)?, &[clause])
    }

    #[test]
    fn rulings_need_distinct_keys_known_fields_and_executable_examples() {
        check(&format!("{{\"carry\": {RULE}}}")).unwrap();
        for (from, to) in [
            ("\"Drop it.\"", "\" \""),
            ("\"Drop it.\"", "1"),
            ("\"decision\"", "\"note\""),
            ("sorcerytcg.com/codex/id", "sorcerytcg.com/"),
            ("sorcerytcg.com", "example.com"),
            ("2026-03-01", "2026-02-30"),
            ("cargo::drop", "cargo::missing"),
            (", 0,", ", \"0\","),
            (", 0,", ", 1,"),
            (
                "[[\"Steed\"",
                "[[\"Steed\", \"Static\", 0, \"cargo::drop\"], [\"Steed\"",
            ),
        ] {
            let broken = RULE.replace(from, to);
            assert_ne!(broken, RULE);
            check(&format!("{{\"carry\": {broken}}}")).expect_err(&broken);
        }
        for text in [
            "{}".to_owned(),
            format!("{{\"Carry\": {RULE}}}"),
            format!("{{\"carry\": {RULE}, \"carry\": {RULE}}}"),
        ] {
            check(&text).expect_err(&text);
        }
    }
}
