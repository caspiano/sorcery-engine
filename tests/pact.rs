use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::card_by_name;
use sorcery_engine::engine::{Action, DeckSpec, apply_action_with, create_game_in_format};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn realm() -> GameState {
    realm_with_driver()
}

fn realm_with_driver() -> GameState {
    let deck = || DeckSpec {
        collection: Vec::new(),
        avatar: card_by_name("Avatar of Fire").unwrap(),
        spellbook: vec![],
        atlas: vec![],
    };
    let mut state = create_game_in_format([deck(), deck()], 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    state.players[0]
        .hand
        .push(card_by_name("Pact with the Devil").unwrap());
    for (sq, slot) in state.sites.iter_mut().enumerate() {
        *slot = Some(Site::played(
            card_by_name("Active Volcano").unwrap(),
            0,
            sq as u8,
        ));
    }
    for _ in 0..3 {
        state.players[0].atlas.push(card_by_name("Valley").unwrap());
        state.players[0]
            .spellbook
            .push(card_by_name("Bone Spear").unwrap());
    }
    state
}

#[test]
fn pact_requires_payment_and_a_draw_split_before_any_card_is_drawn() {
    let mut state = realm();
    let avatar = state.players[0].avatar_unit_id;
    let action = Action::CastMagic {
        hand_idx: 0,
        caster_id: avatar,
        target_sq: None,
        target_unit: None,
    };
    let registry = StaticScriptRegistry::build();
    assert!(expand_actions_with(&state, 0, &registry).contains(&action));
    apply_action_with::<false, _>(&mut state, 0, action, &registry, &mut Vec::new()).unwrap();
    assert!(state.has_pending_response());
    assert_eq!(state.players[0].atlas.len(), 3);
    assert_eq!(state.players[0].spellbook.len(), 3);
}

fn act(state: &mut GameState, action: Action) -> Result<(), &'static str> {
    apply_action_with::<false, _>(
        state,
        0,
        action,
        &StaticScriptRegistry::build(),
        &mut Vec::new(),
    )
}

fn cast_with(state: &mut GameState, caster: u16) {
    act(
        state,
        Action::CastMagic {
            hand_idx: 0,
            caster_id: caster,
            target_sq: None,
            target_unit: None,
        },
    )
    .unwrap();
}

#[test]
fn pact_rounds_life_loss_up_and_draws_in_the_declared_order() {
    pact_rounds_life_loss_up_and_draws_in_the_declared_order_with_driver();
}

fn pact_rounds_life_loss_up_and_draws_in_the_declared_order_with_driver() {
    use sorcery_engine::engine::DeckChoice;
    let mut state = realm_with_driver();
    let avatar = state.players[0].avatar_unit_id;
    let index = state.unit_index(avatar).unwrap();
    state.units[index].life = 3;
    cast_with(&mut state, avatar);
    assert!(act(&mut state, Action::ChooseSacrifice { sacrifice: true }).is_err());
    act(&mut state, Action::ChooseSacrifice { sacrifice: false }).unwrap();
    assert_eq!(state.avatar_of(0).unwrap().life, 1);
    assert_eq!(state.players[0].atlas.len(), 3);
    assert_eq!(state.players[0].spellbook.len(), 3);
    assert!(act(&mut state, Action::DeclareDrawSplit { sites: 4 }).is_err());
    act(&mut state, Action::DeclareDrawSplit { sites: 1 }).unwrap();
    act(
        &mut state,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
    )
    .unwrap();
    act(
        &mut state,
        Action::DrawChoice {
            deck: DeckChoice::Atlas,
        },
    )
    .unwrap();
    assert!(
        act(
            &mut state,
            Action::DrawChoice {
                deck: DeckChoice::Atlas
            }
        )
        .is_err()
    );
    act(
        &mut state,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
    )
    .unwrap();
    assert_eq!(state.players[0].atlas.len(), 2);
    assert_eq!(state.players[0].spellbook.len(), 1);
    assert!(!state.has_pending_response());
}

#[test]
fn pact_resolves_chains_between_declared_draws() {
    pact_resolves_chains_between_declared_draws_with_driver();
}

