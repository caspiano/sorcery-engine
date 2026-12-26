use sorcery_engine::engine::PreventionKind;
use sorcery_engine::engine::{CastSource, CastTarget, MovementTarget};
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{EffectCtx, HookFn, HookKind, ScriptRegistry, deal_damage_to_unit_id, summon_token_at};
use sorcery_engine::engine::{Action, DeckSpec, apply_action_with, check_state_based_with, create_game_in_format};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};

struct TestDeathrites;
fn deathrite(_state: &mut GameState, _ctx: &EffectCtx) {}
impl ScriptRegistry for TestDeathrites {
    fn deathrite(&self, card: CardId) -> Option<HookFn> {
        matches!(card.def().name, "Field Laborers" | "Bosk Troll" | "Apprentice Wizard" | "Hellhounds").then_some(deathrite)
    }
}

fn realm() -> GameState {
    let deck = || DeckSpec { collection: Vec::new(), avatar: card_by_name("Avatar of Earth").unwrap(), spellbook: vec![], atlas: vec![] };
    let mut state = create_game_in_format([deck(), deck()], 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card_by_name("Valley").unwrap(), 0, sq as u8));
    }
    state
}

#[test]
fn wave_waits_for_deathrite_order_and_cleanup_before_the_next_push() {
    wave_waits_for_deathrite_order_and_cleanup_before_the_next_push_with_driver();
}

fn wave_waits_for_deathrite_order_and_cleanup_before_the_next_push_with_driver() {
    use sorcery_engine::grid::{CardinalDirection, bit};

    let mut state = realm();
    state.sites[0] = Some(Site::played(card_by_name("Pond").unwrap(), 0, 0));
    state.players[0].hand.push(card_by_name("Wave of Eviction").unwrap());
    let avatar = state.players[1].avatar_unit_id;
    let avatar_index = state.unit_index(avatar).unwrap();
    state.units[avatar_index].sq = 0;
    let ids: [u16; 2] = std::array::from_fn(|_| {
        summon_token_at(&mut state, "Root Spider", 0, 1, Region::Underground).unwrap()
    });

    struct FloodDeaths;
    impl ScriptRegistry for FloodDeaths {
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            (card.def().name == "Root Spider").then_some(deathrite)
        }
    }
    let mut trace = Vec::new();
    let caster_id = state.players[0].avatar_unit_id;
    apply_action_with::<true, _>(&mut state, 0, Action::CastSpell {
        source: CastSource::Hand(0),
        caster_id,
        target: CastTarget::Movement(MovementTarget::Line { origin: 0, direction: CardinalDirection::East }),
    }, &FloodDeaths, &mut trace).unwrap();
    assert!(expand_actions_with(&state, 0, &FloodDeaths).contains(&Action::OrderDeathrite { unit_id: ids[1] }));
    assert_eq!(state.avatar_of(1).unwrap().sq, 1);
    assert_eq!(state.terrain_masks().water & bit(2), 0);
    assert!(ids.iter().all(|&id| state.unit_index(id).is_some()));

    apply_action_with::<true, _>(&mut state, 0, Action::OrderDeathrite { unit_id: ids[1] }, &FloodDeaths, &mut trace).unwrap();
    assert!(ids.iter().all(|&id| state.unit_index(id).is_none()));
    assert_eq!(state.avatar_of(1).unwrap().sq, 4);
    assert_ne!(state.terrain_masks().water & bit(2), 0);
    assert!(!state.has_pending_response());
}

#[test]
fn simultaneous_deathrites_are_ordered_by_both_players_before_any_resolve() {
    simultaneous_deathrites_are_ordered_by_both_players_before_any_resolve_with_driver();
}

fn simultaneous_deathrites_are_ordered_by_both_players_before_any_resolve_with_driver() {
    let mut state = realm();
    let ids = [("Field Laborers", 0), ("Bosk Troll", 0), ("Apprentice Wizard", 1), ("Hellhounds", 1)]
        .map(|(card, player)| summon_token_at(&mut state, card, player, 3, Region::Surface).unwrap());
    for id in ids { deal_damage_to_unit_id(&mut state, id, 30); }
    let mut trace = Vec::new();
    check_state_based_with::<true, _>(&mut state, &TestDeathrites, &mut trace);
    assert!(state.has_pending_response());
    assert_eq!(state.action_player(), 1);
    assert!(state.players.iter().all(|player| player.cemetery.is_empty()));
    assert!(ids.iter().all(|id| state.unit_index(*id).is_some()));
    let actions = expand_actions_with(&state, 1, &TestDeathrites);
    assert_eq!(actions.len(), 2);
    apply_action_with::<true, _>(&mut state, 1, actions[1], &TestDeathrites, &mut trace).unwrap();
    assert_eq!(state.action_player(), 0);
    assert!(state.players.iter().all(|player| player.cemetery.is_empty()));
    let actions = expand_actions_with(&state, 0, &TestDeathrites);
    assert_eq!(actions.len(), 2);
    apply_action_with::<true, _>(&mut state, 0, actions[1], &TestDeathrites, &mut trace).unwrap();
    let resolved: Vec<_> = trace.iter().filter(|hit| hit.hook_kind == HookKind::Deathrite).map(|hit| hit.card.def().name).collect();
    assert_eq!(resolved, ["Hellhounds", "Apprentice Wizard", "Bosk Troll", "Field Laborers"]);
    assert!(ids.iter().all(|id| state.unit_index(*id).is_none()));
    assert_eq!(state.players[0].cemetery.len(), 2);
    assert_eq!(state.players[1].cemetery.len(), 2);
}

