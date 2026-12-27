use sorcery_engine::engine::Activation;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{NoopRegistry, deal_damage_to_unit_id, summon_token_at};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_without_hooks, check_state_based, create_game_in_format,
};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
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
        *slot = Some(Site::played(card("Stream"), 0, sq as u8));
    }
    state.players[0]
        .spellbook
        .extend([card("Zap!"), card("Firebolts"), card("Bone Spear")]);
    state
}

fn fish_action(state: &GameState, source: u16, salmon: u16) -> Action {
    expand_actions_with(state, 0, &NoopRegistry)
        .into_iter()
        .find(|action| {
            matches!(action, Action::ActivateAbility {
                source_id,
                ability: Activation::TapForRoll { grantor_id: target },
            }
            if *source_id == source && *target == salmon)
        })
        .expect("fishing offered for this Salmon")
}

#[test]
fn undamaged_zero_defence_survives_until_positive_damage() {
    let mut state = realm();
    let avatar = *state.avatar_of(0).unwrap();
    let salmon = card("Salmon of Knowledge");
    state.players[0].hand.push(salmon);
    apply_action_without_hooks(
        &mut state,
        0,
        Action::CastMinion {
            hand_idx: 0,
            sq: avatar.sq,
            region: Region::Underwater,
        },
    )
    .unwrap();
    let salmon = state
        .units
        .iter()
        .find(|unit| unit.card == salmon)
        .expect("0/0 Salmon survives its cast")
        .id;
    fish_action(&state, avatar.id, salmon);

    let weakened =
        summon_token_at(&mut state, "Field Laborers", 0, 4, Region::Surface).unwrap();
    let index = state.unit_index(weakened).unwrap();
    state.units[index].power_mod = -state.unit_defence(&state.units[index]) as i8;
    assert_eq!(state.unit_defence(&state.units[index]), 0);
    check_state_based(&mut state);
    assert!(state.unit_index(weakened).is_some());
    assert!(state.unit_index(salmon).is_some());
    for id in [weakened, salmon] {
        deal_damage_to_unit_id(&mut state, id, 1);
    }
    check_state_based(&mut state);
    assert!(state.unit_index(weakened).is_none());
    assert!(state.unit_index(salmon).is_none());
}

#[test]
fn fishing_requires_a_live_grant_and_an_eligible_tap() {
    let mut state = realm();
    let avatar = *state.avatar_of(0).unwrap();
    let salmon = summon_token_at(
        &mut state,
        "Salmon of Knowledge",
        0,
        avatar.sq,
        Region::Underwater,
    )
    .unwrap();
    let salmon_slot = state.unit_index(salmon).unwrap();
    let fisher =
        summon_token_at(&mut state, "Field Laborers", 0, avatar.sq, Region::Surface).unwrap();
    let fisher_slot = state.unit_index(fisher).unwrap();
    let minion_action = Action::activate(fisher, Activation::TapForRoll { grantor_id: salmon });
    assert!(!expand_actions_with(&state, 0, &NoopRegistry).contains(&minion_action));
    assert!(apply_action_without_hooks(&mut state, 0, minion_action).is_err());
    state.units[fisher_slot].entered_turn -= 1;
    state.units[fisher_slot].silenced = true;
    assert!(expand_actions_with(&state, 0, &NoopRegistry).contains(&minion_action));
    state.units[salmon_slot].silenced = true;
    assert!(!expand_actions_with(&state, 0, &NoopRegistry).contains(&minion_action));
    assert!(apply_action_without_hooks(&mut state, 0, minion_action).is_err());
    assert!(!state.units[fisher_slot].tapped);
    state.units[salmon_slot].silenced = false;
    apply_action_without_hooks(&mut state, 0, minion_action).unwrap();
    assert!(state.units[state.unit_index(fisher).unwrap()].tapped);
}

