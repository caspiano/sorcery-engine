#![cfg(feature = "serde")]

use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::observation::{RandomSelection, observe_for_policy};
use sorcery_engine::ecs::random_tape::{RandomDraw, RandomTape, TapeMode};
use sorcery_engine::ecs::snapshot::{attempt, attempt_with_tape, capture, capture_death_parity};
use sorcery_engine::effects::{
    EffectCtx, EffectOp, HookKind, NoopRegistry, OpLoc, ScriptRegistry, SiteMovementHook, Who,
    summon_token_at,
};
use sorcery_engine::engine::{Action, DeckSpec, create_game_in_format};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let deck = || DeckSpec {
        collection: vec![],
        avatar: card("Avatar of Earth"),
        atlas: vec![],
        spellbook: vec![],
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
        *slot = Some(Site::played(card("Arid Desert"), 0, sq as u8));
    }
    state
}

fn artifact(state: &mut GameState, name: &str, owner: u8, bearer: Option<u16>) -> u16 {
    let id = state.alloc_id();
    let sq = bearer.map_or(3, |id| state.units[state.unit_index(id).unwrap()].sq);
    state.artifacts.push(Artifact {
        id,
        card: card(name),
        owner,
        controller: owner,
        sq,
        region: Region::Surface,
        carried_by: bearer,
        tapped: false,
        facing: 0,
    });
    id
}

struct CountArrival;

impl ScriptRegistry for CountArrival {
    fn site_movement(&self, source: CardId) -> Option<SiteMovementHook> {
        fn count(state: &mut GameState, _: Site, id: u16, from: Option<Loc>, _: Loc, _: bool) {
            if from.is_none()
                && state.units[state.unit_index(id).unwrap()].card == card("Vandal Imp")
            {
                state.gain_mana(0, 1);
            }
        }
        (source == card("Arid Desert")).then_some(count)
    }
}

#[test]
fn vandal_imp_retains_arrival_and_spends_no_rng_on_refusal() {
    let [first, replay] = [(); 2].map(|()| {
        let mut state = realm();
        let registry = CountArrival;
        let destroy = artifact(&mut state, "Sword and Shield", 1, None);
        let keep = artifact(&mut state, "Golden Harp", 0, None);
        summon_token_at(&mut state, "Black Cat", 1, 5, Region::Surface).unwrap();
        state.players[0].hand.push(card("Vandal Imp"));
        let cast = expand_actions_with(&state, 0, &registry)
            .into_iter()
            .find(|action| {
                matches!(
                    action,
                    Action::CastMinion {
                        hand_idx: 0,
                        sq: 3,
                        region: Region::Surface
                    } | Action::CastMinionWithCaster {
                        hand_idx: 0,
                        sq: 3,
                        region: Region::Surface,
                        ..
                    }
                )
            })
            .unwrap();
        let before_mana = state.available_mana(0);
        let before_seed = state.seed;
        let opened = attempt(&mut state, 0, 0, cast, &registry);
        assert_eq!(opened["boundary"], "waiting");
        assert_eq!(state.available_mana(0), before_mana - 2);
        assert_eq!(state.seed, before_seed);
        assert_eq!(state.artifacts.len(), 2);
        let unit_id = state
            .units
            .iter()
            .find(|unit| unit.card == card("Vandal Imp"))
            .unwrap()
            .id;
        let genesis = attempt(&mut state, 1, 0, Action::OrderGenesis { unit_id }, &registry);
        assert_eq!(genesis["boundary"], "waiting");
        let options = [destroy, keep].map(|outcome| Action::ChooseRandomOutcome { outcome });
        assert_eq!(expand_actions_with(&state, 1, &registry), options);
        assert!(expand_actions_with(&state, 0, &registry).is_empty());
        let view = observe_for_policy(&state, 1u8.try_into().unwrap(), &registry);
        assert_eq!(view.visible_choices, options);
        assert_eq!(
            view.random
                .unwrap()
                .options
                .into_iter()
                .map(|option| option.selection)
                .collect::<Vec<_>>(),
            [destroy, keep].map(|id| RandomSelection::Artifact { id }),
        );
        assert!(
            observe_for_policy(&state, 0u8.try_into().unwrap(), &registry)
                .random
                .is_none()
        );
        let before_refusal = capture(&state);
        let context = capture_death_parity(&state);
        for (player, action) in [
            (0, options[0]),
            (1, Action::ChooseRandomOutcome { outcome: u16::MAX }),
        ] {
            let refused = attempt(&mut state, 2, player, action, &registry);
            assert_eq!(refused["result"]["variant"], "Refused");
            assert!(refused["random"].as_array().unwrap().is_empty());
            assert_eq!(capture(&state), before_refusal);
        }
        let resolved = attempt(&mut state, 3, 1, options[0], &registry);
        assert_eq!(resolved["result"]["variant"], "Advanced");
        assert!(!state.has_pending_response());
        assert_eq!(state.artifacts[0].id, keep);
        assert_eq!(
            state.players[1].cemetery.as_slice(),
            &[card("Sword and Shield")]
        );
        assert_eq!(state.available_mana(0), before_mana - 1);
        assert_eq!(state.seed, before_seed);
        let settled = capture(&state);
        let stale = attempt(&mut state, 4, 1, options[0], &registry);
        assert_eq!(stale["result"]["variant"], "Refused");
        assert_eq!(capture(&state), settled);
        [context, capture_death_parity(&state)]
    });
    assert_eq!(first, replay);

}