#[test]
fn nested_deathrites_pause_the_parent_wave_until_the_new_order_is_declared() {
    for active in 0..2 {
        for reverse in [false, true] {
            assert_nested_deathrite_order(active, reverse);
        }
    }
}

fn assert_nested_deathrite_order(active: u8, reverse: bool) {
    struct Nested;
    fn kill_two(state: &mut GameState, _ctx: &EffectCtx) {
        let ids: Vec<_> = state.units.iter().filter(|unit| matches!(unit.card.def().name, "Apprentice Wizard" | "Hellhounds")).map(|unit| unit.id).collect();
        for id in ids { deal_damage_to_unit_id(state, id, 30); }
    }
    impl ScriptRegistry for Nested {
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            match card.def().name {
                "Field Laborers" => Some(kill_two),
                "Bosk Troll" | "Apprentice Wizard" | "Hellhounds" => Some(deathrite),
                _ => None,
            }
        }
    }
    let mut state = realm();
    state.active_player = active;
    let parent = summon_token_at(&mut state, "Field Laborers", 1 - active, 3, Region::Surface).unwrap();
    let sibling = summon_token_at(&mut state, "Bosk Troll", active, 3, Region::Surface).unwrap();
    let first = summon_token_at(&mut state, "Apprentice Wizard", active, 4, Region::Surface).unwrap();
    let second = summon_token_at(&mut state, "Hellhounds", active, 4, Region::Surface).unwrap();
    for id in [parent, sibling] { deal_damage_to_unit_id(&mut state, id, 30); }
    let mut trace = Vec::new();
    check_state_based_with::<true, _>(&mut state, &Nested, &mut trace);
    assert!(state.has_pending_response());
    assert_eq!(state.action_player(), active);
    assert!(state.players.iter().all(|player| player.cemetery.is_empty()));
    assert!([parent, sibling, first, second].iter().all(|id| state.unit_index(*id).is_some()));
    let actions = expand_actions_with(&state, active, &Nested);
    assert_eq!(actions.len(), 2);
    apply_action_with::<true, _>(&mut state, active, Action::OrderDeathrite { unit_id: if reverse { second } else { first } }, &Nested, &mut trace).unwrap();
    let resolved: Vec<_> = trace.iter().filter(|hit| hit.hook_kind == HookKind::Deathrite).map(|hit| hit.card.def().name).collect();
    let nested = if reverse { ["Hellhounds", "Apprentice Wizard"] } else { ["Apprentice Wizard", "Hellhounds"] };
    assert_eq!(resolved, ["Field Laborers", nested[0], nested[1], "Bosk Troll"]);
    assert!(!state.has_pending_response());
    assert_eq!(state.players[active as usize].cemetery.len(), 3);
    assert_eq!(state.players[(1 - active) as usize].cemetery.len(), 1);
}

#[test]
fn a_deathrite_draw_choice_resumes_the_remaining_deaths() {
    let [first, replay] = [a_deathrite_draw_choice_resumes_the_remaining_deaths_with_driver(), a_deathrite_draw_choice_resumes_the_remaining_deaths_with_driver()];
    assert_eq!(first, replay);
}

