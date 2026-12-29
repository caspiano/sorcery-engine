//! Declaration order is part of the replay protocol.
use crate::dsl::cards;
use crate::dsl::sequence::*;

cards::register! {
    pub(crate) SEQUENCES: Definition => sequence | on_cast | on_genesis;
}

#[test]
fn sequence_bindings_and_replay_labels_are_unique() {
    let mut instructions = std::collections::BTreeSet::new();
    let mut labels = std::collections::BTreeSet::new();
    for rule in SEQUENCES {
        assert!(
            instructions.insert((rule.kind(), rule.text)),
            "duplicate instruction: {}",
            rule.text
        );
        assert!(
            labels.insert(rule.replay),
            "duplicate replay label: {}",
            rule.replay
        );
    }
}