#[test]
fn random_enemy_site_resumes_remaining_ir_instructions_once() {
    let mut state = realm();
    for sq in [4, 7, 12] {
        state.sites[sq] = Some(Site::played(card("Valley"), 1, sq as u8));
        state.sites[sq].as_mut().unwrap().ward = true;
    }
    state.sites[12].as_mut().unwrap().is_rubble = true;
    summon_token_at(&mut state, "Black Cat", 1, 2, Region::Surface).unwrap();
    let effect = EffectCtx {
        source_card: card("Vandal Imp"),
        source_unit: None,
        controller: 0,
        sq: 3,
        region: Region::Surface,
        target_unit: None,
        target_sq: Some(9),
    };
    let mana = state.available_mana(0);
    sorcery_engine::ecs::execute_hook::<true>(
        &mut state,
        &effect,
        &[
            EffectOp::DamageSite {
                amount: 1,
                at: OpLoc::RandomEnemySite,
            },
            EffectOp::GainMana {
                amount: 2,
                who: Who::Controller,
            },
        ],
        HookKind::Cast,
        &mut vec![],
    );
    assert_eq!(state.available_mana(0), mana);
    let offers = [4, 7].map(|outcome| Action::ChooseRandomOutcome { outcome });
    assert_eq!(expand_actions_with(&state, 1, &NoopRegistry), offers);
    let viewer = 1u8.try_into().unwrap();
    let view = observe_for_policy(&state, viewer, &NoopRegistry);
    assert_eq!(view.visible_choices, offers);
    assert_eq!(
        view.random
            .unwrap()
            .options
            .into_iter()
            .map(|option| option.selection)
            .collect::<Vec<_>>(),
        [4, 7].map(|sq| RandomSelection::Site { sq }),
    );
    let events = attempt(&mut state, 0, 1, offers[1], &NoopRegistry);
    assert_eq!(events["result"]["variant"], "Advanced");
    assert_eq!(state.available_mana(0), mana + 2);
    assert!(state.sites[4].unwrap().ward);
    assert!(!state.sites[7].unwrap().ward);
    assert!(!state.has_pending_response());
}

