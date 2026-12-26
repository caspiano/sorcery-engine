use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::{observation::observe_for_policy};
use sorcery_engine::effects::{HookKind, TraceHit, summon_token_at};
use sorcery_engine::engine::{
    Action, DeckChoice, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn surface(sq: u8) -> Loc {
    Loc {
        sq,
        region: Region::Surface,
    }
}

fn realm() -> GameState {
    realm_with_avatar("Sorcerer")
}

fn realm_with_avatar(avatar: &str) -> GameState {
    let deck = || DeckSpec {
        avatar: card(avatar),
        spellbook: vec![card("Bosk Troll"); 8],
        atlas: vec![card("Valley"); 8],
        collection: vec![],
    };
    let mut state = create_game_in_format(
        [deck(), deck()],
        3,
        0,
        GameFormat::Constructed,
    );
    state.phase = Phase::Main;
    state.turn = 5;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        let name = match sq {
            0 => "Pond",
            1 => "Wasteland",
            _ => "Valley",
        };
        let owner = u8::from(matches!(sq, 6 | 7 | 8 | 11 | 12 | 13 | 19));
        *site = Some(Site::played(card(name), owner, sq as u8));
    }
    for (player, sq) in [(0, 0), (1, 19)] {
        let index = state
            .unit_index(state.players[player].avatar_unit_id)
            .unwrap();
        state.units[index].sq = sq;
    }
    state
}

fn act(state: &mut GameState, registry: &StaticScriptRegistry, action: Action) -> Vec<TraceHit> {
    let player = state.action_player();
    let offers = expand_actions_with(state, player, registry);
    assert!(offers.contains(&action), "{action:?} among {offers:?}");
    let mut trace = vec![];
    apply_action_with::<true, _>(state, player, action, registry, &mut trace).unwrap();
    trace
}

fn cast(state: &mut GameState, registry: &StaticScriptRegistry, name: &str) -> u16 {
    state.players[0].hand = vec![card(name)];
    act(
        state,
        registry,
        Action::CastAura {
            hand_idx: 0,
            anchor_sq: 6,
        },
    );
    state.auras.last().unwrap().id
}

fn spawn(state: &mut GameState, name: &str, player: u8, at: Loc) -> u16 {
    let id = summon_token_at(state, name, player, at.sq, at.region).unwrap();
    let slot = state.unit_index(id).unwrap();
    state.units[slot].entered_turn = 0;
    id
}

#[test]
fn combat_auras_reject_surface_attacks_without_blocking_uncovered_or_subsurface_locations() {
    let registry = StaticScriptRegistry::build();
    for name in ["Blizzard", "Sandstorm"] {
        let mut state = realm();
        let attacker_id = spawn(&mut state, "Mountain Giant", 0, surface(7));
        let target_id = spawn(&mut state, "Mountain Giant", 1, surface(7));
        let below = Loc {
            sq: 7,
            region: Region::Underground,
        };
        let below_attacker = spawn(&mut state, "Hounds of Ondaros", 0, below);
        let below_target = spawn(&mut state, "Hounds of Ondaros", 1, below);

        let direct = |at| Action::AttackUnitAt {
            attacker_id,
            target_id,
            at,
        };
        assert!(expand_actions_with(&state, 0, &registry).contains(&direct(surface(7))));
        cast(&mut state, &registry, name);
        let actions = expand_actions_with(&state, 0, &registry);
        assert!(!actions.contains(&direct(surface(7))));
        assert!(!actions.contains(&direct(surface(12))));
        assert!(actions.contains(&direct(surface(8))));
        assert!(actions.contains(&direct(surface(13))));
        let shielded_site = Action::AttackSite { attacker_id, sq: 7 };
        assert!(!actions.contains(&shielded_site));
        assert!(actions.contains(&Action::AttackSite { attacker_id, sq: 8 }));
        assert!(actions.contains(&Action::AttackUnit {
            attacker_id: below_attacker,
            target_id: below_target,
        }));
        for invalid in [direct(surface(7)), shielded_site] {
            assert!(
                apply_action_with::<false, _>(&mut state, 0, invalid, &registry, &mut vec![],)
                    .is_err()
            );
            assert!(!state.units[state.unit_index(attacker_id).unwrap()].tapped);
            assert!(!state.is_combat_pending());
        }
    }
}

