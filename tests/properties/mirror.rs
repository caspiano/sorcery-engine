//! Compare the result of the same draw, or the same choice of outcome.
use crate::table::{CARDS, Piece, Scenario, Verdict, act, piece, same, seen_by, settle};
use sorcery_engine::cards::card_by_name;
use sorcery_engine::ecs::observation::{RandomDecision, RandomSelection, observe_for_policy};
use sorcery_engine::engine::Action;
use sorcery_engine::grid::NUM_SQUARES;
use sorcery_engine::state::GameState;
use std::collections::HashSet;

fn outcome_menu(state: &GameState) -> Result<Option<RandomDecision>, String> {
    if state.pending_random_source().is_none() {
        return Ok(None);
    }
    let seat = state.action_player().try_into().unwrap();
    let view = observe_for_policy(state, seat, &*CARDS);
    // A child decision may be in front of a suspended random prompt.
    if view.random.is_none()
        && view.visible_choices.iter().any(|action| {
            matches!(
                action,
                Action::ChooseRandomOutcome { .. } | Action::ChooseRandomDiscardKind { .. }
            )
        })
    {
        return Err("a random response lacks its visible outcome".into());
    }
    Ok(view.random)
}

fn mirrored(selection: RandomSelection, mine: &GameState, theirs: &GameState) -> RandomSelection {
    use RandomSelection::*;
    let turn = |sq| (NUM_SQUARES - 1) as u8 - sq;
    match selection {
        Site { sq } => Site { sq: turn(sq) },
        Square { sq } => Square { sq: turn(sq) },
        Cemetery { owner, index, card } => Cemetery {
            owner: owner.opponent(),
            index,
            card,
        },
        // The scenario allocates Avatars in seat order and other pieces in
        // the same physical order on both boards.
        Unit { id } => Unit {
            id: mine
                .players
                .iter()
                .position(|p| p.avatar_unit_id == id)
                .map_or(id, |seat| theirs.players[1 - seat].avatar_unit_id),
        },
        DieFace { .. }
        | OwnSpell { .. }
        | BlindSpell { .. }
        | OwnDiscard { .. }
        | DiscardKind { .. }
        | Artifact { .. }
        | Spell { .. }
        | Mutation { .. } => selection,
    }
}

fn compare_views(mine: &GameState, theirs: &GameState) -> Result<Vec<(Action, Action)>, String> {
    if mine.seed != theirs.seed {
        return Err(format!(
            "random cursors differ: {} and {}",
            mine.seed, theirs.seed
        ));
    }
    if mine.turn != theirs.turn
        || mine.active_player == theirs.active_player
        || mine.action_player() == theirs.action_player()
        || mine.action_seat() == theirs.action_seat()
        || mine.winner != theirs.winner.map(|seat| 1 - seat)
    {
        return Err("the acting player or winner did not swap seats".into());
    }
    if mine.pending_random_source() != theirs.pending_random_source() {
        return Err("the two games await outcomes from different cards".into());
    }
    same(
        "the other player gets another game",
        &seen_by(mine, 0),
        &seen_by(theirs, 1),
    )?;
    let (first, second) = (outcome_menu(mine)?, outcome_menu(theirs)?);
    let (first, mut second) = match (first, second) {
        (None, None) => return Ok(vec![]),
        (Some(a), Some(b)) if a.source == b.source && a.controller != b.controller => (a, b),
        menus => return Err(format!("different random decisions: {menus:?}")),
    };
    // Outcome numbers can be square numbers, object IDs or ordinals in a
    // seat-ordered list. Match the visible selections, consuming each once.
    let mut pairs = Vec::new();
    for option in first.options {
        let target = mirrored(option.selection, mine, theirs);
        let index = second
            .options
            .iter()
            .position(|other| other.selection == target)
            .ok_or_else(|| {
                format!(
                    "{} lacks the reflected outcome {target:?}",
                    first.source.def().name
                )
            })?;
        pairs.push((option.action, second.options.swap_remove(index).action));
    }
    if !second.options.is_empty() {
        return Err(format!("extra random outcomes: {:?}", second.options));
    }
    Ok(pairs)
}

pub(super) fn compare(mine: &GameState, theirs: &GameState) -> Verdict {
    // Exercise every alternative in the current window. Check any further
    // response domain without expanding a tree of nested random effects.
    for (a, b) in compare_views(mine, theirs)? {
        let (mut left, mut right) = (mine.clone(), theirs.clone());
        act(&mut left, a)?;
        act(&mut right, b)?;
        compare_views(&left, &right)
            .map_err(|error| format!("{error}\n    after matching {a:?} with {b:?}"))?;
    }
    Ok(())
}

