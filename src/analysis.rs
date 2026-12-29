//! Read-only semantic queries over a version 1 codegen `--analysis` report.
//!
//! Load the report from a matching build. No catalogue or report is embedded.
//! Impact describes possible dependencies, not legal plays or guaranteed outcomes.
//! In particular, absence from a conservative summary does not prove impossibility.

#[path = "../codegen/cycles.rs"]
pub mod cycles;
#[path = "../codegen/domain.rs"]
mod domain;
pub use domain::*;
#[path = "../codegen/paths.rs"]
mod paths;
pub use paths::{Condition, Outcome, Path as RulePath};

use serde::{Deserialize, Deserializer, Serialize, de};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    io::Read,
    marker::PhantomData,
};

/// How an occurrence is implemented.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Deserialize)]
pub enum Route {
    Native,
    Program,
    Inert,
    Characteristics,
}

/// A single printed instruction or a characteristics-only record.
#[derive(Debug, Deserialize)]
pub struct Occurrence {
    pub route: Route,
    pub ability: Ability,
    pub effects: EffectSummary,
    /// Known branch outcomes. A missing path list leaves control flow unspecified.
    #[serde(default)]
    pub paths: Vec<RulePath>,
}

/// One entry in the compiler's `--impact` output. Links point to occurrence IDs.
#[derive(Debug, Serialize)]
pub struct Impact<'a> {
    pub effects: &'a EffectSummary,
    pub consumer: &'a str,
    pub may_invalidate: BTreeMap<Resource, &'a [String]>,
    pub may_be_invalidated_by: BTreeMap<Resource, &'a [String]>,
    pub may_trigger: BTreeMap<Event, &'a [String]>,
    pub may_be_triggered_by: BTreeMap<Event, &'a [String]>,
}

type Index<K> = BTreeMap<K, Vec<String>>;

#[derive(Debug, Deserialize)]
struct Report {
    version: u8,
    #[serde(deserialize_with = "unique_map")]
    occurrences: BTreeMap<String, Occurrence>,
    #[serde(deserialize_with = "unique_map")]
    writers: Index<Resource>,
    #[serde(deserialize_with = "unique_map")]
    invalidated_by: Index<Resource>,
    #[serde(deserialize_with = "unique_map")]
    emitters: Index<Event>,
    #[serde(deserialize_with = "unique_map")]
    listeners: Index<Event>,
}

// Plain map deserialization silently overwrites duplicate occurrence or index keys.
fn unique_map<'de, K, V, D>(input: D) -> Result<BTreeMap<K, V>, D::Error>
where
    D: Deserializer<'de>,
    K: Ord + fmt::Debug + Deserialize<'de>,
    V: Deserialize<'de>,
{
    struct Unique<K, V>(PhantomData<(K, V)>);
    impl<'de, K, V> de::Visitor<'de> for Unique<K, V>
    where
        K: Ord + fmt::Debug + Deserialize<'de>,
        V: Deserialize<'de>,
    {
        type Value = BTreeMap<K, V>;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a map with unique keys")
        }
        fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut entries = BTreeMap::new();
            while let Some((key, value)) = map.next_entry::<K, V>()? {
                if entries.contains_key(&key) {
                    return Err(de::Error::custom(format!("duplicate key {key:?}")));
                }
                entries.insert(key, value);
            }
            Ok(entries)
        }
    }
    input.deserialize_map(Unique(PhantomData))
}

/// A validated snapshot. Occurrence IDs have the form `Card name#Hook/ordinal`,
/// or `Card name#-` for characteristics.
#[derive(Debug, Deserialize)]
#[serde(try_from = "Report")]
pub struct Analysis {
    report: Report,
    readers: Index<Resource>,
}

impl Analysis {
    /// Read and validate JSON. Buffer file handles for efficient streaming.
    pub fn from_reader(reader: impl Read) -> serde_json::Result<Self> {
        serde_json::from_reader(reader)
    }

    /// Read and validate JSON already held in memory.
    pub fn from_slice(json: &[u8]) -> serde_json::Result<Self> {
        serde_json::from_slice(json)
    }

    pub fn version(&self) -> u8 {
        self.report.version
    }

    pub fn occurrences(&self) -> &BTreeMap<String, Occurrence> {
        &self.report.occurrences
    }

    pub fn occurrence(&self, id: &str) -> Option<&Occurrence> {
        self.occurrences().get(id)
    }