fn pact_resolves_chains_between_declared_draws_with_driver() {
    use sorcery_engine::effects::summon_token_at;
    use sorcery_engine::engine::DeckChoice;
    use sorcery_engine::grid::Region;
    use sorcery_engine::state::Artifact;
    let mut state = realm_with_driver();
    let avatar = state.players[0].avatar_unit_id;
    let a = summon_token_at(&mut state, "Bosk Troll", 0, 2, Region::Surface).unwrap();
    let b = summon_token_at(&mut state, "Bosk Troll", 0, 3, Region::Surface).unwrap();
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card_by_name("Chains of Prometheus").unwrap(),
        owner: 0,
        controller: 0,
        sq: 2,
        region: Region::Surface,
        carried_by: None,
        tapped: false,
        facing: 0,
    });
    cast_with(&mut state, avatar);
    act(&mut state, Action::ChooseSacrifice { sacrifice: false }).unwrap();
    act(&mut state, Action::DeclareDrawSplit { sites: 1 }).unwrap();
    act(
        &mut state,
        Action::DrawChoice {
            deck: DeckChoice::Atlas,
        },
    )
    .unwrap();
    assert_eq!(state.players[0].atlas.len(), 2);
    assert_eq!(state.players[0].spellbook.len(), 3);
    assert!(
        act(
            &mut state,
            Action::DrawChoice {
                deck: DeckChoice::Spellbook
            }
        )
        .is_err()
    );
    act(&mut state, Action::ChooseUnit { unit_id: a }).unwrap();
    act(
        &mut state,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
    )
    .unwrap();
    assert!(state.units[state.unit_index(b).unwrap()].tapped);
    act(
        &mut state,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
    )
    .unwrap();
    assert!(!state.has_pending_response());
}

#[test]
fn pact_declared_draw_from_empty_pile_loses_at_the_attempt() {
    pact_declared_draw_from_empty_pile_loses_at_the_attempt_with_driver();
}

fn pact_declared_draw_from_empty_pile_loses_at_the_attempt_with_driver() {
    use sorcery_engine::engine::DeckChoice;
    let mut state = realm_with_driver();
    state.players[0].atlas.clear();
    let avatar = state.players[0].avatar_unit_id;
    cast_with(&mut state, avatar);
    act(&mut state, Action::ChooseSacrifice { sacrifice: false }).unwrap();
    act(&mut state, Action::DeclareDrawSplit { sites: 1 }).unwrap();
    act(
        &mut state,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
    )
    .unwrap();
    assert_ne!(state.phase, Phase::Over);
    act(
        &mut state,
        Action::DrawChoice {
            deck: DeckChoice::Atlas,
        },
    )
    .unwrap();
    assert_eq!(state.phase, Phase::Over);
    assert_eq!(state.winner, Some(1));
    assert!(state.decked_out);
    assert_eq!(state.players[0].cemetery.as_slice(), [card_by_name("Pact with the Devil").unwrap()]);
    assert!(!state.has_pending_response());
}

#[test]
fn pact_sacrifice_ignores_ward_and_black_cat_death_prevention() {
    use sorcery_engine::cards::Keywords;
    use sorcery_engine::effects::summon_token_at;
    use sorcery_engine::grid::Region;
    for name in ["Field Laborers", "Black Cat"] {
        let mut state = realm();
        let caster = summon_token_at(&mut state, name, 0, 2, Region::Surface).unwrap();
        let index = state.unit_index(caster).unwrap();
        state.units[index].extra_keywords.0 |= Keywords::SPELLCASTER;
        state.units[index].ward = true;
        let life = state.avatar_of(0).unwrap().life;
        cast_with(&mut state, caster);
        assert!(
            expand_actions_with(&state, 0, &StaticScriptRegistry::build())
                .contains(&Action::ChooseSacrifice { sacrifice: true })
        );
        act(&mut state, Action::ChooseSacrifice { sacrifice: true }).unwrap();
        assert!(state.unit_index(caster).is_none(), "{name} was sacrificed");
        assert!(
            state.players[0]
                .cemetery
                .contains(&card_by_name(name).unwrap())
        );
        assert_eq!(state.avatar_of(0).unwrap().life, life);
        assert!(
            expand_actions_with(&state, 0, &StaticScriptRegistry::build())
                .contains(&Action::DeclareDrawSplit { sites: 0 })
        );
    }
}

#[test]
fn pact_sacrifice_resolves_deathrite_before_draw_split() {
    pact_sacrifice_resolves_deathrite_before_draw_split_with_driver();
}

