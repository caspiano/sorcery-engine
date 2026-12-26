use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{
    EffectCtx, HookFn, ScriptRegistry, deal_damage_to_unit_id, summon_token_at,
};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};

struct Registry;

impl ScriptRegistry for Registry {
    fn deathrite(&self, card: CardId) -> Option<HookFn> {
        match card.def().name {
            "Apprentice Wizard" => Some(|state, ctx| {
                sorcery_engine::engine::draw_spellbook(state, ctx.controller, 1);
            }),
            "Hellhounds" | "Coral-Reef Kelpie" => Some(|_, _| {}),
            _ => None,
        }
    }

    fn end_of_turn(&self, card: CardId) -> Option<HookFn> {
        match card.def().name {
            "Field Laborers" => Some(kill_victims),
            "Bosk Troll" => Some(mark_end_trigger),
            _ => None,
        }
    }
}

fn kill_victims(state: &mut GameState, _ctx: &EffectCtx) {
    let ids: Vec<_> = state
        .units
        .iter()
        .filter(|unit| matches!(unit.card.def().name, "Hellhounds" | "Apprentice Wizard"))
        .map(|unit| unit.id)
        .collect();
    for id in ids {
        deal_damage_to_unit_id(state, id, 30);
    }
}

fn mark_end_trigger(state: &mut GameState, ctx: &EffectCtx) {
    state.players[ctx.controller as usize]
        .hand
        .push(card_by_name("Lash").unwrap());
}