#[test]
fn combat_auras_stop_interception_only_at_shielded_arrival_locations() {
    let registry = StaticScriptRegistry::build();
    for name in ["Blizzard", "Sandstorm"] {
        let mut state = realm();
        cast(&mut state, &registry, name);

        let mover = spawn(&mut state, "Bosk Troll", 0, surface(8));
        let enemy = spawn(&mut state, "Bosk Troll", 1, surface(7));
        act(
            &mut state,
            &registry,
            Action::MoveUnit {
                unit_id: mover,
                dest: surface(7),
            },
        );
        assert_eq!(state.pending_intercept(), None);
        let intercept = Action::Intercept {
            unit_id: Some(enemy),
        };
        assert!(
            apply_action_with::<false, _>(&mut state, 1, intercept, &registry, &mut vec![],)
                .is_err()
        );

        let mover = spawn(&mut state, "Bosk Troll", 0, surface(9));
        let enemy = spawn(&mut state, "Bosk Troll", 1, surface(8));
        act(
            &mut state,
            &registry,
            Action::MoveUnit {
                unit_id: mover,
                dest: surface(8),
            },
        );
        act(
            &mut state,
            &registry,
            Action::ChooseMoveAttack {
                attacker_id: mover,
                target: None,
            },
        );
        assert_eq!(state.pending_intercept(), Some(mover));
        act(
            &mut state,
            &registry,
            Action::Intercept {
                unit_id: Some(enemy),
            },
        );
        assert!(state.unit_index(mover).is_none());
        assert!(state.unit_index(enemy).is_none());
    }
}

#[test]
fn silencing_the_animated_combat_aura_restores_attacks() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm_with_avatar("Enchantress");
    let attacker_id = spawn(&mut state, "Bosk Troll", 0, surface(7));
    let target_id = spawn(&mut state, "Bosk Troll", 1, surface(7));
    spawn(&mut state, "Sisters of Silence", 1, surface(5));
    let id = cast(&mut state, &registry, "Blizzard");
    let attack = Action::AttackUnit {
        attacker_id,
        target_id,
    };
    assert!(!expand_actions_with(&state, 0, &registry).contains(&attack));

    let avatar = state.players[0].avatar_unit_id;
    state.players[0].hand = vec![card("Kythera Mechanism")];
    act(
        &mut state,
        &registry,
        Action::CastCarriedArtifact {
            hand_idx: 0,
            unit_id: avatar,
        },
    );
    act(
        &mut state,
        &registry,
        Action::AnimateAura { aura_id: Some(id) },
    );
    assert!(state.units[state.unit_index(id).unwrap()].silenced);
    assert!(expand_actions_with(&state, 0, &registry).contains(&attack));
}

#[test]
fn combat_auras_survive_opponent_start_and_dispel_in_controller_order_before_draw() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let blizzard = cast(&mut state, &registry, "Blizzard");
    let sandstorm = cast(&mut state, &registry, "Sandstorm");
    let attacker_id = spawn(&mut state, "Bosk Troll", 0, surface(7));
    let target_id = spawn(&mut state, "Bosk Troll", 1, surface(7));
    act(&mut state, &registry, Action::EndTurn);
    assert_eq!(state.active_player, 1);
    assert_eq!(state.auras.len(), 2);
    let draw = Action::DrawChoice {
        deck: DeckChoice::Spellbook,
    };
    act(&mut state, &registry, draw);
    act(&mut state, &registry, Action::EndTurn);

    assert_eq!(state.active_player, 0);
    let order = |aura_id| Action::OrderStartAuraTrigger { aura_id };
    let actions = expand_actions_with(&state, 0, &registry);
    assert_eq!(actions, [order(blizzard), order(sandstorm)]);
    let view = observe_for_policy(&state, 0.try_into().unwrap(), &registry);
    assert!(view.visible_choices.contains(&order(sandstorm)));
    assert!(expand_actions_with(&state, 1, &registry).is_empty());
    assert!(
        apply_action_with::<false, _>(&mut state, 0, draw, &registry, &mut vec![],).is_err()
    );
    assert_eq!(state.players[0].cemetery.as_slice(), &[]);

    let trace = act(&mut state, &registry, order(sandstorm));
    let starts: Vec<_> = trace
        .iter()
        .filter(|hit| hit.hook_kind == HookKind::StartOfTurn)
        .map(|hit| hit.card)
        .collect();
    assert_eq!(starts, [card("Sandstorm"), card("Blizzard")]);
    assert_eq!(state.players[0].cemetery.as_slice(), &starts);
    assert!(state.auras.is_empty());
    assert_eq!(state.phase, Phase::Start);
    act(&mut state, &registry, draw);
    assert!(
        expand_actions_with(&state, 0, &registry).contains(&Action::AttackUnit {
            attacker_id,
            target_id,
        })
    );
}