    /// All occurrences of this exact card name in occurrence ID order.
    pub fn card<'a>(
        &'a self,
        name: &str,
    ) -> impl Iterator<Item = (&'a str, &'a Occurrence)> + use<'a> {
        let prefix = format!("{name}#");
        self.occurrences()
            .range(prefix.clone()..)
            .take_while(move |(id, _)| id.starts_with(&prefix))
            .map(|(id, row)| (id.as_str(), row))
    }

    /// Includes implicit mutation inputs such as the previous value of a counter.
    pub fn readers(&self, resource: Resource) -> &[String] {
        lookup(&self.readers, resource)
    }

    pub fn writers(&self, resource: Resource) -> &[String] {
        lookup(&self.report.writers, resource)
    }

    /// Persistent or linked effects that depend on this resource.
    pub fn invalidated_by(&self, resource: Resource) -> &[String] {
        lookup(&self.report.invalidated_by, resource)
    }

    pub fn emitters(&self, event: Event) -> &[String] {
        lookup(&self.report.emitters, event)
    }

    pub fn listeners(&self, event: Event) -> &[String] {
        lookup(&self.report.listeners, event)
    }

    /// Potential feedback in layered effects. A cycle can be harmless if a
    /// read uses an earlier snapshot or guards cannot hold simultaneously.
    pub fn layer_cycles(&self) -> Vec<cycles::LayerCycle<&str>> {
        cycles::layer_cycles(self.occurrences().iter().map(|(id, row)| (id.as_str(), &row.ability)))
    }

    /// Direct links in both directions for a card name or full occurrence ID.
    /// Unknown selectors return an empty map. Links retain the report's order.
    pub fn impact(&self, selector: &str) -> BTreeMap<&str, Impact<'_>> {
        let name = selector.split_once('#').map_or(selector, |(name, _)| name);
        self.card(name)
            .filter(|(id, _)| selector == name || *id == selector)
            .map(|(id, row)| {
                let f = &row.effects;
                let impact = Impact {
                    effects: f,
                    consumer: &row.ability.consumer,
                    may_invalidate: join(&f.writes, &self.report.invalidated_by),
                    may_be_invalidated_by: join(&f.depends_on, &self.report.writers),
                    may_trigger: join(&f.emits, &self.report.listeners),
                    may_be_triggered_by: join(&f.listens, &self.report.emitters),
                };
                (id, impact)
            })
            .collect()
    }
}

fn lookup<K: Ord>(index: &Index<K>, key: K) -> &[String] {
    index.get(&key).map_or(&[], Vec::as_slice)
}

fn join<'a, K: Ord + Copy>(keys: &BTreeSet<K>, index: &'a Index<K>) -> BTreeMap<K, &'a [String]> {
    keys.iter()
        .filter_map(|key| index.get(key).map(|ids| (*key, ids.as_slice())))
        .collect()
}

impl TryFrom<Report> for Analysis {
    type Error = String;

    fn try_from(report: Report) -> Result<Self, Self::Error> {
        if report.version != 1 {
            return Err(format!("unsupported analysis version {}", report.version));
        }
        let mut readers = Index::<Resource>::new();
        for (id, row) in &report.occurrences {
            report.validate_occurrence(id, row)?;
            for &resource in &row.effects.reads {
                readers.entry(resource).or_default().push(id.clone());
            }
        }
        report.check_index("writers", &report.writers, |f| &f.writes)?;
        report.check_index("invalidated_by", &report.invalidated_by, |f| &f.depends_on)?;
        report.check_index("emitters", &report.emitters, |f| &f.emits)?;
        report.check_index("listeners", &report.listeners, |f| &f.listens)?;
        Ok(Self { report, readers })
    }
}

impl Report {
    fn check_index<K: Copy + Ord + fmt::Debug>(
        &self,
        label: &str,
        index: &Index<K>,
        keys: impl Fn(&EffectSummary) -> &BTreeSet<K>,
    ) -> Result<(), String> {
        // Compiler insertion order need not be lexicographic. Validate membership
        // without sorting the report or accepting a duplicate in place of a link.
        let mut expected = BTreeMap::<K, BTreeSet<&str>>::new();
        for (id, row) in &self.occurrences {
            for &key in keys(&row.effects) {
                expected.entry(key).or_default().insert(id);
            }
        }
        for (key, ids) in index {
            let Some(mut missing) = expected.remove(key) else {
                return Err(format!("unexpected {label} key {key:?}"));
            };
            for id in ids {
                if !missing.remove(id.as_str()) {
                    return Err(format!(
                        "unexpected or duplicate {label} link {key:?} → {id}"
                    ));
                }
            }
            if let Some(id) = missing.first() {
                return Err(format!("missing {label} link {key:?} → {id}"));
            }
        }
        if let Some(key) = expected.keys().next() {
            return Err(format!("missing {label} key {key:?}"));
        }
        Ok(())
    }