fn a_deathrite_draw_choice_resumes_the_remaining_deaths_with_driver() -> Vec<String> {
    use sorcery_engine::state::Artifact;
    struct DrawDeathrite;
    fn draw(state: &mut GameState, ctx: &EffectCtx) { sorcery_engine::engine::draw_spellbook(state, ctx.controller, 2); }
    impl ScriptRegistry for DrawDeathrite {
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            match card.def().name { "Field Laborers" => Some(draw), "Bosk Troll" => Some(deathrite), _ => None }
        }
    }
    let mut state = realm();
    let parent = summon_token_at(&mut state, "Field Laborers", 1, 3, Region::Surface).unwrap();
    let sibling = summon_token_at(&mut state, "Bosk Troll", 0, 3, Region::Surface).unwrap();
    let a = summon_token_at(&mut state, "Hellhounds", 1, 4, Region::Surface).unwrap();
    let b = summon_token_at(&mut state, "Hellhounds", 1, 5, Region::Surface).unwrap();
    let c = summon_token_at(&mut state, "Hellhounds", 1, 6, Region::Surface).unwrap();
    state.players[1].spellbook.push(card_by_name("Lash").unwrap());
    state.players[1].spellbook.push(card_by_name("Bone Spear").unwrap());
    state.players[1].spellbook.push(card_by_name("Zap!").unwrap());
    let id = state.alloc_id();
    state.artifacts.push(Artifact { id, card: card_by_name("Chains of Prometheus").unwrap(), owner: 0, controller: 0, sq: 3, region: Region::Surface, carried_by: None, tapped: false, facing: 0 });
    for id in [parent, sibling] { deal_damage_to_unit_id(&mut state, id, 30); }
    let mut trace = Vec::new();
    check_state_based_with::<true, _>(&mut state, &DrawDeathrite, &mut trace);
    #[cfg(feature = "ecs-replay")]
    let capture = |state: &GameState| {
        let snapshot = sorcery_engine::ecs::snapshot::capture(state);
        let death = &snapshot["death_flow"]["frames"]["driver"];
        let [.., wave, draw] = death["stack"].as_array().unwrap().as_slice() else {
            panic!("expected a Deathrite wave and its draw child");
        };
        assert!(snapshot["draw_flow"].is_null());
        assert_eq!(wave["slot"]["fields"], draw["id"]);
        assert_eq!(draw["parent"], wave["id"]);
        assert_eq!(draw["payload"]["variant"], "Draw");
        assert_eq!(death["decision"]["owner"], draw["id"]);
        (draw["id"].clone(), death["decision"]["id"].clone())
    };
    #[cfg(feature = "ecs-replay")]
    let (root, decision) = capture(&state);
    assert!(state.has_pending_response());
    assert!(state.players.iter().all(|player| player.cemetery.is_empty()));
    let actions = expand_actions_with(&state, 0, &DrawDeathrite);
    let tap = |unit_id| Action::ChooseUnit { unit_id };
    assert_eq!(actions, [a, b, c].map(tap));
    let saved = format!("{state:?}");
    assert!(apply_action_with::<true, _>(&mut state, 1, tap(a), &DrawDeathrite, &mut Vec::new()).is_err());
    assert_eq!(format!("{state:?}"), saved);
    let mut boundaries = Vec::new();
    for (initial, next, last, queue_extra) in [(a, b, c, false), (c, a, b, true)] {
        let mut branch = state.clone();
        if queue_extra {
            sorcery_engine::engine::draw_spellbook(&mut branch, 1, 1);
            assert_eq!(branch.players[1].hand.len(), 1);
            assert_eq!(expand_actions_with(&branch, 0, &DrawDeathrite), actions);
        }
        let mut trace = trace.clone();
        let mut respond = |branch: &mut GameState, choice| {
            apply_action_with::<true, _>(branch, 0, tap(choice), &DrawDeathrite, &mut trace).unwrap();
            let offered = expand_actions_with(branch, 0, &DrawDeathrite);
            let line = format!("{offered:?} {trace:?}");
            #[cfg(feature = "ecs-replay")]
            let line = format!("{line} {}", sorcery_engine::ecs::snapshot::capture_death_parity(branch));
            boundaries.push(line);
        };
        respond(&mut branch, initial);
        #[cfg(feature = "ecs-replay")]
        {
            let (new_root, new_decision) = capture(&branch);
            assert_eq!(new_root, root);
            assert_ne!(new_decision, decision);
        }
        assert!(branch.unit_index(sibling).is_some());
        assert_eq!(branch.players[1].hand.len(), 2);
        respond(&mut branch, next);
        assert!(branch.unit_index(parent).is_none());
        assert!(branch.unit_index(sibling).is_none());
        assert_eq!(branch.units[branch.unit_index(last).unwrap()].tapped, queue_extra);
        assert_eq!(branch.players[1].hand.len(), 2 + usize::from(queue_extra));
        assert!(!branch.has_pending_response());
        let resolved: Vec<_> = trace.iter().filter(|hit| hit.hook_kind == HookKind::Deathrite).map(|hit| hit.card.def().name).collect();
        assert_eq!(resolved, ["Field Laborers", "Bosk Troll"]);
    }
    assert_eq!(format!("{state:?}"), saved);
    boundaries
}

#[test]
fn a_random_choice_during_a_deathrite_resumes_cleanup() {
    a_random_choice_during_a_deathrite_resumes_cleanup_with_driver();
}

