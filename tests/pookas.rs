#![cfg(feature = "serde")]

use sorcery_engine::session::Player;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::observation::{RandomSelection, observe, observe_for_policy};
use sorcery_engine::ecs::random_tape::{RandomDraw, RandomTape, TapeMode};
use sorcery_engine::ecs::snapshot::{attempt, attempt_with_tape, capture, capture_death_parity};
use sorcery_engine::effects::{NoopRegistry, deal_damage_to_unit_id, summon_token_at};
use sorcery_engine::engine::{
    Action, DeckSpec, check_state_based, create_game_in_format,
};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn seed_samples(state: &GameState, count: usize) -> Vec<RandomDraw> {
    let mut state = state.clone();
    (0..count)
        .map(|_| {
            let seed_before = state.seed;
            let sample = state.next_rand();
            RandomDraw {
                seed_before,
                seed_after: state.seed,
                sample,
            }
        })
        .collect()
}

fn realm(hand: &[CardId]) -> (GameState, u16) {
    let deck = || DeckSpec {
        avatar: card("Avatar of Earth"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    };
    let mut state = create_game_in_format(
        [deck(), deck()],
        1,
        0,
        GameFormat::Constructed,
    );
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, slot) in state.sites.iter_mut().enumerate() {
        *slot = Some(Site::played(card("Valley"), 0, sq as u8));
    }
    state.players[1].hand.extend(hand.iter().copied());
    let pookas = summon_token_at(&mut state, "Pookas", 0, 3, Region::Surface).unwrap();
    deal_damage_to_unit_id(&mut state, pookas, 10);
    (state, pookas)
}

#[test]
fn pookas_without_an_override_rolls_once_for_a_nonempty_hand() {
    let hand = [card("Valley"), card("Bone Spear")];
    for hand in [hand.as_slice(), &[]] {
        let (mut state, pookas) = realm(hand);
        let samples = seed_samples(&state, usize::from(!hand.is_empty()));
        let seed = state.seed;
        check_state_based(&mut state);
        assert!(!state.has_pending_response());
        assert!(state.unit_index(pookas).is_none());
        if let [draw] = samples.as_slice() {
            let picked = (draw.sample >> 31) as usize;
            assert_eq!(state.seed, draw.seed_after);
            assert_eq!(state.players[1].cemetery.as_slice(), &[hand[picked]]);
            assert_eq!(state.players[1].hand.as_slice(), &[hand[1 - picked]]);
        } else {
            assert_eq!(state.seed, seed);
            assert!(state.players[1].cemetery.is_empty());
        }
    }
}

#[test]
fn pookas_tapes_lucky_charm_before_settling_the_death_wave() {
    let hand = [card("Valley"), card("Bone Spear")];
    let [first, replay] = [(); 2].map(|()| {
        let (mut state, pookas) = realm(&hand);
        let pigs = summon_token_at(&mut state, "Muddy Pigs", 0, 4, Region::Surface).unwrap();
        deal_damage_to_unit_id(&mut state, pigs, 10);
        let avatar_slot = state.unit_index(state.players[0].avatar_unit_id).unwrap();
        state.units[avatar_slot].life = 12;
        let avatar = *state.avatar_of(1).unwrap();
        let id = state.alloc_id();
        state.artifacts.push(Artifact {
            id,
            card: card("Lucky Charm"),
            owner: 1,
            controller: 1,
            sq: avatar.sq,
            region: avatar.region,
            carried_by: Some(avatar.id),
            tapped: false,
            facing: 0,
        });
        check_state_based(&mut state);
        let order = Action::OrderDeathrite { unit_id: pookas };
        assert!(expand_actions_with(&state, 0, &NoopRegistry).contains(&order));

        let mut seeded = state.clone();
        let natural = attempt(&mut seeded, 0, 0, order, &NoopRegistry);
        let mut samples = seed_samples(&state, 2);
        let verified = attempt_with_tape(
            &mut state.clone(),
            0,
            0,
            order,
            &NoopRegistry,
            RandomTape::new(TapeMode::Verify, samples.clone()),
        )
        .unwrap();
        assert_eq!(verified, natural);
        samples[0].sample = 0;
        samples[1].sample = u32::MAX;
        let seed_after = samples[1].seed_after;
        let opening = attempt_with_tape(
            &mut state,
            0,
            0,
            order,
            &NoopRegistry,
            RandomTape::new(TapeMode::Supply, samples),
        )
        .unwrap();
        assert_eq!(opening["boundary"], "waiting");
        assert_eq!(state.players[1].hand.as_slice(), &hand);
        assert_eq!(state.avatar_of(0).unwrap().life, 12);
        assert!(state.unit_index(pookas).is_some());
        assert!(state.unit_index(pigs).is_some());

        let choices = [0, 1].map(|outcome| Action::ChooseRandomOutcome { outcome });
        assert_eq!(expand_actions_with(&state, 1, &NoopRegistry), choices);
        assert!(expand_actions_with(&state, 0, &NoopRegistry).is_empty());
        let chooser = 1u8.try_into().unwrap();
        let view = observe_for_policy(&state, chooser, &NoopRegistry);
        assert_eq!(view.visible_choices, choices);
        let decision = view.random.unwrap();
        assert_eq!(decision.source, card("Pookas"));
        assert_eq!(decision.controller, Player::P0);
        assert_eq!(
            decision
                .options
                .iter()
                .map(|option| option.selection)
                .collect::<Vec<_>>(),
            [0, 1].map(|hand_idx| RandomSelection::OwnDiscard { hand_idx })
        );
        assert!(observe(&state, chooser, &NoopRegistry).random.is_none());
        assert!(
            observe_for_policy(&state, 0u8.try_into().unwrap(), &NoopRegistry)
                .random
                .is_none()
        );
        let waiting = capture(&state);
        assert!(waiting["random_prompt"].is_null());
        let driver = &waiting["death_flow"]["frames"]["driver"];
        let [wave, random] = driver["stack"].as_array().unwrap().as_slice() else {
            panic!("expected a Deathrite wave and its discard child");
        };
        assert_eq!(wave["slot"]["fields"], random["id"]);
        assert_eq!(random["payload"]["fields"]["variant"], "Pookas");
        assert_eq!(driver["decision"]["owner"], random["id"]);
        assert_eq!(driver["decision"]["player"], 1);
        for (player, action) in [
            (0, choices[0]),
            (1, Action::ChooseRandomOutcome { outcome: 2 }),
        ] {
            let refused = attempt(&mut state, 1, player, action, &NoopRegistry);
            assert_eq!(refused["result"]["variant"], "Refused");
            assert!(refused["random"].as_array().unwrap().is_empty());
            assert_eq!(capture(&state), waiting);
        }

        let branches = choices.map(|action| {
            let Action::ChooseRandomOutcome { outcome } = action else {
                unreachable!()
            };
            let picked = usize::from(outcome);
            let mut branch = state.clone();
            let resolved = attempt_with_tape(
                &mut branch,
                1,
                1,
                action,
                &NoopRegistry,
                RandomTape::new(TapeMode::Supply, vec![]),
            )
            .unwrap();
            assert_eq!(resolved["result"]["variant"], "Advanced");
            assert_eq!(branch.seed, seed_after);
            assert_eq!(branch.players[1].hand.as_slice(), &[hand[1 - picked]]);
            assert_eq!(branch.players[1].cemetery.as_slice(), &[hand[picked]]);
            assert_eq!(branch.avatar_of(0).unwrap().life, 15);
            assert!(branch.unit_index(pookas).is_none());
            assert!(branch.unit_index(pigs).is_none());
            assert!(!branch.has_pending_response());
            (capture_death_parity(&branch), resolved["events"].clone())
        });
        assert_eq!(capture(&state), waiting);
        (
            capture_death_parity(&state),
            opening["events"].clone(),
            branches,
        )
    });
    assert_eq!(first, replay);

}

