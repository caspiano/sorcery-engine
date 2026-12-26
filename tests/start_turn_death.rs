use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{
    EffectCtx, HookFn, ScriptRegistry, deal_damage_to_unit_id, summon_token_at,
};
use sorcery_engine::engine::{
    Action, DeckChoice, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};

struct Registry;
fn mark_deaths(state: &mut GameState, _: &EffectCtx) {
    let ids: Vec<_> = state
        .units
        .iter()
        .filter(|unit| matches!(unit.card.def().name, "Apprentice Wizard" | "Hellhounds"))
        .map(|unit| unit.id)
        .collect();
    for id in ids {
        deal_damage_to_unit_id(state, id, 30);
    }
}
fn later_trigger(state: &mut GameState, ctx: &EffectCtx) {
    state.players[ctx.controller as usize]
        .hand
        .push(card_by_name("Lash").unwrap());
}
fn deathrite(_: &mut GameState, _: &EffectCtx) {}
impl ScriptRegistry for Registry {
    fn start_of_turn(&self, card: CardId) -> Option<HookFn> {
        match card.def().name {
            "Field Laborers" => Some(mark_deaths),
            "Bosk Troll" => Some(later_trigger),
            _ => None,
        }
    }
    fn deathrite(&self, card: CardId) -> Option<HookFn> {
        matches!(card.def().name, "Apprentice Wizard" | "Hellhounds").then_some(deathrite)
    }
}

#[test]
fn start_triggers_and_mandatory_draw_wait_for_deathrite_order_and_cleanup() {
    start_triggers_and_mandatory_draw_wait_for_deathrite_order_and_cleanup_with_driver();
}

fn start_triggers_and_mandatory_draw_wait_for_deathrite_order_and_cleanup_with_driver(
) {
    let deck = || DeckSpec {
        collection: Vec::new(),
        avatar: card_by_name("Avatar of Earth").unwrap(),
        spellbook: vec![],
        atlas: vec![],
    };
    let mut state = create_game_in_format(
        [deck(), deck()],
        1,
        0,
        GameFormat::Constructed,
    );
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card_by_name("Valley").unwrap(), 0, sq as u8));
    }
    state.players[1].atlas.push(card_by_name("Valley").unwrap());
    state.players[1]
        .spellbook
        .push(card_by_name("Bone Spear").unwrap());
    let first = summon_token_at(&mut state, "Field Laborers", 1, 12, Region::Surface).unwrap();
    let second = summon_token_at(&mut state, "Bosk Troll", 1, 13, Region::Surface).unwrap();
    let dying_a = summon_token_at(&mut state, "Apprentice Wizard", 0, 3, Region::Surface).unwrap();
    let dying_b = summon_token_at(&mut state, "Hellhounds", 0, 4, Region::Surface).unwrap();
    let mut trace = Vec::new();
    apply_action_with::<true, _>(&mut state, 0, Action::EndTurn, &Registry, &mut trace).unwrap();
    assert_eq!(state.action_player(), 1);
    apply_action_with::<true, _>(
        &mut state,
        1,
        Action::OrderStartTrigger { unit_id: first },
        &Registry,
        &mut trace,
    )
    .unwrap();
    assert_eq!(state.action_player(), 0);
    assert!(
        !state.players[1]
            .hand
            .contains(&card_by_name("Lash").unwrap())
    );
    assert!(state.players[0].cemetery.is_empty());
    assert!(state.unit_index(dying_a).is_some() && state.unit_index(dying_b).is_some());
    assert!(
        !expand_actions_with(&state, 1, &Registry).contains(&Action::DrawChoice {
            deck: DeckChoice::Atlas
        })
    );
    apply_action_with::<true, _>(
        &mut state,
        0,
        Action::OrderDeathrite { unit_id: dying_b },
        &Registry,
        &mut trace,
    )
    .unwrap();
    assert!(state.unit_index(dying_a).is_none() && state.unit_index(dying_b).is_none());
    assert!(
        state.players[1]
            .hand
            .contains(&card_by_name("Lash").unwrap())
    );
    assert!(state.unit_index(second).is_some());
    assert_eq!(state.phase, Phase::Start);
    assert!(
        expand_actions_with(&state, 1, &Registry).contains(&Action::DrawChoice {
            deck: DeckChoice::Atlas
        })
    );
}

