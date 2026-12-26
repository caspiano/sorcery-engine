use super::{Occurrence, Report};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

pub(crate) enum Query {
    All,
    Impact(String),
    Diff(std::path::PathBuf),
}

impl Query {
    pub fn run(self, report: &Report) {
        let out = std::io::stdout().lock();
        match self {
            Self::All => serde_json::to_writer(out, report),
            Self::Impact(key) => serde_json::to_writer_pretty(out, &report.impact(&key)),
            Self::Diff(path) => serde_json::to_writer_pretty(out, &report.diff(&path)),
        }
        .unwrap()
    }
}

fn join<'a, T: Ord + Copy>(
    keys: &std::collections::BTreeSet<T>,
    index: &'a BTreeMap<T, Vec<String>>,
) -> BTreeMap<T, &'a Vec<String>> {
    keys.iter()
        .filter_map(|k| index.get(k).map(|v| (*k, v)))
        .collect()
}

impl Report {
    fn impact(&self, needle: &str) -> Value {
        let mut out = BTreeMap::new();
        for (id, occ) in &self.occurrences {
            if id != needle && occ.ability.card != needle {
                continue;
            }
            let f = &occ.effects;
            out.insert(
                id,
                json!({
                    "effects":f,
                    "consumer":occ.ability.consumer,
                    "may_invalidate":join(&f.writes,&self.invalidated_by),
                    "may_be_invalidated_by":join(&f.depends_on,&self.writers),
                    "may_trigger":join(&f.emits,&self.listeners),
                    "may_be_triggered_by":join(&f.listens,&self.emitters)
                }),
            );
        }
        assert!(!out.is_empty(), "no such card or occurrence: {needle}");
        json!(out)
    }

    fn diff(&self, path: &Path) -> Value {
        #[derive(serde::Deserialize)]
        struct Snapshot {
            version: u8,
            occurrences: BTreeMap<String, Occurrence>,
        }
        let old: Snapshot =
            serde_json::from_slice(&std::fs::read(path).expect("missing analysis snapshot"))
                .expect("invalid analysis snapshot");
        assert_eq!(old.version, self.version, "incompatible analysis version");
        self.changes(&old.occurrences)
    }

    fn changes(&self, old: &BTreeMap<String, Occurrence>) -> Value {
        let added: Vec<_> = self
            .occurrences
            .keys()
            .filter(|k| !old.contains_key(*k))
            .collect();
        let removed: Vec<_> = old
            .keys()
            .filter(|k| !self.occurrences.contains_key(*k))
            .collect();
        let mut changed = BTreeMap::new();
        for (key, after) in &self.occurrences {
            let Some(before) = old.get(key) else { continue };
            // Scenario names and source file moves are evidence changes.
            let mut previous = before.ability.clone();
            previous.consumer.clone_from(&after.ability.consumer);
            previous.tests.clone_from(&after.ability.tests);
            if previous != after.ability
                || before.effects != after.effects
                || before.route != after.route
            {
                changed.insert(key, json!({"before":before,"after":after}));
            }
        }
        json!({"added":added,"removed":removed,"changed":changed})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::*;
    #[test]
    fn diff_keeps_operand_changes_and_ignores_evidence_moves() {
        let mut report = Report::default();
        let mut a = super::super::tests::ability(Op::Write(Resource::Power, Change::Add));
        a.terms[0].quantity = Some(Bounds {
            min: 1,
            max: Some(1),
        });
        report.insert(a.clone(), super::super::Route::Native);
        a.consumer = "moved".into();
        let mut next = Report::default();
        next.insert(a, super::super::Route::Native);
        assert_eq!(next.changes(&report.occurrences)["changed"], json!({}));
        let key = "Synthetic#Cast/0";
        next.occurrences.get_mut(key).unwrap().ability.terms[0].quantity = Some(Bounds {
            min: 2,
            max: Some(2),
        });
        assert!(next.changes(&report.occurrences)["changed"][key].is_object());
    }
}
