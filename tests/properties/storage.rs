//! The same draw must select the same physical object after a storage permutation.
use crate::table::{Scenario, act, offers, piece, same, settle, view};
use sorcery_engine::cards::card_by_name;
use sorcery_engine::engine::{Action, Activation};
use sorcery_engine::state::GameState;
use std::collections::HashSet;

fn same_after_roll(mut start: GameState, action: impl Fn(&GameState) -> Option<Action>) {
    let mut outcomes = HashSet::new();
    for seed in 0..16 {
        start.seed = seed;
        let mut left = start.clone();
        let mut right = start.clone();
        right.units.as_mut_slice().reverse();
        right.artifacts.as_mut_slice().reverse();
        start.next_rand();
        for state in [&mut left, &mut right] {
            settle(state);
            if let Some(action) = action(state) {
                assert!(offers(state, state.action_player()).contains(&action));
                act(state, action).unwrap();
            }
            assert_eq!(
                state.seed,
                start.seed,
                "expected exactly one draw, next choices {:?}",
                offers(state, state.action_player())
            );
        }
        let result = view(&left);
        same("storage changed a sampled object", &result, &view(&right)).unwrap();
        outcomes.insert(result);
    }
    assert_eq!(outcomes.len(), 2, "both objects must be selectable");
}

// Reduced from PROPTEST_RNG_SEED=20261235, order 467268790734859781.
#[test]
fn storage_order_cannot_change_which_artifact_vandal_imp_destroys() {
    let game = Scenario::plain(vec![
        piece("Vandal Imp", 0, 11),
        piece("Four Waters of Paradise", 0, 12),
        piece("Lance", 0, 8),
    ]);
    super::storage_order_changes_nothing(&Scenario {
        order: 467_268_790_734_859_781,
        ..game.clone()
    })
    .unwrap();
    same_after_roll(game.build(), |_| None);
}

#[test]
fn storage_order_cannot_redirect_lightning_bolt() {
    let mut game = Scenario::plain(vec![piece("Brown Bears", 1, 7), piece("Brown Bears", 1, 7)]);
    game.hands[0].push(card_by_name("Lightning Bolt").unwrap());
    same_after_roll(game.build(), |state| {
        Some(Action::CastMagic {
            hand_idx: 0,
            caster_id: state.players[0].avatar_unit_id,
            target_sq: Some(7),
            target_unit: None,
        })
    });
}

#[test]
fn storage_order_cannot_redirect_nimbus_jinn() {
    let mut game = Scenario::plain(vec![
        piece("Nimbus Jinn", 0, 7),
        piece("Brown Bears", 1, 7),
        piece("Brown Bears", 1, 7),
    ]);
    game.hands[0].push(card_by_name("Zap!").unwrap());
    same_after_roll(game.build(), |state| {
        let id = state
            .units
            .iter()
            .find(|u| u.card.def().name == "Nimbus Jinn")
            .unwrap()
            .id;
        Some(Action::activate(id, Activation::Discard { hand_idx: 0 }))
    });
}

#[test]
fn storage_order_keeps_the_crave_golems_target_and_path_together() {
    use sorcery_engine::{effects::summon_token_at, grid::Region};
    let mut state = Scenario::plain(vec![
        piece("Field Laborers", 0, 6),
        piece("Field Laborers", 0, 8),
    ])
    .build();
    // The artifact is an Automaton, so it enters as a unit.
    summon_token_at(&mut state, "Crave Golem", 1, 7, Region::Surface).unwrap();
    same_after_roll(state, |_| Some(Action::EndTurn));
}