fn pact_sacrifice_resolves_deathrite_before_draw_split_with_driver() {
    use sorcery_engine::cards::{CardId, Keywords};
    use sorcery_engine::effects::{EffectCtx, HookFn, ScriptRegistry, summon_token_at};
    use sorcery_engine::grid::Region;
    struct Registry;
    fn deathrite(state: &mut GameState, ctx: &EffectCtx) {
        state.players[ctx.controller as usize]
            .hand
            .push(card_by_name("Lash").unwrap());
    }
    impl ScriptRegistry for Registry {
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            (card.def().name == "Field Laborers").then_some(deathrite)
        }
    }
    let mut state = realm_with_driver();
    let caster = summon_token_at(&mut state, "Field Laborers", 0, 2, Region::Surface).unwrap();
    let index = state.unit_index(caster).unwrap();
    state.units[index].extra_keywords.0 |= Keywords::SPELLCASTER;
    let action = Action::CastMagic {
        hand_idx: 0,
        caster_id: caster,
        target_sq: None,
        target_unit: None,
    };
    apply_action_with::<false, _>(&mut state, 0, action, &Registry, &mut Vec::new()).unwrap();
    apply_action_with::<false, _>(
        &mut state,
        0,
        Action::ChooseSacrifice { sacrifice: true },
        &Registry,
        &mut Vec::new(),
    )
    .unwrap();
    assert!(
        state.players[0]
            .hand
            .contains(&card_by_name("Lash").unwrap())
    );
    assert!(
        state.players[0]
            .cemetery
            .contains(&card_by_name("Field Laborers").unwrap())
    );
    assert!(
        expand_actions_with(&state, 0, &Registry).contains(&Action::DeclareDrawSplit { sites: 1 })
    );
}

#[test]
fn pact_draw_waits_for_nested_deathrite_order_and_cleanup() {
    let [first, replay] = [pact_draw_waits_for_nested_deathrite_order_and_cleanup_with_driver(), pact_draw_waits_for_nested_deathrite_order_and_cleanup_with_driver()];
    assert_eq!(first, replay);

}