fn a_random_choice_during_a_deathrite_resumes_cleanup_with_driver() {
    use sorcery_engine::state::Artifact;
    struct RandomDeathrite;
    fn cast_lightning(state: &mut GameState, ctx: &EffectCtx) {
        let caster = state.players[ctx.controller as usize].avatar_unit_id;
        let action = Action::CastMagic { hand_idx: 0, caster_id: caster, target_sq: Some(3), target_unit: None };
        apply_action_with::<false, _>(state, ctx.controller, action, &sorcery_engine::StaticScriptRegistry::build(), &mut Vec::new()).unwrap();
    }
    impl ScriptRegistry for RandomDeathrite {
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            match card.def().name { "Field Laborers" => Some(cast_lightning), "Bosk Troll" => Some(deathrite), _ => None }
        }
    }
    let mut state = realm();
    for sq in [0, 1] { state.sites[sq] = Some(Site::played(card_by_name("Spire").unwrap(), 0, sq as u8)); }
    state.players[0].hand.push(card_by_name("Lightning Bolt").unwrap());
    let parent = summon_token_at(&mut state, "Field Laborers", 0, 2, Region::Surface).unwrap();
    let sibling = summon_token_at(&mut state, "Bosk Troll", 1, 4, Region::Surface).unwrap();
    let a = summon_token_at(&mut state, "Hellhounds", 1, 3, Region::Surface).unwrap();
    let b = summon_token_at(&mut state, "Hellhounds", 1, 3, Region::Surface).unwrap();
    let id = state.alloc_id();
    state.realm.artifacts.push(Artifact { id, card: card_by_name("Kythera Mechanism").unwrap(), owner: 1, controller: 1, sq: 17, region: Region::Surface, carried_by: Some(state.players[1].avatar_unit_id), facing: 0, tapped: false });
    for id in [parent, sibling] { deal_damage_to_unit_id(&mut state, id, 30); }
    let mut trace = Vec::new();
    check_state_based_with::<true, _>(&mut state, &RandomDeathrite, &mut trace);
    assert_eq!(state.action_player(), 1);
    assert_eq!(state.pending_random_source(), card_by_name("Lightning Bolt"));
    let choices = expand_actions_with(&state, 1, &RandomDeathrite);
    assert!(choices.contains(&Action::ChooseRandomOutcome { outcome: a }));
    assert!(choices.contains(&Action::ChooseRandomOutcome { outcome: b }));
    assert!(!state.players[0].cemetery.contains(&card_by_name("Field Laborers").unwrap()));
    assert!(!state.players[1].cemetery.contains(&card_by_name("Bosk Troll").unwrap()));
    let seed = state.seed;
    apply_action_with::<true, _>(&mut state, 1, Action::ChooseRandomOutcome { outcome: a }, &RandomDeathrite, &mut trace).unwrap();
    assert!(!state.has_pending_response());
    assert!(state.unit_index(parent).is_none());
    assert!(state.unit_index(sibling).is_none());
    assert_eq!(state.seed, seed);
    assert_eq!(state.pending_random_source(), None);
}

#[test]
fn deck_out_during_a_deathrite_choice_cleans_marked_cards() {
    deck_out_during_a_deathrite_choice_cleans_marked_cards_with_driver();
}

fn deck_out_during_a_deathrite_choice_cleans_marked_cards_with_driver() {
    use sorcery_engine::state::Artifact;
    struct DrawTwo;
    fn draw_two(state: &mut GameState, ctx: &EffectCtx) { sorcery_engine::engine::draw_spellbook(state, ctx.controller, 2); }
    impl ScriptRegistry for DrawTwo {
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            (card.def().name == "Field Laborers").then_some(draw_two)
        }
    }
    let mut state = realm();
    let dying = summon_token_at(&mut state, "Field Laborers", 1, 3, Region::Surface).unwrap();
    let a = summon_token_at(&mut state, "Hellhounds", 1, 4, Region::Surface).unwrap();
    summon_token_at(&mut state, "Hellhounds", 1, 5, Region::Surface).unwrap();
    state.players[1].spellbook.push(card_by_name("Bone Spear").unwrap());
    let id = state.alloc_id();
    state.artifacts.push(Artifact { id, card: card_by_name("Chains of Prometheus").unwrap(), owner: 0, controller: 0, sq: 3, region: Region::Surface, carried_by: None, tapped: false, facing: 0 });
    deal_damage_to_unit_id(&mut state, dying, 30);
    let mut trace = Vec::new();
    check_state_based_with::<true, _>(&mut state, &DrawTwo, &mut trace);
    apply_action_with::<true, _>(&mut state, 0, Action::ChooseUnit { unit_id: a }, &DrawTwo, &mut trace).unwrap();
    assert_eq!(state.phase, Phase::Over);
    assert!(state.decked_out);
    assert!(state.unit_index(dying).is_none());
    assert!(!state.has_pending_response());
}

#[test]
fn final_chains_choice_in_a_vaults_draw_resumes_the_interrupted_deathrite() {
    let [first, replay] = [trace_vaults_and_chains(), trace_vaults_and_chains()];
    assert_eq!(first, replay);

}