#[test]
fn a_start_trigger_removed_by_an_earlier_trigger_does_not_resolve_after_deaths() {
    a_start_trigger_removed_by_an_earlier_trigger_does_not_resolve_after_deaths_with_driver(
    );
}

fn a_start_trigger_removed_by_an_earlier_trigger_does_not_resolve_after_deaths_with_driver(
) {
    struct KillingRegistry;
    fn kill_future_source(state: &mut GameState, _: &EffectCtx) {
        let ids: Vec<_> = state
            .units
            .iter()
            .filter(|unit| matches!(unit.card.def().name, "Bosk Troll" | "Hellhounds"))
            .map(|unit| unit.id)
            .collect();
        for id in ids {
            deal_damage_to_unit_id(state, id, 30);
        }
    }
    impl ScriptRegistry for KillingRegistry {
        fn start_of_turn(&self, card: CardId) -> Option<HookFn> {
            match card.def().name {
                "Field Laborers" => Some(kill_future_source),
                "Bosk Troll" => Some(later_trigger),
                _ => None,
            }
        }
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            matches!(card.def().name, "Bosk Troll" | "Hellhounds").then_some(deathrite)
        }
    }
    let deck = || DeckSpec {
        collection: Vec::new(),
        avatar: card_by_name("Avatar of Earth").unwrap(),
        spellbook: vec![],
        atlas: vec![],
    };
    let mut state = create_game_in_format(
        [deck(), deck()],
        1,
        0,
        GameFormat::Constructed,
    );
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card_by_name("Valley").unwrap(), 0, sq as u8));
    }
    state.players[1].atlas.push(card_by_name("Valley").unwrap());
    let first = summon_token_at(&mut state, "Field Laborers", 1, 12, Region::Surface).unwrap();
    let second = summon_token_at(&mut state, "Bosk Troll", 1, 13, Region::Surface).unwrap();
    let dying = summon_token_at(&mut state, "Hellhounds", 1, 14, Region::Surface).unwrap();
    let mut trace = Vec::new();
    apply_action_with::<true, _>(&mut state, 0, Action::EndTurn, &KillingRegistry, &mut trace)
        .unwrap();
    apply_action_with::<true, _>(
        &mut state,
        1,
        Action::OrderStartTrigger { unit_id: first },
        &KillingRegistry,
        &mut trace,
    )
    .unwrap();
    assert!(state.unit_index(second).is_some());
    assert!(
        !state.players[1]
            .hand
            .contains(&card_by_name("Lash").unwrap())
    );
    apply_action_with::<true, _>(
        &mut state,
        1,
        Action::OrderDeathrite { unit_id: dying },
        &KillingRegistry,
        &mut trace,
    )
    .unwrap();
    assert!(state.unit_index(second).is_none());
    assert!(
        !state.players[1]
            .hand
            .contains(&card_by_name("Lash").unwrap())
    );
    assert_eq!(state.phase, Phase::Start);
}

#[test]
fn start_turn_draw_choice_waits_for_new_deathrite_order_before_next_trigger() {
    let [first, replay] = [trace_start_draw(), trace_start_draw()];
    assert_eq!(first, replay);
}