fn pact_draw_waits_for_nested_deathrite_order_and_cleanup_with_driver(
) -> Vec<String> {
    use sorcery_engine::cards::{CardId, Keywords};
    #[cfg(feature = "ecs-replay")]
    use sorcery_engine::ecs::snapshot::{attempt, capture, capture_death_parity};
    use sorcery_engine::effects::{
        EffectCtx, HookFn, ScriptRegistry, deal_damage_to_unit_id, summon_token_at,
    };
    use sorcery_engine::engine::DeckChoice;
    use sorcery_engine::grid::Region;

    struct Registry;
    fn kill_hounds(state: &mut GameState, _ctx: &EffectCtx) {
        let ids: Vec<_> = state
            .units
            .iter()
            .filter(|unit| unit.card.def().name == "Hellhounds")
            .map(|unit| unit.id)
            .collect();
        for id in ids {
            deal_damage_to_unit_id(state, id, 20);
        }
    }
    fn record_deathrite(state: &mut GameState, ctx: &EffectCtx) {
        state.players[ctx.controller as usize]
            .hand
            .push(card_by_name("Lash").unwrap());
    }
    impl ScriptRegistry for Registry {
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            match card.def().name {
                "Field Laborers" => Some(kill_hounds),
                "Hellhounds" => Some(record_deathrite),
                _ => None,
            }
        }
    }

    let mut state = realm_with_driver();
    let caster = summon_token_at(&mut state, "Field Laborers", 0, 2, Region::Surface).unwrap();
    let index = state.unit_index(caster).unwrap();
    state.units[index].extra_keywords.0 |= Keywords::SPELLCASTER;
    let enemies =
        [3, 4].map(|sq| summon_token_at(&mut state, "Hellhounds", 1, sq, Region::Surface).unwrap());
    let mut boundaries = Vec::new();
    let mut record = |state: &GameState| {
        let choices = [0, 1].map(|player| expand_actions_with(state, player, &Registry));
        boundaries.push(format!("{choices:?}"));
        #[cfg(feature = "ecs-replay")]
        boundaries.push(capture_death_parity(state).to_string());
    };
    #[cfg(not(feature = "ecs-replay"))]
    cast_with(&mut state, caster);
    #[cfg(feature = "ecs-replay")]
    let root = {
        let cast = Action::CastMagic {
            hand_idx: 0,
            caster_id: caster,
            target_sq: None,
            target_unit: None,
        };
        let started = attempt(&mut state, 0, 0, cast, &Registry);
        assert_eq!(started["result"]["variant"], "Advanced");
        let [route] = started["clause_routes"].as_array().unwrap().as_slice() else {
            panic!("expected one Pact payment route");
        };
        assert_eq!(route["route"], "Native");
        assert_eq!(route["handler"], "PactPrompt");
        let waiting = &started["snapshot"]["pact"]["frame"]["driver"];
        let root = &waiting["stack"][0]["id"];
        assert!(!root.is_null());
        assert_eq!(waiting["decision"]["owner"], *root);
        (root.clone(), waiting["decision"]["id"].clone())
    };
    record(&state);
    let mut trace = Vec::new();
    let sacrifice = Action::ChooseSacrifice { sacrifice: true };
    #[cfg(feature = "ecs-replay")]
    let payment = capture(&state);
    assert!(apply_action_with::<false, _>(&mut state, 1, sacrifice, &Registry, &mut trace).is_err());
    #[cfg(feature = "ecs-replay")]
    assert_eq!(capture(&state), payment);
    apply_action_with::<false, _>(&mut state, 0, sacrifice, &Registry, &mut trace).unwrap();

    let split = Action::DeclareDrawSplit { sites: 1 };
    assert_eq!(state.action_player(), 1);
    assert_eq!(state.pending_declared_draw_source(), None);
    #[cfg(feature = "ecs-replay")]
    let snapshot = capture(&state);
    assert!(apply_action_with::<false, _>(&mut state, 0, split, &Registry, &mut trace).is_err());
    #[cfg(feature = "ecs-replay")]
    assert_eq!(capture(&state), snapshot);
    #[cfg(feature = "ecs-replay")]
    let death_decision = {
        let death = &snapshot["death_flow"]["frames"]["driver"];
        let (id, payment_decision) = &root;
        let [caller, settlement, .., wave] = death["stack"].as_array().unwrap().as_slice() else {
            panic!("expected Pact, settlement and nested Deathrite frames");
        };
        assert_eq!(caller["id"], *id);
        assert_eq!(caller["payload"]["variant"], "Pact");
        assert_eq!(caller["slot"]["fields"], settlement["id"]);
        assert_eq!(death["decision"]["owner"], wave["id"]);
        assert_ne!(death["decision"]["id"], *payment_decision);
        death["decision"]["id"].clone()
    };
    record(&state);
    assert!(state.unit_index(caster).is_some());
    let order = Action::OrderDeathrite {
        unit_id: enemies[1],
    };
    assert!(expand_actions_with(&state, 1, &Registry).contains(&order));
    apply_action_with::<false, _>(&mut state, 1, order, &Registry, &mut trace).unwrap();

    assert!(
        [caster, enemies[0], enemies[1]]
            .iter()
            .all(|&id| state.unit_index(id).is_none())
    );
    assert_eq!(state.players[1].hand.len(), 2);
    assert_eq!(state.players[0].atlas.len(), 3);
    assert_eq!(state.players[0].spellbook.len(), 3);
    assert_eq!(state.action_player(), 0);
    assert!(expand_actions_with(&state, 0, &Registry).contains(&split));
    #[cfg(feature = "ecs-replay")]
    {
        let (id, payment_decision) = root;
        let snapshot = capture(&state);
        let draw = &snapshot["declared_draw"]["frames"];
        let decision = &draw["driver"]["decision"];
        assert_eq!(draw["root"], id);
        assert_eq!(decision["owner"], id);
        assert_ne!(decision["id"], payment_decision);
        assert_ne!(decision["id"], death_decision);
    }
    record(&state);
    let pact = card_by_name("Pact with the Devil").unwrap();
    let draw_actions = [DeckChoice::Atlas, DeckChoice::Spellbook, DeckChoice::Spellbook]
        .map(|deck| Action::DrawChoice { deck });
    for action in [split].into_iter().chain(draw_actions) {
        assert!(!state.players[0].cemetery.contains(&pact));
        apply_action_with::<false, _>(&mut state, 0, action, &Registry, &mut trace).unwrap();
        record(&state);
    }
    let cemetery_copies = state.players[0].cemetery.iter().filter(|&&card| card == pact);
    assert_eq!(cemetery_copies.count(), 1);
    assert!(!state.has_pending_response());
    boundaries
}

#[test]
fn pact_discards_its_pending_draw_when_a_deathrite_draw_ends_the_game() {
    pact_discards_its_pending_draw_when_a_deathrite_draw_ends_the_game_with_driver();
}