fn trace_vaults_and_chains() -> Vec<String> {
    use sorcery_engine::effects::SiteMovementHook;
    use sorcery_engine::engine::DeckChoice;
    use sorcery_engine::grid::{CardinalDirection, Loc};
    use sorcery_engine::state::Artifact;

    struct VaultDeathrite;
    fn move_avatar(state: &mut GameState, ctx: &EffectCtx) {
        let unit_id = state.players[ctx.controller as usize].avatar_unit_id;
        let dest = Loc {
            sq: 3,
            region: Region::Surface,
        };
        apply_action_with::<false, _>(
            state,
            ctx.controller,
            Action::MoveUnit { unit_id, dest },
            &VaultDeathrite,
            &mut Vec::new(),
        )
        .unwrap();
    }
    fn damage_laborers(
        state: &mut GameState,
        site: Site,
        _id: u16,
        from: Option<Loc>,
        to: Loc,
        _: bool,
    ) {
        if from.is_some() && to.sq == site.sq {
            let victim = state
                .units
                .iter()
                .find(|unit| unit.card.def().name == "Field Laborers")
                .map(|unit| unit.id);
            if let Some(id) = victim {
                deal_damage_to_unit_id(state, id, 30);
            }
        }
    }
    impl ScriptRegistry for VaultDeathrite {
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            (card.def().name == "Field Laborers").then_some(move_avatar)
        }
        fn site_movement(&self, card: CardId) -> Option<SiteMovementHook> {
            (card.def().name == "Active Volcano").then_some(damage_laborers)
        }
    }

    let mut state = realm();
    state.sites[0] = Some(Site::played(card_by_name("Pond").unwrap(), 0, 0));
    state.sites[1] = Some(Site::played(card_by_name("Active Volcano").unwrap(), 0, 1));
    state.sites[3] = Some(Site::played(card_by_name("Vaults of Zul").unwrap(), 0, 3));
    state.players[0]
        .hand
        .push(card_by_name("Wave of Eviction").unwrap());
    let enemy_avatar = state.unit_index(state.players[1].avatar_unit_id).unwrap();
    state.units[enemy_avatar].sq = 0;
    let dying = summon_token_at(&mut state, "Field Laborers", 0, 1, Region::Surface).unwrap();
    let strongest = [5, 6, 7, 8]
        .map(|sq| summon_token_at(&mut state, "Bosk Troll", 0, sq, Region::Surface).unwrap());
    state.players[0]
        .spellbook
        .extend([card_by_name("Bone Spear").unwrap(); 3]);
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card_by_name("Chains of Prometheus").unwrap(),
        owner: 0,
        controller: 0,
        sq: 3,
        region: Region::Surface,
        carried_by: None,
        tapped: false,
        facing: 0,
    });
    let mut trace = Vec::new();
    let caster_id = state.players[0].avatar_unit_id;
    let mut boundaries = Vec::new();
    let mut act = |state: &mut GameState, action| {
        trace.clear();
        apply_action_with::<true, _>(state, 0, action, &VaultDeathrite, &mut trace).unwrap();
        let offers = [0, 1].map(|player| expand_actions_with(state, player, &VaultDeathrite));
        let line = format!("{offers:?} {trace:?}");
        #[cfg(feature = "ecs-replay")]
        let line = {
            use sorcery_engine::ecs::snapshot::{capture, capture_death_parity};

            let raw = capture(state);
            if let Some(frames) = raw["declared_draw"]["frames"].as_object() {
                let stack = frames["driver"]["stack"].as_array().unwrap();
                assert_eq!(stack[0]["payload"]["fields"]["stage"], raw["declared_draw"]["stage"]);
                let mut ids = std::collections::HashSet::new();
                let death_stack = raw["death_flow"]["frames"]["driver"]["stack"].as_array();
                if let Some(child) = death_stack.and_then(|stack| stack.last()) {
                    let decision = &raw["death_flow"]["frames"]["driver"]["decision"];
                    assert_eq!(child["payload"]["variant"], "Response");
                    assert_eq!(decision["owner"], child["id"]);
                    assert_ne!(decision["id"], frames["driver"]["decision"]["id"]);
                }
                for frame in death_stack.into_iter().flatten().chain(stack) {
                    assert!(ids.insert(frame["id"].as_str().unwrap()), "live frame ID collision");
                }
                if matches!(offers[0].first(), Some(Action::ChooseUnit { .. })) {
                    let [root, child] = stack.as_slice() else {
                        panic!("Chains needs a declared draw parent and a child");
                    };
                    assert_eq!(root["slot"]["variant"], "Waiting");
                    assert_eq!(root["slot"]["fields"], child["id"]);
                    assert_eq!(frames["driver"]["decision"]["owner"], child["id"]);
                } else {
                    assert_eq!(stack.len(), 1);
                    assert_eq!(frames["driver"]["decision"]["owner"], stack[0]["id"]);
                }
            }
            format!("{line} {}", capture_death_parity(state))
        };
        boundaries.push(line);
    };
    act(
        &mut state,
        Action::CastSpell {
            source: CastSource::Hand(0),
            caster_id,
            target: CastTarget::Movement(MovementTarget::Line { origin: 0, direction: CardinalDirection::East }),
        },
    );
    assert_eq!(state.avatar_of(1).unwrap().sq, 1);
    let parent = format!("{state:?}");
    let mut fork = state.clone();
    act(&mut fork, Action::DeclareDrawSplit { sites: 0 });
    for unit_id in [strongest[3], strongest[1], strongest[2]] {
        act(&mut fork, Action::DrawChoice { deck: DeckChoice::Spellbook });
        let waiting = format!("{fork:?}");
        let error = apply_action_with::<true, _>(
            &mut fork, 1, Action::ChooseUnit { unit_id }, &VaultDeathrite, &mut Vec::new(),
        );
        assert_eq!(error, Err("waiting for the active player"));
        assert_eq!(format!("{fork:?}"), waiting);
        act(&mut fork, Action::ChooseUnit { unit_id });
    }
    assert_eq!(format!("{state:?}"), parent);
    assert_eq!(fork.avatar_of(1).unwrap().sq, 4);
    assert!(!fork.has_pending_response());
    assert!(fork.units[fork.unit_index(strongest[3]).unwrap()].tapped);
    assert!(!fork.units[fork.unit_index(strongest[0]).unwrap()].tapped);

    act(&mut state, Action::DeclareDrawSplit { sites: 0 });
    for unit_id in strongest[..3].iter().copied() {
        act(
            &mut state,
            Action::DrawChoice {
                deck: DeckChoice::Spellbook,
            },
        );
        assert!(state.unit_index(dying).is_some());
        let choice = Action::ChooseUnit { unit_id };
        assert!(expand_actions_with(&state, 0, &VaultDeathrite).contains(&choice));
        act(&mut state, choice);
    }

    assert_eq!(state.players[0].hand.len(), 3);
    assert_eq!(state.players[0].hand, fork.players[0].hand);
    assert_eq!(state.seed, fork.seed);
    assert!(state.units[state.unit_index(strongest[0]).unwrap()].tapped);
    assert!(!state.units[state.unit_index(strongest[3]).unwrap()].tapped);
    assert!(state.unit_index(dying).is_none());
    assert!(
        state.players[0]
            .cemetery
            .contains(&card_by_name("Field Laborers").unwrap())
    );
    assert_eq!(state.pending_declared_draw_source(), None);
    assert_eq!(state.avatar_of(1).unwrap().sq, 4);
    assert!(!state.has_pending_response());
    boundaries
}