#[test]
fn repeated_ir_discards_expose_only_concealed_hand_kinds() {
    let hands = [
        ["Valley", "Pond", "Squirming Mass", "Pookas"],
        ["Arid Desert", "Bog", "Golden Harp", "Bone Spear"],
    ];
    let [left, right] = hands.map(|names| {
        let mut state = realm();
        summon_token_at(&mut state, "Black Cat", 0, 2, Region::Surface).unwrap();
        state.players[1].hand.extend(names.map(card));
        let ctx = EffectCtx {
            source_card: card("Court Jester"),
            source_unit: None,
            controller: 0,
            sq: 3,
            region: Region::Surface,
            target_unit: None,
            target_sq: None,
        };
        let mana = state.available_mana(0);
        sorcery_engine::ecs::execute_hook::<true>(
            &mut state,
            &ctx,
            &[
                EffectOp::DiscardRandom {
                    count: 2,
                    who: Who::Opponent,
                },
                EffectOp::GainMana {
                    amount: 2,
                    who: Who::Controller,
                },
            ],
            HookKind::Cast,
            &mut vec![],
        );
        let viewer = 0u8.try_into().unwrap();
        let view = observe_for_policy(&state, viewer, &NoopRegistry);
        let options = [true, false].map(|site| Action::ChooseRandomDiscardKind { site });
        assert_eq!(view.visible_choices, options);
        assert_eq!(
            view.random
                .as_ref()
                .unwrap()
                .options
                .iter()
                .map(|option| option.selection)
                .collect::<Vec<_>>(),
            [true, false].map(|site| RandomSelection::DiscardKind { site }),
        );
        assert_eq!(expand_actions_with(&state, 0, &NoopRegistry), options);
        assert!(expand_actions_with(&state, 1, &NoopRegistry).is_empty());
        let first = attempt(&mut state, 0, 0, options[1], &NoopRegistry);
        assert_eq!(first["boundary"], "waiting");
        assert_eq!(state.players[1].hand.len(), 3);
        assert_eq!(state.available_mana(0), mana);
        assert_eq!(expand_actions_with(&state, 0, &NoopRegistry), options);
        let second = attempt(&mut state, 1, 0, options[0], &NoopRegistry);
        assert_eq!(second["result"]["variant"], "Advanced");
        assert!(!state.has_pending_response());
        assert_eq!(state.players[1].hand.len(), 2);
        assert_eq!(state.players[1].cemetery.len(), 2);
        assert_eq!(state.available_mana(0), mana + 2);
        view
    });
    assert_eq!(left, right);
}

#[test]
fn repeated_lucky_charm_rolls_consume_both_samples_without_a_choice() {
    let mut state = realm();
    let bearer = state.players[0].avatar_unit_id;
    artifact(&mut state, "Lucky Charm", 0, Some(bearer));
    artifact(&mut state, "Sword and Shield", 1, None);
    state.players[0].hand.push(card("Vandal Imp"));
    let cast = expand_actions_with(&state, 0, &CountArrival)
        .into_iter()
        .find(|action| {
            matches!(
                action,
                Action::CastMinion {
                    hand_idx: 0,
                    sq: 3,
                    region: Region::Surface
                } | Action::CastMinionWithCaster {
                    hand_idx: 0,
                    sq: 3,
                    region: Region::Surface,
                    ..
                }
            )
        })
        .unwrap();
    let opened = attempt(&mut state, 0, 0, cast, &CountArrival);
    assert_eq!(opened["boundary"], "waiting");
    let unit_id = state
        .units
        .iter()
        .find(|unit| unit.card == card("Vandal Imp"))
        .unwrap()
        .id;
    let mut rng = state.clone();
    let samples = [(); 2].map(|_| {
        let seed_before = rng.seed;
        rng.next_rand();
        RandomDraw {
            seed_before,
            seed_after: rng.seed,
            sample: u32::MAX,
        }
    });
    let resolved = attempt_with_tape(
        &mut state,
        1,
        0,
        Action::OrderGenesis { unit_id },
        &CountArrival,
        RandomTape::new(TapeMode::Supply, samples.to_vec()),
    )
    .unwrap();
    assert_eq!(resolved["result"]["variant"], "Advanced");
    assert_eq!(resolved["random"].as_array().unwrap().len(), 2);
    assert_eq!(state.seed, rng.seed);
    assert_eq!(
        state.players[1].cemetery.as_slice(),
        &[card("Sword and Shield")]
    );
    assert!(!state.has_pending_response());
}

/// Each player has a Black Cat, which chooses for the other player's Avatar.
#[test]
fn court_jester_makes_the_active_players_avatar_discard_first() {
    for active in [0, 1] {
        let mut state = realm();
        state.active_player = active;
        for (player, sq) in [(0, 6), (1, 8)] {
            let avatar = state.unit_index(state.players[usize::from(player)].avatar_unit_id).unwrap();
            state.units[avatar].sq = sq;
            state.players[usize::from(player)].hand.extend(["Valley", "Squirming Mass"].map(card));
            summon_token_at(&mut state, "Black Cat", player, 19, Region::Surface).unwrap();
        }
        summon_token_at(&mut state, "Court Jester", active, 7, Region::Surface).unwrap();
        state.apply(active.try_into().unwrap(), Action::EndTurn).unwrap();
        for victim in [active, 1 - active] {
            let choice = Action::ChooseRandomDiscardKind { site: true };
            state.apply((1 - victim).try_into().unwrap(), choice).unwrap();
            assert_eq!(state.players[usize::from(victim)].hand, [card("Squirming Mass")]);
        }
    }
}