#[cfg(feature = "ecs-replay")]
mod replay {
    use super::*;
    use sorcery_engine::ecs::random_tape::{RandomDraw, RandomTape, TapeMode};
    use sorcery_engine::ecs::snapshot::{attempt, attempt_with_tape, capture, capture_death_parity};
    use sorcery_engine::state::Artifact;

    fn equip(state: &mut GameState, name: &str, player: u8) {
        let holder = *state.avatar_of(player).unwrap();
        let id = state.alloc_id();
        state.artifacts.push(Artifact {
            id,
            card: card(name),
            owner: player,
            controller: player,
            sq: holder.sq,
            region: holder.region,
            carried_by: Some(holder.id),
            tapped: false,
            facing: 0,
        });
    }

    fn sampled_die(state: &GameState, rolls: [u16; 2]) -> Vec<RandomDraw> {
        let mut state = state.clone();
        rolls
            .into_iter()
            .map(|roll| {
                let seed_before = state.seed;
                state.next_rand();
                let sample = (((u64::from(roll) * 2 - 1) << 32) / 40) as u32;
                RandomDraw {
                    seed_before,
                    seed_after: state.seed,
                    sample,
                }
            })
            .collect()
    }

    #[test]
    fn salmon_tapes_both_roll_branches_and_suspends_for_chains() {
        let [first, replay] = [(); 2].map(|()| {
            let mut state = realm();
            let avatar = *state.avatar_of(0).unwrap();
            let fish = |state: &mut GameState| {
                summon_token_at(
                    state,
                    "Salmon of Knowledge",
                    1,
                    avatar.sq,
                    Region::Underwater,
                )
                .unwrap()
            };
            let other = fish(&mut state);
            let salmon = fish(&mut state);
            let guards = [3, 4].map(|sq| {
                summon_token_at(&mut state, "Bosk Troll", 0, sq, Region::Surface).unwrap()
            });
            equip(&mut state, "Lucky Charm", 0);
            equip(&mut state, "Chains of Prometheus", 1);
            let activate = fish_action(&state, avatar.id, salmon);
            let invalid = Action::activate(salmon, Activation::TapForRoll { grantor_id: salmon });
            let before = capture(&state);
            let refused = attempt(&mut state, 0, 0, invalid, &NoopRegistry);
            assert_eq!(refused["result"]["variant"], "Refused");
            assert_eq!(capture(&state), before);

            let samples = sampled_die(&state, [13, 14]);
            let seed_after = samples[1].seed_after;
            let activation = attempt_with_tape(
                &mut state,
                0,
                0,
                activate,
                &NoopRegistry,
                RandomTape::new(TapeMode::Supply, samples),
            )
            .unwrap();
            assert_eq!(activation["boundary"], "waiting");
            assert!(state.avatar_of(0).unwrap().tapped);
            assert_eq!(state.players[0].spellbook.len(), 3);
            let choices = [13, 14].map(|outcome| Action::ChooseRandomOutcome { outcome });
            assert_eq!(expand_actions_with(&state, 0, &NoopRegistry), choices);
            let waiting = capture(&state);
            let pending = &waiting["random_prompt"];
            assert_eq!(pending["continuation"]["variant"], "Salmon");
            let choice = &pending["frame"]["driver"]["decision"];
            assert_eq!(choice["player"], 0);
            assert!(!choice["owner"].is_null());
            for (actor, action) in [
                (1, choices[0]),
                (0, Action::ChooseRandomOutcome { outcome: 20 }),
            ] {
                let refused = attempt(&mut state, 1, actor, action, &NoopRegistry);
                assert_eq!(refused["result"]["variant"], "Refused");
                assert!(refused["random"].as_array().unwrap().is_empty());
                assert_eq!(capture(&state), waiting);
            }

            let branch = |action| {
                let mut branch = state.clone();
                attempt_with_tape(
                    &mut branch,
                    1,
                    0,
                    action,
                    &NoopRegistry,
                    RandomTape::new(TapeMode::Supply, vec![]),
                )
                .unwrap();
                assert_eq!(branch.seed, seed_after);
                branch
            };
            let mut missed = branch(choices[0]);
            assert!(missed.unit_index(salmon).is_some());
            assert!(missed.players[0].hand.is_empty());
            assert!(!missed.has_pending_response());
            let after_miss = capture(&missed);
            assert!(apply_action_without_hooks(&mut missed, 0, activate).is_err());
            assert_eq!(capture(&missed), after_miss);
            let mut caught = branch(choices[1]);
            assert!(caught.unit_index(salmon).is_none());
            assert!(caught.unit_index(other).is_some());
            assert_eq!(
                caught.players[1].banished.as_slice(),
                &[card("Salmon of Knowledge")]
            );
            assert_eq!(caught.players[0].hand.len(), 1);
            let tap = guards.map(|unit_id| Action::ChooseUnit { unit_id });
            let offered = expand_actions_with(&caught, 0, &NoopRegistry);
            assert_eq!(offered.len(), tap.len());
            assert!(tap.iter().all(|action| offered.contains(action)));
            let chains = capture_death_parity(&caught);
            apply_action_without_hooks(&mut caught, 0, tap[1]).unwrap();
            assert!(!caught.has_pending_response());
            assert_eq!(caught.players[0].hand.len(), 3);
            assert!(caught.players[0].spellbook.is_empty());
            assert_eq!(caught.players[1].banished.len(), 1);
            assert_eq!(capture(&state), waiting);
            [
                capture_death_parity(&state),
                capture_death_parity(&missed),
                chains,
                capture_death_parity(&caught),
            ]
        });
        assert_eq!(first, replay);
    }