mod properties {
    use super::*;
    use proptest::prelude::*;
    use sorcery_engine::grid::{CardinalDirection, bit};

    proptest! {
        #[test]
        fn deathrite_prompts_offer_exactly_the_accepted_choices(
            active in 0u8..2,
            counts in prop::array::uniform2(0usize..=2),
            reverse in prop::array::uniform2(any::<bool>()),
        ) {
            let mut state = realm();
            state.active_player = active;
            let mut trace = Vec::new();
            let mut units = [Vec::new(), Vec::new()];
            for (player, names) in [
                ["Field Laborers", "Bosk Troll"],
                ["Apprentice Wizard", "Hellhounds"],
            ].into_iter().enumerate() {
                for name in &names[..counts[player]] {
                    let id = summon_token_at(&mut state, name, player as u8, 3, Region::Surface).unwrap();
                    units[player].push((id, card_by_name(name).unwrap()));
                    deal_damage_to_unit_id(&mut state, id, 30);
                }
                if reverse[player] {
                    units[player].reverse();
                }
            }

            check_state_based_with::<true, _>(&mut state, &TestDeathrites, &mut trace);
            for player in [1 - active, active] {
                let queue = &units[player as usize];
                if queue.len() <= 1 {
                    continue;
                }
                prop_assert!(state.has_pending_response());
                prop_assert_eq!(state.action_player(), player);
                prop_assert!(trace.iter().all(|hit| hit.hook_kind != HookKind::Deathrite));

                for candidate in 0u8..2 {
                    let offered = expand_actions_with(&state, candidate, &TestDeathrites);
                    let expected_count = if candidate == player { queue.len() } else { 0 };
                    prop_assert_eq!(offered.len(), expected_count);
                    // Probe all allocated IDs plus the next unused ID, including avatars.
                    for unit_id in 0..=state.next_id {
                        let action = Action::OrderDeathrite { unit_id };
                        let expected = candidate == player && queue.iter().any(|&(id, _)| id == unit_id);
                        prop_assert_eq!(offered.contains(&action), expected);
                        let result = apply_action_with::<false, _>(
                            &mut state.clone(), candidate, action, &TestDeathrites, &mut Vec::new(),
                        );
                        prop_assert_eq!(result.is_ok(), expected);
                    }
                }

                apply_action_with::<true, _>(
                    &mut state, player, Action::OrderDeathrite { unit_id: queue[0].0 },
                    &TestDeathrites, &mut trace,
                ).unwrap();
            }

            let settled = format!("{state:?}");
            for (player, queue) in units.iter().enumerate() {
                for &(unit_id, _) in queue {
                    let stale = Action::OrderDeathrite { unit_id };
                    prop_assert!(apply_action_with::<true, _>(
                        &mut state, player as u8, stale, &TestDeathrites, &mut trace,
                    ).is_err());
                    prop_assert!(format!("{state:?}") == settled, "stale Deathrite response mutated state");
                }
            }

            let actual: Vec<_> = trace.iter()
                .filter(|hit| hit.hook_kind == HookKind::Deathrite)
                .map(|hit| (hit.controller, hit.card))
                .collect();
            let expected: Vec<_> = [1 - active, active].into_iter()
                .flat_map(|player| units[player as usize].iter().map(move |&(_, card)| (player, card)))
                .collect();
            prop_assert_eq!(actual, expected);
            prop_assert!(!state.has_pending_response());
            for (player, queue) in units.iter().enumerate() {
                prop_assert!(queue.iter().all(|&(id, _)| state.unit_index(id).is_none()));
                let mut expected: Vec<_> = queue.iter().map(|&(_, card)| card.0).collect();
                let mut actual: Vec<_> = state.players[player].cemetery.iter().map(|card| card.0).collect();
                expected.sort_unstable();
                actual.sort_unstable();
                prop_assert_eq!(actual, expected);
            }
        }

        #[test]
        fn wave_resumes_once_per_interruption(
            deathrite_counts in prop::array::uniform3(2usize..=4),
            choices in prop::array::uniform3(prop::array::uniform3(any::<usize>())),
        ) {
            struct FloodDeaths;
            impl ScriptRegistry for FloodDeaths {
                fn deathrite(&self, card: CardId) -> Option<HookFn> {
                    (card.def().name == "Root Spider").then_some(deathrite)
                }
            }

            let mut state = realm();
            state.sites[0] = Some(Site::played(card_by_name("Pond").unwrap(), 0, 0));
            state.players[0].hand.push(card_by_name("Wave of Eviction").unwrap());
            let avatar = state.players[1].avatar_unit_id;
            let avatar_index = state.unit_index(avatar).unwrap();
            state.units[avatar_index].sq = 0;
            let mut groups: [_; 3] = std::array::from_fn(|index| {
                (0..deathrite_counts[index]).map(|_| {
                    summon_token_at(&mut state, "Root Spider", 0, index as u8 + 1, Region::Underground).unwrap()
                }).collect::<Vec<_>>()
            });
            let caster_id = state.players[0].avatar_unit_id;
            let mut trace = Vec::new();
            apply_action_with::<true, _>(
                &mut state, 0, Action::CastSpell {
                    source: CastSource::Hand(0),
                    caster_id,
                    target: CastTarget::Movement(MovementTarget::Line { origin: 0, direction: CardinalDirection::East }),
                }, &FloodDeaths, &mut trace,
            ).unwrap();

            let mut resolved = 0;
            for (index, remaining) in groups.iter_mut().enumerate() {
                let sq = index as u8 + 1;
                for choice in choices[index].into_iter().take(deathrite_counts[index] - 1) {
                    prop_assert!(state.has_pending_response());
                    prop_assert_eq!(state.avatar_of(1).unwrap().sq, sq);
                    prop_assert_eq!(state.terrain_masks().water & bit(sq + 1), 0);
                    prop_assert_eq!(trace.iter().filter(|hit| hit.hook_kind == HookKind::Deathrite).count(), resolved);
                    let unit_id = remaining.remove(choice % remaining.len());
                    apply_action_with::<true, _>(
                        &mut state, 0, Action::OrderDeathrite { unit_id }, &FloodDeaths, &mut trace,
                    ).unwrap();
                }
                resolved += deathrite_counts[index];
                prop_assert_eq!(state.players[0].cemetery.iter()
                    .filter(|card| card.def().name == "Root Spider").count(), resolved);
            }

            prop_assert!(!state.has_pending_response());
            prop_assert_eq!(trace.iter().filter(|hit| hit.hook_kind == HookKind::Deathrite).count(), resolved);
            let moves: Vec<_> = trace.iter().filter_map(|hit| match hit.hook_kind {
                HookKind::ForcedStep { mover, to } if mover == avatar => Some(to.sq),
                _ => None,
            }).collect();
            prop_assert_eq!(moves, [1, 2, 3, 4]);
        }
    }
}