fn pact_discards_its_pending_draw_when_a_deathrite_draw_ends_the_game_with_driver() {
    use sorcery_engine::cards::{CardId, Keywords};
    use sorcery_engine::effects::{EffectCtx, HookFn, ScriptRegistry, summon_token_at};
    use sorcery_engine::engine::draw_spellbook;
    use sorcery_engine::grid::Region;
    use sorcery_engine::state::Artifact;

    struct Registry;
    fn deathrite(state: &mut GameState, ctx: &EffectCtx) {
        draw_spellbook(state, ctx.controller, 2);
    }
    impl ScriptRegistry for Registry {
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            (card.def().name == "Field Laborers").then_some(deathrite)
        }
    }

    let mut state = realm_with_driver();
    state.players[0].spellbook.truncate(1);
    let caster = summon_token_at(&mut state, "Field Laborers", 0, 2, Region::Surface).unwrap();
    let index = state.unit_index(caster).unwrap();
    state.units[index].extra_keywords.0 |= Keywords::SPELLCASTER;
    let guards =
        [3, 4].map(|sq| summon_token_at(&mut state, "Bosk Troll", 0, sq, Region::Surface).unwrap());
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card_by_name("Chains of Prometheus").unwrap(),
        owner: 1,
        controller: 1,
        sq: 5,
        region: Region::Surface,
        carried_by: None,
        tapped: false,
        facing: 0,
    });
    cast_with(&mut state, caster);
    let mut trace = Vec::new();
    apply_action_with::<false, _>(
        &mut state,
        0,
        Action::ChooseSacrifice { sacrifice: true },
        &Registry,
        &mut trace,
    )
    .unwrap();
    let tap = Action::ChooseUnit { unit_id: guards[0] };
    assert!(expand_actions_with(&state, 0, &Registry).contains(&tap));
    apply_action_with::<false, _>(&mut state, 0, tap, &Registry, &mut trace).unwrap();

    assert_eq!(state.phase, Phase::Over);
    assert_eq!(state.winner, Some(1));
    assert!(state.decked_out);
    assert!(state.unit_index(caster).is_none());
    assert_eq!(state.pending_declared_draw_source(), None);
    let pact = card_by_name("Pact with the Devil").unwrap();
    assert_eq!(state.players[0].cemetery.iter().filter(|&&card| card == pact).count(), 1);
    assert!(!state.has_pending_response());
}

#[test]
fn pact_at_one_life_reaches_deaths_door_and_still_draws() {
    use sorcery_engine::engine::DeckChoice;
    let mut state = realm();
    let avatar = state.players[0].avatar_unit_id;
    let index = state.unit_index(avatar).unwrap();
    state.units[index].life = 1;
    cast_with(&mut state, avatar);
    act(&mut state, Action::ChooseSacrifice { sacrifice: false }).unwrap();
    assert!(state.avatar_of(0).unwrap().deaths_door);
    act(&mut state, Action::DeclareDrawSplit { sites: 0 }).unwrap();
    for _ in 0..3 {
        act(
            &mut state,
            Action::DrawChoice {
                deck: DeckChoice::Spellbook,
            },
        )
        .unwrap();
    }
    assert_eq!(state.players[0].spellbook.len(), 0);
    assert!(!state.has_pending_response());
}

#[test]
fn pact_at_zero_life_does_not_draw_when_no_life_is_lost() {
    let mut state = realm();
    let avatar = state.players[0].avatar_unit_id;
    let index = state.unit_index(avatar).unwrap();
    state.units[index].life = 0;
    state.units[index].deaths_door = true;
    cast_with(&mut state, avatar);
    act(&mut state, Action::ChooseSacrifice { sacrifice: false }).unwrap();
    assert!(!state.has_pending_response());
    assert_eq!(state.players[0].atlas.len(), 3);
    assert_eq!(state.players[0].spellbook.len(), 3);
    assert!(state.players[0].cemetery.contains(&card_by_name("Pact with the Devil").unwrap()));
}