fn trace_start_draw() -> Vec<String> {
    use sorcery_engine::state::Artifact;
    struct DrawRegistry;
    fn damage_then_draw(state: &mut GameState, ctx: &EffectCtx) {
        let ids: Vec<_> = state
            .units
            .iter()
            .filter(|unit| matches!(unit.card.def().name, "Apprentice Wizard" | "Cave Trolls"))
            .map(|unit| unit.id)
            .collect();
        for id in ids {
            deal_damage_to_unit_id(state, id, 30);
        }
        sorcery_engine::engine::draw_spellbook(state, ctx.controller, 1);
    }
    impl ScriptRegistry for DrawRegistry {
        fn start_of_turn(&self, card: CardId) -> Option<HookFn> {
            match card.def().name {
                "Field Laborers" => Some(damage_then_draw),
                "Bosk Troll" => Some(later_trigger),
                _ => None,
            }
        }
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            matches!(card.def().name, "Apprentice Wizard" | "Cave Trolls").then_some(deathrite)
        }
    }
    let deck = || DeckSpec {
        collection: Vec::new(),
        avatar: card_by_name("Avatar of Earth").unwrap(),
        spellbook: vec![],
        atlas: vec![],
    };
    let mut state = create_game_in_format(
        [deck(), deck()],
        1,
        0,
        GameFormat::Constructed,
    );
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card_by_name("Valley").unwrap(), 0, sq as u8));
    }
    state.players[1].atlas.push(card_by_name("Valley").unwrap());
    state.players[1]
        .spellbook
        .push(card_by_name("Bone Spear").unwrap());
    let first = summon_token_at(&mut state, "Field Laborers", 1, 12, Region::Surface).unwrap();
    summon_token_at(&mut state, "Bosk Troll", 1, 13, Region::Surface).unwrap();
    let strong = summon_token_at(&mut state, "Hellhounds", 1, 14, Region::Surface).unwrap();
    summon_token_at(&mut state, "Hellhounds", 1, 15, Region::Surface).unwrap();
    let dying_a = summon_token_at(&mut state, "Apprentice Wizard", 0, 3, Region::Surface).unwrap();
    let dying_b = summon_token_at(&mut state, "Cave Trolls", 0, 4, Region::Surface).unwrap();
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card_by_name("Chains of Prometheus").unwrap(),
        owner: 1,
        controller: 1,
        sq: 13,
        region: Region::Surface,
        carried_by: None,
        facing: 0,
        tapped: false,
    });
    let mut boundaries = Vec::new();
    let mut act = |state: &mut GameState, player, action| {
        let mut trace = Vec::new();
        let result = apply_action_with::<true, _>(state, player, action, &DrawRegistry, &mut trace);
        let offers = [0, 1].map(|player| expand_actions_with(state, player, &DrawRegistry));
        let line = format!(
            "{:?} {result:?} {offers:?} {trace:?}",
            state.action_player()
        );
        #[cfg(feature = "ecs-replay")]
        let line = format!(
            "{line} {}",
            sorcery_engine::ecs::snapshot::capture_death_parity(state)
        );
        boundaries.push(line);
        result
    };

    act(&mut state, 0, Action::EndTurn).unwrap();
    let before = format!("{state:?}");
    assert!(act(&mut state, 0, Action::OrderStartTrigger { unit_id: first }).is_err());
    assert_eq!(format!("{state:?}"), before);
    act(&mut state, 1, Action::OrderStartTrigger { unit_id: first }).unwrap();
    #[cfg(feature = "ecs-replay")]
    let draw_state = sorcery_engine::ecs::snapshot::capture(&state);
    assert!(
        expand_actions_with(&state, 1, &DrawRegistry)
            .contains(&Action::ChooseUnit { unit_id: strong })
    );
    assert!(
        !state.players[1]
            .hand
            .contains(&card_by_name("Lash").unwrap())
    );
    #[cfg(feature = "ecs-replay")]
    {
        let raw = &draw_state;
        let turn = raw["start_triggers"]["frames"]["driver"]["stack"]
            .as_array()
            .unwrap();
        let [root, child] = turn.as_slice() else {
            panic!("expected a blocked start phase and its draw child");
        };
        assert_eq!(root["slot"]["variant"], "Waiting");
        assert_eq!(root["slot"]["fields"], child["id"]);
        assert_eq!(child["payload"]["fields"]["variant"], "Draw");
        let chains = &raw["draw_flow"]["frame"]["driver"];
        assert_eq!(chains["stack"][0]["id"], chains["decision"]["owner"]);
        assert_eq!(chains["decision"]["player"], 1);
    }
    act(&mut state, 1, Action::ChooseUnit { unit_id: strong }).unwrap();
    #[cfg(feature = "ecs-replay")]
    {
        let snapshot = sorcery_engine::ecs::snapshot::capture(&state);
        let driver = &snapshot["death_flow"]["frames"]["driver"];
        let stack = driver["stack"].as_array().unwrap();
        assert_eq!(stack.len(), 3);
        assert_eq!(
            stack[0]["id"],
            draw_state["start_triggers"]["frames"]["root"]
        );
        assert_eq!(stack[0]["payload"]["variant"], "Turn");
        assert_eq!(stack[0]["payload"]["fields"]["variant"], "StartTriggers");
        assert_eq!(stack[0]["slot"]["fields"], stack[1]["id"]);
        assert_eq!(stack[1]["payload"]["variant"], "Settlement");
        assert_eq!(driver["decision"]["owner"], stack[2]["id"]);
    }
    assert_eq!(state.action_player(), 0);
    assert!(state.players[0].cemetery.is_empty());
    assert!(
        !state.players[1]
            .hand
            .contains(&card_by_name("Lash").unwrap())
    );
    act(&mut state, 0, Action::OrderDeathrite { unit_id: dying_b }).unwrap();
    assert!(state.unit_index(dying_a).is_none() && state.unit_index(dying_b).is_none());
    assert!(
        state.players[1]
            .hand
            .contains(&card_by_name("Lash").unwrap())
    );
    assert_eq!(state.phase, Phase::Start);
    boundaries
}