/// Setup marks are already reflected. Vary the following rolls across
/// scenarios and supply the same input to both settlements.
pub(super) fn settle_pair(game: &Scenario, seed: u32) -> [GameState; 2] {
    let mine = game.build();
    let other = game.mirrored(&mine);
    assert_eq!(
        mine.seed, other.seed,
        "setup consumed different random inputs"
    );
    [mine, other].map(|mut state| {
        state.seed = seed;
        settle(&mut state);
        state
    })
}

#[test]
fn mirrored_genesis_compares_the_destroyed_artifact_even_after_a_roll() {
    let game = Scenario::plain(vec![
        piece("Onyx Core", 0, 7),
        piece("Ruby Core", 1, 8),
        piece("Vandal Imp", 0, 6),
    ]);
    let mut survivors = HashSet::new();
    for seed in 0..8 {
        let [left, mut right] = settle_pair(&game, seed);
        assert_ne!(left.seed, seed);
        assert_eq!(left.artifacts.len(), 1);
        survivors.insert(left.artifacts[0].card);
        compare(&left, &right).unwrap();

        // Neither a different result nor an extra draw may escape comparison.
        let sq = right.artifacts[0].sq;
        right.artifacts[0].sq = 1;
        assert!(compare(&left, &right).is_err());
        right.artifacts[0].sq = sq;
        right.next_rand();
        assert!(compare(&left, &right).is_err());
    }
    assert_eq!(survivors.len(), 2);
}

#[test]
fn mirrored_extra_rolls_cover_distinct_choices_and_collapsed_duplicates() {
    let mut game = Scenario::plain(vec![
        piece("Pith Imp", 0, 6),
        Piece {
            carried: true,
            ..piece("Lucky Charm", 0, 6)
        },
    ]);
    game.hands[1] = ["Zap!", "Pond", "Firebolts"]
        .map(|s| card_by_name(s).unwrap())
        .to_vec();
    let mut counts = HashSet::new();
    for seed in 0..16 {
        let [left, right] = settle_pair(&game, seed);
        assert_ne!(left.seed, seed);
        let choices = compare_views(&left, &right).unwrap();
        counts.insert(choices.len());
        compare(&left, &right).unwrap();
        if choices.is_empty() {
            assert_eq!(left.players[1].hand.len(), 2);
        } else {
            assert_eq!(left.players[1].hand.len(), 3);
            assert_eq!(left.action_player(), 0);
        }
    }
    assert_eq!(counts, HashSet::from([0, 2]));
}

#[test]
fn mirrored_teleports_match_all_twenty_destinations_in_reverse_order() {
    let game = Scenario::plain(vec![
        piece("Headless Haunt", 1, 6),
        piece("Black Cat", 0, 12),
    ]);
    let [mut left, mut right] = settle_pair(&game, 41);
    for state in [&mut left, &mut right] {
        act(state, Action::EndTurn).unwrap();
    }
    let choices = compare_views(&left, &right).unwrap();
    assert_eq!(choices.len(), NUM_SQUARES);
    let choose = |outcome| Action::ChooseRandomOutcome { outcome };
    for sq in 0..NUM_SQUARES as u16 {
        assert!(choices.contains(&(choose(sq), choose(19 - sq))));
    }
    compare(&left, &right).unwrap();
}

#[test]
fn mirrored_raise_dead_matches_each_cemetery_slot_after_swapping_the_piles() {
    let mut game = Scenario::plain(vec![piece("Black Cat", 1, 12)]);
    game.hands[0].push(card_by_name("Raise Dead").unwrap());
    let [mut left, mut right] = settle_pair(&game, 5);
    for state in [&mut left, &mut right] {
        let active = usize::from(state.active_player);
        for name in ["Bosk Troll", "Foot Soldier"] {
            state.players[active]
                .cemetery
                .push(card_by_name(name).unwrap());
        }
        state.players[1 - active]
            .cemetery
            .push(card_by_name("Bosk Troll").unwrap());
        let caster_id = state.players[active].avatar_unit_id;
        act(
            state,
            Action::CastMagic {
                hand_idx: 0,
                caster_id,
                target_unit: None,
                target_sq: None,
            },
        )
        .unwrap();
    }
    // The two copies of Bosk Troll come from distinct owners. Slots within
    // one cemetery retain their order when that pile changes seats.
    let choose = |outcome| Action::ChooseRandomOutcome { outcome };
    let choices = compare_views(&left, &right).unwrap();
    assert_eq!(choices.len(), 3);
    for (a, b) in [(0, 1), (1, 2), (2, 0)] {
        assert!(choices.contains(&(choose(a), choose(b))));
    }
    compare(&left, &right).unwrap();
}