#[test]
fn river_of_flame_can_cast_and_sacrifice_itself_for_pact() {
    use sorcery_engine::engine::DeckChoice;
    use sorcery_engine::grid::Region;
    let mut state = realm();
    let river = card_by_name("River of Flame").unwrap();
    let pact = card_by_name("Pact with the Devil").unwrap();
    state.sites[3] = Some(Site::played(river, 0, 3));
    let action = Action::CastSiteMagic { hand_idx: 0, sq: 3, region: Region::Underground, target_sq: None };
    assert!(expand_actions_with(&state, 0, &StaticScriptRegistry::build()).contains(&action));
    act(&mut state, action).unwrap();
    assert!(!state.players[0].cemetery.contains(&pact));
    assert!(expand_actions_with(&state, 0, &StaticScriptRegistry::build()).contains(&Action::ChooseSacrifice { sacrifice: true }));
    act(&mut state, Action::ChooseSacrifice { sacrifice: true }).unwrap();
    assert!(state.sites[3].unwrap().is_rubble);
    assert!(state.players[0].cemetery.contains(&river));
    assert!(expand_actions_with(&state, 0, &StaticScriptRegistry::build()).contains(&Action::DeclareDrawSplit { sites: 1 }));
    act(&mut state, Action::DeclareDrawSplit { sites: 0 }).unwrap();
    for _ in 0..3 {
        assert!(!state.players[0].cemetery.contains(&pact));
        act(&mut state, Action::DrawChoice { deck: DeckChoice::Spellbook }).unwrap();
    }
    assert!(state.players[0].cemetery.contains(&pact));
}

#[test]
fn river_cast_choices_validate_control_region_silence_and_spell() {
    use sorcery_engine::grid::Region;
    let mut state = realm();
    state.sites[3] = Some(Site::played(card_by_name("River of Flame").unwrap(), 0, 3));
    let surface = Action::CastSiteMagic { hand_idx: 0, sq: 3, region: Region::Surface, target_sq: None };
    let underground = Action::CastSiteMagic { hand_idx: 0, sq: 3, region: Region::Underground, target_sq: None };
    let underwater = Action::CastSiteMagic { hand_idx: 0, sq: 3, region: Region::Underwater, target_sq: None };
    let void = Action::CastSiteMagic { hand_idx: 0, sq: 3, region: Region::Void, target_sq: None };
    let choices = expand_actions_with(&state, 0, &StaticScriptRegistry::build());
    assert!(choices.contains(&surface));
    assert!(choices.contains(&underground));
    assert!(!choices.contains(&underwater));
    assert!(!choices.contains(&void));
    assert!(act(&mut state.clone(), underwater).is_err());
    assert!(act(&mut state.clone(), void).is_err());
    let mut flooded = state.clone();
    flooded.sites[3].as_mut().unwrap().flooded_at = Some(1);
    assert!(expand_actions_with(&flooded, 0, &StaticScriptRegistry::build()).contains(&underwater));
    assert!(!expand_actions_with(&flooded, 0, &StaticScriptRegistry::build()).contains(&underground));
    assert!(act(&mut flooded.clone(), underwater).is_ok());
    let mut enemy = state.clone();
    enemy.sites[3].as_mut().unwrap().controller = 1;
    assert!(act(&mut enemy, surface).is_err());
    let mut silenced = state.clone();
    silenced.sites[3].as_mut().unwrap().silenced = true;
    assert!(act(&mut silenced, surface).is_err());
    let mut wrong_spell = state.clone();
    wrong_spell.players[0].hand[0] = card_by_name("Bone Spear").unwrap();
    assert!(act(&mut wrong_spell, surface).is_err());
    let mut insufficient = state.clone();
    for sq in 0..20 { if sq != 3 { insufficient.sites[sq] = None; } }
    assert!(act(&mut insufficient, surface).is_err());
}

#[test]
fn river_can_pay_life_without_sacrificing_itself_and_sacrifice_ignores_ward() {
    use sorcery_engine::grid::Region;
    let mut state = realm();
    state.sites[3] = Some(Site::played(card_by_name("River of Flame").unwrap(), 0, 3));
    state.sites[3].as_mut().unwrap().ward = true;
    let cast = Action::CastSiteMagic { hand_idx: 0, sq: 3, region: Region::Surface, target_sq: None };
    let mut life = state.clone();
    act(&mut life, cast).unwrap();
    act(&mut life, Action::ChooseSacrifice { sacrifice: false }).unwrap();
    assert!(!life.sites[3].unwrap().is_rubble);
    assert_eq!(life.avatar_of(0).unwrap().life, 10);
    act(&mut state, cast).unwrap();
    act(&mut state, Action::ChooseSacrifice { sacrifice: true }).unwrap();
    assert!(state.sites[3].unwrap().is_rubble);
}