#[test]
fn start_trigger_waits_for_both_opposing_random_choices_before_the_next_trigger() {
    use sorcery_engine::effects::{EffectOp, HookKind, Who};
    use sorcery_engine::state::Artifact;
    struct RandomStart;
    fn discard(s: &mut GameState, ctx: &EffectCtx) {
        sorcery_engine::ecs::execute_hook::<false>(
            s,
            ctx,
            &[EffectOp::DiscardRandom {
                count: 2,
                who: Who::Controller,
            }],
            HookKind::StartOfTurn,
            &mut vec![],
        );
    }
    impl ScriptRegistry for RandomStart {
        fn start_of_turn(&self, card: CardId) -> Option<HookFn> {
            match card.def().name {
                "Field Laborers" => Some(discard),
                "Bosk Troll" => Some(later_trigger),
                _ => None,
            }
        }
    }
    let card = |name| card_by_name(name).unwrap();
    let deck = || DeckSpec {
        collection: vec![],
        avatar: card("Avatar of Earth"),
        spellbook: vec![],
        atlas: vec![],
    };
    let mut s = create_game_in_format(
        [deck(), deck()],
        1,
        0,
        GameFormat::Constructed,
    );
    s.phase = Phase::Main;
    s.turn = 3;
    for (sq, site) in s.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Valley"), 0, sq as u8));
    }
    let first = summon_token_at(&mut s, "Field Laborers", 1, 12, Region::Surface).unwrap();
    summon_token_at(&mut s, "Bosk Troll", 1, 13, Region::Surface).unwrap();
    let id = s.alloc_id();
    s.realm.artifacts.push(Artifact {
        id,
        card: card("Kythera Mechanism"),
        owner: 0,
        controller: 0,
        sq: 2,
        region: Region::Surface,
        carried_by: Some(s.players[0].avatar_unit_id),
        tapped: false,
        facing: 0,
    });
    s.players[1]
        .hand
        .extend(["Pond", "Spire", "Blink", "Shrink"].map(card));
    let act = |s: &mut GameState, p, a| {
        apply_action_with::<false, _>(s, p, a, &RandomStart, &mut vec![])
    };
    act(&mut s, 0, Action::EndTurn).unwrap();
    act(&mut s, 1, Action::OrderStartTrigger { unit_id: first }).unwrap();
    for _ in 0..2 {
        assert_eq!(s.action_player(), 0);
        assert!(!s.players[1].hand.contains(&card("Lash")));
        let offers = expand_actions_with(&s, 0, &RandomStart);
        assert_eq!(offers.len(), 2);
        let before = format!("{s:?}");
        assert!(act(&mut s, 1, offers[0]).is_err());
        assert_eq!(before, format!("{s:?}"));
        act(&mut s, 0, offers[0]).unwrap();
    }
    assert_eq!(s.players[1].hand.len(), 3);
    assert!(s.players[1].hand.contains(&card("Lash")));
    assert!(!s.has_pending_response());
}