    #[test]
    fn black_cat_replaces_the_die_and_catch_can_end_the_game() {
        let mut state = realm();
        state.players[0].spellbook.truncate(1);
        let avatar = *state.avatar_of(0).unwrap();
        let salmon = summon_token_at(
            &mut state,
            "Salmon of Knowledge",
            1,
            avatar.sq,
            Region::Underwater,
        )
        .unwrap();
        summon_token_at(&mut state, "Black Cat", 1, 4, Region::Surface).unwrap();
        equip(&mut state, "Lucky Charm", 0);
        let action = fish_action(&state, avatar.id, salmon);
        let seed = state.seed;
        let activated = attempt(&mut state, 0, 0, action, &NoopRegistry);
        assert_eq!(activated["boundary"], "waiting");
        assert!(activated["random"].as_array().unwrap().is_empty());
        assert_eq!(state.action_player(), 1);
        assert_eq!(
            expand_actions_with(&state, 1, &NoopRegistry),
            (1..=20)
                .map(|outcome| Action::ChooseRandomOutcome { outcome })
                .collect::<Vec<_>>()
        );
        assert!(expand_actions_with(&state, 0, &NoopRegistry).is_empty());
        let view = sorcery_engine::ecs::observation::observe_for_policy(
            &state, 1u8.try_into().unwrap(), &NoopRegistry,
        );
        assert_eq!(view.visible_choices, expand_actions_with(&state, 1, &NoopRegistry));
        let options = &view.random.as_ref().unwrap().options;
        assert_eq!(options.len(), 20);
        for (face, option) in (1..=20).zip(options) {
            assert_eq!(option.selection, sorcery_engine::ecs::observation::RandomSelection::DieFace {
                face, sides: 20,
            });
        }
        apply_action_without_hooks(&mut state, 1, Action::ChooseRandomOutcome { outcome: 14 }).unwrap();
        assert_eq!(state.seed, seed);
        assert!(state.unit_index(salmon).is_none());
        assert_eq!(state.players[0].hand.len(), 1);
        assert_eq!(state.phase, Phase::Over);
        assert_eq!(state.winner, Some(1));
        assert!(!state.has_pending_response());
    }
}
