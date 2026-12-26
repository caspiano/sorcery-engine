//! Declaration order is part of the replay protocol.
use crate::dsl::cards;
use crate::dsl::sequence::*;

pub(crate) const SEQUENCES: &[Definition] = &[
    cards::Backstab!(sequence),
    cards::CorpseExplosion!(sequence),
    cards::DozmaryPool!(sequence),
    cards::FlankingManeuver!(sequence),
    cards::GraspingGround!(sequence),
    cards::HarpyonUrge!(sequence),
    cards::ImperialRoad!(sequence),
    cards::Joust!(sequence),
    cards::Knighthood!(sequence),
    cards::LeapAttack!(sequence),
    cards::LedAstray!(sequence),
    cards::Lure!(sequence),
    cards::Scatter!(sequence),
    cards::ShatterStrike!(sequence),
    cards::TacticalMove!(sequence),
    cards::TradeEncampment!(sequence),
    cards::WhirlingBlades!(sequence),
];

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