    fn validate_occurrence(&self, id: &str, row: &Occurrence) -> Result<(), String> {
        let a = &row.ability;
        if a.card.trim().is_empty() || id.split_once('#') != Some((a.card.as_str(), a.key.as_str()))
        {
            return Err(format!("invalid occurrence ID {id}"));
        }
        let active = match (row.route, a.coverage) {
            (Route::Native | Route::Program, Coverage::Exact | Coverage::Conservative) => true,
            (Route::Inert, Coverage::Inert)
            | (Route::Characteristics, Coverage::Characteristics) => false,
            _ => return Err(format!("inconsistent route and coverage for {id}")),
        };
        let valid_key = if row.route == Route::Characteristics {
            a.key == "-"
        } else {
            a.key.split_once('/').is_some_and(|(hook, ordinal)| {
                !hook.is_empty()
                    && !ordinal.is_empty()
                    && ordinal.bytes().all(|b| b.is_ascii_digit())
            })
        };
        if !valid_key || (active && matches!(a.binding.as_str(), "" | "-" | "missing")) {
            return Err(format!("invalid key or binding for {id}"));
        }
        let mut guards = BTreeSet::new();
        for path in &row.paths {
            if !active || !guards.insert(path.when) {
                return Err(format!("invalid or duplicate guard {:?} on {id}", path.when));
            }
            if let Outcome::Continue(key) | Outcome::Schedule(key) = &path.outcome {
                let target = format!("{}#{key}", a.card);
                if target == id || !self.occurrences.get(&target).is_some_and(|other| {
                    matches!(other.route, Route::Native | Route::Program)
                        && other.ability.program == a.program
                }) {
                    return Err(format!("invalid continuation from {id} to {target}"));
                }
            }
        }
        if (active && !a.has_effect_body()) || (!active && !a.terms.is_empty()) {
            return Err(format!("invalid effect body for {id}"));
        }
        for term in &a.terms {
            if !term.valid_boundary() {
                return Err(format!("invalid exact operation for {id}"));
            }
            if !term.valid_input() {
                return Err(format!("invalid input scope or timing for {id}"));
            }
            if term.mode == Mode::Unknown
                || term.op == Op::Unknown
                || term.duration == Lifetime::Unknown
            {
                return Err(format!("unknown effect for {id}"));
            }
            if term
                .quantity
                .is_some_and(|q| q.max.is_some_and(|max| max < q.min))
            {
                return Err(format!("inverted quantity bounds for {id}"));
            }
            match (&term.application, term.op) {
                (None, _) | (Some(Application::Begin), Op::Write(..)) => {}
                (Some(Application::RequireSame { origin }), Op::Read(resource, _)) => {
                    let source = format!("{}#{origin}", a.card);
                    let valid = source != id
                        && self.occurrences.get(&source).is_some_and(|from| {
                            from.ability.terms.iter().any(|t| {
                                t.application == Some(Application::Begin)
                                    && t.role == term.role
                                    && t.scope == term.scope
                                    && matches!(t.op, Op::Write(r, _) if r == resource)
                            })
                        });
                    if !valid {
                        return Err(format!("invalid application origin {source} for {id}"));
                    }
                }
                _ => return Err(format!("invalid application for {id}")),
            }
        }
        let mut summary = a.effect_summary();
        // Earlier v1 reports conservatively assigned every read to any persistent
        // result. Accept that specific summary, with its matching reverse index.
        if summary.depends_on != row.effects.depends_on
            && !a.terms.iter().any(|t| t.local_read)
            && summary.durations.iter().any(|d| matches!(d, Lifetime::Continuous | Lifetime::SourcePresent))
        {
            summary.depends_on.extend(&summary.reads);
        }
        if summary != row.effects {
            return Err(format!("inconsistent effect summary for {id}"));
        }
        Ok(())
    }
}