#[test]
fn pookas_black_cat_exposes_only_card_kinds_and_tapes_the_discard() {
    let hands = [
        [card("Bone Spear"), card("Valley"), card("Active Volcano")],
        [card("Firebolts"), card("River of Flame"), card("Valley")],
    ];
    let watched = hands.map(|hand| {
        let (mut state, pookas) = realm(&hand);
        summon_token_at(&mut state, "Black Cat", 0, 4, Region::Surface).unwrap();
        let before = state.seed;
        check_state_based(&mut state);
        assert_eq!(state.seed, before);
        assert_eq!(state.action_player(), 0);
        assert_eq!(
            expand_actions_with(&state, 0, &NoopRegistry),
            [
                Action::ChooseRandomDiscardKind { site: true },
                Action::ChooseRandomDiscardKind { site: false },
            ]
        );
        let live = observe_for_policy(&state, 0u8.try_into().unwrap(), &NoopRegistry);
        let decision = live.random.as_ref().unwrap();
        assert_eq!(
            decision
                .options
                .iter()
                .map(|option| option.selection)
                .collect::<Vec<_>>(),
            [true, false].map(|site| RandomSelection::DiscardKind { site })
        );
        assert!(
            observe_for_policy(&state, 1u8.try_into().unwrap(), &NoopRegistry)
                .random
                .is_none()
        );
        let snapshot = |s: &GameState| (capture(s), expand_actions_with(s, 0, &NoopRegistry),
            [0, 1].map(|p| observe(s, p.try_into().unwrap(), &NoopRegistry)));
        let waiting = snapshot(&state);
        let site = Action::ChooseRandomDiscardKind { site: true };
        let wrong = attempt(&mut state, 0, 1, site, &NoopRegistry);
        assert_eq!(wrong["result"]["variant"], "Refused");
        assert!(wrong["random"].as_array().unwrap().is_empty());
        assert_eq!(snapshot(&state), waiting);
        let refused = attempt(
            &mut state,
            0,
            0,
            Action::ChooseRandomOutcome { outcome: 2 },
            &NoopRegistry,
        );
        assert_eq!(refused["result"]["variant"], "Refused");
        assert!(refused["random"].as_array().unwrap().is_empty());
        assert_eq!(snapshot(&state), waiting);
        let replay = || {
            let mut branch = state.clone();
            let reply = attempt(&mut branch, 1, 0, site, &NoopRegistry);
            assert_eq!(reply["random"].as_array().unwrap().len(), 1);
            (reply, snapshot(&branch), branch.next_rand())
        };
        assert_eq!(replay(), replay());
        let mut samples = seed_samples(&state, 1);
        samples[0].sample = u32::MAX;
        attempt_with_tape(
            &mut state,
            1,
            0,
            site,
            &NoopRegistry,
            RandomTape::new(TapeMode::Supply, samples),
        )
        .unwrap();
        assert_eq!(state.players[1].hand.as_slice(), &hand[..2]);
        assert_eq!(state.players[1].cemetery.as_slice(), &hand[2..]);
        assert!(state.unit_index(pookas).is_none());
        (live, refused["observations"][0].clone())
    });
    assert_eq!(watched[0], watched[1]);
}