fn realm() -> GameState {
    let deck = || DeckSpec {
        collection: vec![],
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
    state
}

fn act(state: &mut GameState, player: u8, action: Action) {
    apply_action_with::<false, _>(state, player, action, &Registry, &mut Vec::new()).unwrap();
}

#[test]
fn deathrites_interrupt_remaining_end_triggers_and_keep_the_current_turn() {
    let [first, replay] = [trace_end_turn(), trace_end_turn()];
    assert_eq!(first, replay);
}

fn trace_end_turn() -> Vec<String> {
    let mut state = realm();
    let mut boundaries = Vec::new();
    let mut act = |state: &mut GameState, player, action| {
        let mut trace = Vec::new();
        let result = apply_action_with::<true, _>(state, player, action, &Registry, &mut trace);
        let offers = [0, 1].map(|player| expand_actions_with(state, player, &Registry));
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
    let killer = summon_token_at(&mut state, "Field Laborers", 0, 3, Region::Surface).unwrap();
    summon_token_at(&mut state, "Bosk Troll", 0, 4, Region::Surface).unwrap();
    let hound = summon_token_at(&mut state, "Hellhounds", 1, 5, Region::Surface).unwrap();
    let wizard = summon_token_at(&mut state, "Apprentice Wizard", 1, 6, Region::Surface).unwrap();
    let hound_slot = state.unit_index(hound).unwrap();
    state.units[hound_slot].tapped = true;
    let strongest = [7, 8]
        .map(|sq| summon_token_at(&mut state, "Cave Trolls", 1, sq, Region::Surface).unwrap());
    let spell = card_by_name("Bone Spear").unwrap();
    state.players[1].spellbook.push(spell);
    let chains = state.alloc_id();
    state.artifacts.push(Artifact {
        id: chains,
        card: card_by_name("Chains of Prometheus").unwrap(),
        owner: 1,
        controller: 1,
        sq: 6,
        region: Region::Surface,
        carried_by: None,
        facing: 0,
        tapped: false,
    });

    act(&mut state, 0, Action::EndTurn).unwrap();
    #[cfg(feature = "ecs-replay")]
    let before = sorcery_engine::ecs::snapshot::capture(&state);
    act(&mut state, 0, Action::OrderEndTrigger { source_id: killer }).unwrap();
    #[cfg(feature = "ecs-replay")]
    {
        let snapshot = sorcery_engine::ecs::snapshot::capture(&state);
        let driver = &snapshot["death_flow"]["frames"]["driver"];
        let stack = driver["stack"].as_array().unwrap();
        assert_eq!(stack.len(), 3);
        assert_eq!(stack[0]["id"], before["end_triggers"]["frames"]["root"]);
        assert_eq!(stack[0]["payload"]["variant"], "Turn");
        assert_eq!(stack[0]["payload"]["fields"]["variant"], "EndTriggers");
        assert_eq!(stack[0]["slot"]["fields"], stack[1]["id"]);
        assert_eq!(stack[1]["payload"]["variant"], "Settlement");
        assert_eq!(driver["decision"]["owner"], stack[2]["id"]);
    }
    assert_eq!((state.active_player, state.turn), (0, 3));
    assert!(state.players[0].hand.is_empty());
    let order = Action::OrderDeathrite { unit_id: wizard };
    assert!(expand_actions_with(&state, 1, &Registry).contains(&order));
    act(&mut state, 1, order).unwrap();
    assert_eq!((state.active_player, state.turn), (0, 3));
    assert!(state.players[0].hand.is_empty());
    assert_eq!(state.players[1].hand.as_slice(), &[spell]);
    let tap = Action::ChooseUnit {
        unit_id: strongest[0],
    };
    assert!(expand_actions_with(&state, 0, &Registry).contains(&tap));
    #[cfg(feature = "ecs-replay")]
    {
        let snapshot = sorcery_engine::ecs::snapshot::capture(&state);
        assert!(snapshot["draw_flow"].is_null());
        let death = &snapshot["death_flow"];
        assert_eq!(death["continuation"]["variant"], "EndTriggers");
        let driver = &death["frames"]["driver"];
        let [caller, settlement, wave, draw] = driver["stack"].as_array().unwrap().as_slice() else {
            panic!("expected the end-turn caller and the death wave's draw decision");
        };
        assert_eq!(caller["id"], before["end_triggers"]["frames"]["root"]);
        assert_eq!(caller["slot"]["fields"], settlement["id"]);
        assert_eq!(wave["payload"]["variant"], "Wave");
        assert_eq!(draw["payload"]["variant"], "Draw");
        assert_eq!(wave["slot"]["fields"], draw["id"]);
        assert_eq!(driver["decision"]["owner"], draw["id"]);
    }
    // The turn, settlement and death wave are suspended behind this draw.
    // A rejected owner or target must leave the same child and RNG cursor.
    let mut clean = state.clone();
    let seed = state.seed;
    let waiting = format!("{state:?}");
    for (player, reply) in [(1, tap), (0, Action::ChooseUnit { unit_id: u16::MAX })] {
        assert!(act(&mut state, player, reply).is_err());
        assert_eq!(format!("{state:?}"), waiting);
        assert_eq!(state.seed, seed);
    }
    act(&mut state, 0, tap).unwrap();
    act(&mut clean, 0, tap).unwrap();
    assert_eq!(format!("{state:?}"), format!("{clean:?}"));
    assert_eq!(state.seed, seed);
    let resumed = format!("{state:?}");
    assert!(act(&mut state, 0, tap).is_err());
    assert_eq!(format!("{state:?}"), resumed);
    assert_eq!(state.players[1].hand.as_slice(), &[spell]);

    assert_eq!(
        (state.active_player, state.turn, state.phase),
        (1, 4, Phase::Start)
    );
    assert_eq!(
        state.players[0].hand.as_slice(),
        &[card_by_name("Lash").unwrap()]
    );
    assert!(
        [hound, wizard]
            .iter()
            .all(|&id| state.unit_index(id).is_none())
    );
    boundaries
}

#[test]
fn deaths_at_flood_expiry_settle_before_after_turn_trinkets_return() {
    expiry_with_driver();
}

fn expiry_with_driver() {
    let mut state = realm();
    state.sites[3].as_mut().unwrap().temporary_flood_at = Some(1);
    let victims: [u16; 2] = std::array::from_fn(|_| {
        summon_token_at(&mut state, "Coral-Reef Kelpie", 0, 3, Region::Underwater).unwrap()
    });
    let id = state.alloc_id();
    let trinket = card_by_name("Torshammar Trinket").unwrap();
    state.artifacts.push(Artifact {
        id,
        card: trinket,
        owner: 0,
        controller: 0,
        sq: 4,
        region: Region::Surface,
        carried_by: None,
        tapped: false,
        facing: 0,
    });

    act(&mut state, 0, Action::EndTurn);
    assert_eq!((state.active_player, state.turn), (0, 3));
    assert!(state.artifacts.iter().any(|a| a.id == id));
    let order = Action::OrderDeathrite {
        unit_id: victims[1],
    };
    assert!(expand_actions_with(&state, 0, &Registry).contains(&order));
    act(&mut state, 0, order);

    assert_eq!(
        (state.active_player, state.turn, state.phase),
        (1, 4, Phase::Start)
    );
    assert!(victims.iter().all(|&id| state.unit_index(id).is_none()));
    assert!(!state.artifacts.iter().any(|a| a.id == id));
    assert!(state.players[0].hand.contains(&trinket));
}

#[test]
fn expiry_and_trinket_deaths_share_one_turn_and_cancel_on_deck_out() {
    // Synthetic Deathrites isolate timing. Damage after healing becomes lethal
    // only when the trinkets return, creating a second settlement on this turn.
    struct Expiry;
    impl ScriptRegistry for Expiry {
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            if card.def().name == "Coral-Reef Kelpie" {
                Some(|state, _| {
                    for unit in &mut state.units {
                        if matches!(unit.card.def().name, "Hellhounds" | "Apprentice Wizard") {
                            unit.damage = unit.card.def().defence.unwrap_or(1) as i16;
                        }
                    }
                })
            } else {
                Registry.deathrite(card)
            }
        }
    }

    let mut state = realm();
    state.sites[3].as_mut().unwrap().temporary_flood_at = Some(1);
    let kelpies: [u16; 2] = std::array::from_fn(|_| {
        summon_token_at(&mut state, "Coral-Reef Kelpie", 0, 3, Region::Underwater).unwrap()
    });
    let trinket = card_by_name("Torshammar Trinket").unwrap();
    let bearers = ["Hellhounds", "Apprentice Wizard"].map(|name| {
        let unit = summon_token_at(&mut state, name, 1, 4, Region::Surface).unwrap();
        let id = state.alloc_id();
        state.artifacts.push(Artifact {
            id,
            card: trinket,
            owner: 1,
            controller: 1,
            sq: 4,
            region: Region::Surface,
            carried_by: Some(unit),
            tapped: false,
            facing: 0,
        });
        unit
    });
    let respond = |state: &mut GameState, player, action| {
        apply_action_with::<false, _>(state, player, action, &Expiry, &mut Vec::new())
    };
    respond(&mut state, 0, Action::EndTurn).unwrap();
    #[cfg(feature = "ecs-replay")]
    let first = sorcery_engine::ecs::snapshot::capture(&state);
    respond(
        &mut state,
        0,
        Action::OrderDeathrite {
            unit_id: kelpies[0],
        },
    )
    .unwrap();
    assert_eq!((state.turn, state.active_player), (3, 0));
    assert_eq!(
        state.players[1]
            .hand
            .iter()
            .filter(|&&card| card == trinket)
            .count(),
        2
    );
    #[cfg(feature = "ecs-replay")]
    {
        let second = sorcery_engine::ecs::snapshot::capture(&state);
        let mut roots = Vec::new();
        for (snapshot, stage) in [(&first, "AfterTurn"), (&second, "AdvanceTurn")] {
            let driver = &snapshot["death_flow"]["frames"]["driver"];
            let stack = driver["stack"].as_array().unwrap();
            assert_eq!(stack.len(), 3);
            assert_eq!(stack[0]["payload"]["variant"], "Turn");
            assert_eq!(stack[0]["payload"]["fields"]["variant"], stage);
            assert_eq!(stack[1]["parent"], stack[0]["id"]);
            assert_eq!(stack[2]["parent"], stack[1]["id"]);
            assert_eq!(driver["decision"]["owner"], stack[2]["id"]);
            roots.push(stack[0]["id"].clone());
        }
        assert_eq!(roots[0], roots[1]);
    }
    let order = Action::OrderDeathrite {
        unit_id: bearers[1],
    };
    let before = format!("{state:?}");
    assert!(respond(&mut state, 0, order).is_err());
    assert_eq!(before, format!("{state:?}"));
    let mut terminal = state.clone();
    respond(&mut terminal, 1, order).unwrap();
    assert_eq!(
        (terminal.phase, terminal.turn, terminal.active_player),
        (Phase::Over, 3, 0)
    );
    assert!(!terminal.has_pending_response());
    assert!(bearers.iter().all(|&id| terminal.unit_index(id).is_none()));
    state.players[1]
        .spellbook
        .push(card_by_name("Lash").unwrap());
    respond(&mut state, 1, order).unwrap();
    assert_eq!(
        (state.phase, state.turn, state.active_player),
        (Phase::Start, 4, 1)
    );
    assert!(bearers.iter().all(|&id| state.unit_index(id).is_none()));
}

#[test]
fn deck_out_between_draws_cancels_the_suspended_end_phase() {
    struct DrawTwice;
    impl ScriptRegistry for DrawTwice {
        fn end_of_turn(&self, card: CardId) -> Option<HookFn> {
            match card.def().name {
                "Field Laborers" => Some(|state, ctx| {
                    sorcery_engine::engine::draw_spellbook(state, ctx.controller, 2);
                }),
                _ => None,
            }
        }
    }
    let mut state = realm();
    summon_token_at(&mut state, "Field Laborers", 0, 3, Region::Surface).unwrap();
    let strongest = [7, 8]
        .map(|sq| summon_token_at(&mut state, "Cave Trolls", 0, sq, Region::Surface).unwrap());
    state.players[0]
        .spellbook
        .push(card_by_name("Lash").unwrap());
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card_by_name("Chains of Prometheus").unwrap(),
        owner: 0,
        controller: 0,
        sq: 6,
        region: Region::Surface,
        carried_by: None,
        facing: 0,
        tapped: false,
    });
    let respond = |state: &mut GameState, action| {
        apply_action_with::<false, _>(state, 0, action, &DrawTwice, &mut Vec::new())
    };
    respond(&mut state, Action::EndTurn).unwrap();
    let tap = Action::ChooseUnit {
        unit_id: strongest[0],
    };
    assert!(expand_actions_with(&state, 0, &DrawTwice).contains(&tap));
    respond(&mut state, tap).unwrap();
    assert_eq!(
        (state.phase, state.turn, state.winner),
        (Phase::Over, 3, Some(1))
    );
    assert!(!state.has_pending_response(), "Frames");
    assert!(respond(&mut state, tap).is_err());
}