#[test]
fn framed_deathrite_movement_waits_for_druid_prevention_before_vaults() {
    use sorcery_engine::engine::{DamagePrevention, DeckChoice};
    use sorcery_engine::grid::Loc;
    use sorcery_engine::state::Artifact;

    struct MoveFromDeathrite;
    fn move_avatar(state: &mut GameState, ctx: &EffectCtx) {
        let unit_id = state.players[usize::from(ctx.controller)].avatar_unit_id;
        apply_action_with::<false, _>(
            state,
            ctx.controller,
            Action::MoveUnit { unit_id, dest: Loc { sq: 7, region: Region::Surface } },
            &MoveFromDeathrite,
            &mut Vec::new(),
        ).unwrap();
    }
    fn gain_mana(state: &mut GameState, ctx: &EffectCtx) {
        state.gain_mana(ctx.controller, 1);
    }
    impl ScriptRegistry for MoveFromDeathrite {
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            match card.def().name {
                "Field Laborers" => Some(move_avatar),
                "Bosk Troll" | "Goat for Azazel" => Some(gain_mana),
                _ => None,
            }
        }
    }

    let mut state = realm();
    let druid = state.unit_index(state.players[1].avatar_unit_id).unwrap();
    state.units[druid].card = card_by_name("Druid").unwrap();
    state.units[druid].flipped = true;
    state.units[druid].sq = 6;
    let vaults = card_by_name("Vaults of Zul").unwrap();
    state.sites[7] = Some(Site::played(vaults, 1, 7));
    let avatar = state.players[0].avatar_unit_id;
    let index = state.unit_index(avatar).unwrap();
    state.units[index].sq = 8;
    state.units[index].ward = true;
    state.units[index].power_mod = 4;
    let plate = state.alloc_id();
    state.artifacts.push(Artifact {
        id: plate,
        card: card_by_name("Plate of the Whale").unwrap(),
        owner: 0,
        controller: 0,
        sq: 8,
        region: Region::Surface,
        carried_by: Some(avatar),
        tapped: false,
        facing: 0,
    });
    let dying = summon_token_at(&mut state, "Field Laborers", 0, 12, Region::Surface).unwrap();
    let sibling = summon_token_at(&mut state, "Bosk Troll", 0, 13, Region::Surface).unwrap();
    for id in [dying, sibling] {
        deal_damage_to_unit_id(&mut state, id, 30);
    }
    state.players[0].spellbook.extend([card_by_name("Bone Spear").unwrap(); 3]);
    let registry = MoveFromDeathrite;
    let act = |state: &mut GameState, action| {
        apply_action_with::<true, _>(state, 0, action, &registry, &mut Vec::new()).unwrap();
    };
    let mana = state.available_mana(0);

    let mut redirected = state.clone();
    let goat = summon_token_at(&mut redirected, "Goat for Azazel", 0, 14, Region::Surface).unwrap();
    check_state_based_with::<true, _>(&mut redirected, &registry, &mut Vec::new());
    act(&mut redirected, Action::OrderDeathrite { unit_id: dying });
    assert_eq!(redirected.pending_declared_draw_source(), Some(vaults));
    assert!(redirected.unit_index(goat).is_none());
    assert!(redirected.players[0].cemetery.contains(&card_by_name("Goat for Azazel").unwrap()));
    assert!(redirected.unit_index(dying).is_some() && redirected.unit_index(sibling).is_some());
    assert_eq!(redirected.available_mana(0), mana + 1);

    check_state_based_with::<true, _>(&mut state, &registry, &mut Vec::new());
    act(&mut state, Action::OrderDeathrite { unit_id: dying });
    assert_eq!(state.units[index].sq, 7);
    let ward = Action::ChooseDamagePrevention { unit_id: avatar, effect: DamagePrevention::Ward };
    let plate = Action::ChooseDamagePrevention { unit_id: avatar, effect: DamagePrevention::Spend(PreventionKind::Bearer) };
    let offers = expand_actions_with(&state, 0, &registry);
    assert_eq!(offers.len(), 2, "{offers:?}");
    assert!(offers.contains(&ward) && offers.contains(&plate));
    assert!(!state.sites[7].unwrap().vault_claimed);
    assert!(state.unit_index(dying).is_some());
    #[cfg(feature = "ecs-replay")]
    {
        let snapshot = sorcery_engine::ecs::snapshot::capture(&state);
        let flow = &snapshot["death_flow"];
        let [caller] = flow["local_callers"].as_array().unwrap().as_slice() else {
            panic!("the original wave must own one retained Move and Attack");
        };
        assert_eq!(caller["continuation"]["variant"], "MoveAttack");
        let frames = &flow["frames"]["driver"];
        let stack = frames["stack"].as_array().unwrap();
        let [.., wave, choice] = stack.as_slice() else {
            panic!("prevention must be a child of the executing death wave");
        };
        assert_eq!(wave["payload"]["variant"], "Wave");
        assert_eq!(caller["wave"], wave["id"]);
        assert_eq!(choice["parent"], wave["id"]);
        assert_eq!(frames["decision"]["owner"], choice["id"]);
    }

    act(&mut state, ward);
    assert!(state.sites[7].unwrap().vault_claimed);
    assert_eq!(state.pending_declared_draw_source(), Some(vaults));
    assert!(state.unit_index(dying).is_some() && state.unit_index(sibling).is_some());
    assert_eq!(state.available_mana(0), mana);

    let mut terminal = state.clone();
    act(&mut terminal, Action::DeclareDrawSplit { sites: 3 });
    let mut trace = Vec::new();
    apply_action_with::<true, _>(
        &mut terminal, 0, Action::DrawChoice { deck: DeckChoice::Atlas }, &registry, &mut trace,
    ).unwrap();
    assert_eq!(terminal.phase, Phase::Over);
    assert!(terminal.unit_index(dying).is_none() && terminal.unit_index(sibling).is_none());
    assert!(!trace.iter().any(|event| event.card.def().name == "Bosk Troll" && event.hook_kind == HookKind::Deathrite));
    assert!(!terminal.has_pending_response());

    act(&mut state, Action::DeclareDrawSplit { sites: 0 });
    for _ in 0..2 {
        act(&mut state, Action::DrawChoice { deck: DeckChoice::Spellbook });
        assert_eq!(state.available_mana(0), mana);
        assert!(state.unit_index(dying).is_some() && state.unit_index(sibling).is_some());
    }
    let mut trace = Vec::new();
    apply_action_with::<true, _>(
        &mut state, 0, Action::DrawChoice { deck: DeckChoice::Spellbook }, &registry, &mut trace,
    ).unwrap();
    assert_eq!(state.available_mana(0), mana);
    let pass = Action::ChooseMoveAttack { attacker_id: avatar, target: None };
    assert!(expand_actions_with(&state, 0, &registry).contains(&pass));
    act(&mut state, pass);
    assert_eq!(state.available_mana(0), mana + 1);
    assert!(state.unit_index(dying).is_none() && state.unit_index(sibling).is_none());
    assert!(!state.has_pending_response());
}
