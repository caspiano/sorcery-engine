//! Conservative layer dependencies. Connect each occurrence to the resources
//! it writes and each resource to its readers, without expanding card pairs.
use super::{Ability, Layer, Op, Resource};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// Occurrences and resources in one strongly connected component. This is
/// a review candidate. Its guards need not be satisfiable on the same board.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct LayerCycle<K> {
    pub occurrences: BTreeSet<K>,
    pub resources: BTreeSet<Resource>,
}

/// A dependency between two terms in one occurrence. Indices refer to
/// the ordered ability terms. Equal indices denote a read-modify-write.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd, Serialize)]
pub struct LayerDependency {
    pub input: usize,
    pub output: usize,
    pub reads: Resource,
    pub writes: Resource,
    pub layer: Layer,
}

impl Ability {
    /// Inputs that contribute to each layered write, before considering
    /// whether the board, guards or execution order permit feedback.
    pub fn layer_dependencies(&self) -> impl Iterator<Item = LayerDependency> + '_ {
        self.terms
            .iter()
            .enumerate()
            .filter_map(|(output, term)| {
                let layer = term.layer?;
                let writes = match term.op {
                    Op::Write(r, _) => [Some(r), None],
                    Op::Transfer(from, to) => [Some(from), Some(to)],
                    _ => return None,
                };
                Some((output, layer, writes))
            })
            .flat_map(move |(output, layer, writes)| {
                self.inputs_for(output).flat_map(move |(input, reads)| {
                    writes
                        .into_iter()
                        .flatten()
                        .map(move |writes| LayerDependency {
                            input,
                            output,
                            reads,
                            writes,
                            layer,
                        })
                })
            })
    }
}

/// Supply a unique ID for each occurrence. One graph node per output
/// keeps unrelated writes apart, including operations in the same layer.
pub fn layer_cycles<'a, K: Copy + Ord>(
    rows: impl IntoIterator<Item = (K, &'a Ability)>,
) -> Vec<LayerCycle<K>> {
    #[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
    enum Node<K> {
        State(Resource),
        Effect(K, usize),
    }
    use Node::*;
    let edges = rows.into_iter().flat_map(|(id, ability)| {
        ability.layer_dependencies().flat_map(move |d| {
            let effect = Effect(id, d.output);
            [(State(d.reads), effect), (effect, State(d.writes))]
        })
    });
    cyclic_components(edges)
        .into_iter()
        .map(|group| {
            let mut occurrences = BTreeSet::new();
            let mut resources = BTreeSet::new();
            for node in group {
                match node {
                    State(r) => {
                        resources.insert(r);
                    }
                    Effect(id, _) => {
                        occurrences.insert(id);
                    }
                }
            }
            LayerCycle {
                occurrences,
                resources,
            }
        })
        .collect()
}

/// Strongly connected components containing a cycle, including self-loops.
/// Walk both graphs iteratively so a long chain in a report cannot overflow
/// the call stack.
pub fn cyclic_components<K: Copy + Ord>(edges: impl IntoIterator<Item = (K, K)>) -> Vec<Vec<K>> {
    fn visit<K: Copy + Ord>(
        root: K,
        graph: &BTreeMap<K, BTreeSet<K>>,
        seen: &mut BTreeSet<K>,
        order: &mut Vec<K>,
    ) {
        let mut stack = vec![(root, false)];
        while let Some((node, done)) = stack.pop() {
            if done {
                order.push(node);
            } else if seen.insert(node) {
                stack.push((node, true));
                if let Some(adjacent) = graph.get(&node) {
                    stack.extend(adjacent.iter().rev().map(|&to| (to, false)));
                }
            }
        }
    }
    let mut forward = BTreeMap::<K, BTreeSet<K>>::new();
    let mut reverse = BTreeMap::<K, BTreeSet<K>>::new();
    for (from, to) in edges {
        forward.entry(from).or_default().insert(to);
        reverse.entry(to).or_default().insert(from);
    }
    let mut seen = BTreeSet::new();
    let mut order = Vec::new();
    for &node in forward.keys() {
        visit(node, &forward, &mut seen, &mut order);
    }
    seen.clear();
    let mut result = Vec::new();
    for node in order.into_iter().rev() {
        if seen.contains(&node) {
            continue;
        }
        let mut group = Vec::new();
        visit(node, &reverse, &mut seen, &mut group);
        if group.len() > 1 || forward.get(&node).is_some_and(|to| to.contains(&node)) {
            group.sort_unstable();
            result.push(group);
        }
    }
    result
}
