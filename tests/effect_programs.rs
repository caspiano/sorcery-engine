use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::NoopRegistry;
#[cfg(feature = "ecs-replay")]
use sorcery_engine::effects::{HookFn, ScriptRegistry, deal_damage_to_unit_id, summon_token_at};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format,
};
#[cfg(feature = "ecs-replay")]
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
        *slot = Some(Site::played(card("Valley"), 0, sq as u8));
    }
    state.players[0].hand.push(card("Divine Healing"));
    state
}

fn cast_healing(state: &GameState) -> Action {
    Action::CastMagic {
        hand_idx: 0,
        caster_id: state.players[0].avatar_unit_id,
        target_sq: None,
        target_unit: None,
    }
}

fn set_avatar_life(state: &mut GameState, player: usize, life: i16, deaths_door: bool) {
    let slot = state
        .unit_index(state.players[player].avatar_unit_id)
        .unwrap();
    state.units[slot].life = life;
    state.units[slot].deaths_door = deaths_door;
}

#[test]
fn divine_healing_respects_life_cap_and_deaths_door() {
    for (life, door, expected) in [(8, false, 15), (18, false, 20), (0, true, 0)] {
        let mut state = realm();
        set_avatar_life(&mut state, 0, life, door);
        set_avatar_life(&mut state, 1, 9, false);
        let cast = cast_healing(&state);
        let offers = expand_actions_with(&state, 0, &NoopRegistry);
        assert_eq!(
            offers
                .into_iter()
                .filter(|action| matches!(action, Action::CastMagic { .. }))
                .collect::<Vec<_>>(),
            [cast]
        );
        let mana = state.available_mana(0);
        let mut trace = Vec::new();
        apply_action_with::<true, _>(&mut state, 0, cast, &NoopRegistry, &mut trace).unwrap();
        assert_eq!(state.available_mana(0), mana - 1);
        let avatar = state.avatar_of(0).unwrap();
        assert_eq!((avatar.life, avatar.deaths_door), (expected, door));
        assert_eq!(state.avatar_of(1).unwrap().life, 9);
        assert_eq!(
            state.players[0].cemetery.as_slice(),
            &[card("Divine Healing")]
        );
        assert!(!state.has_pending_response());
    }
}

#[test]
#[cfg(feature = "ecs-replay")]
fn divine_healing_program_applies_once_before_ordered_deathrites() {
    use sorcery_engine::ecs::snapshot::{attempt, capture, capture_death_parity};

    struct Deathrites;
    impl ScriptRegistry for Deathrites {
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            (card.def().name == "Field Laborers").then_some(|state, _| {
                let caster = state.players[0].avatar_unit_id;
                deal_damage_to_unit_id(state, caster, 1);
            })
        }
    }

    let [first, replay] = [(); 2].map(|()| {
        let mut state = realm();
        set_avatar_life(&mut state, 0, 12, false);
        let doomed = [7, 8].map(|sq| {
            let unit =
                summon_token_at(&mut state, "Field Laborers", 1, sq, Region::Surface).unwrap();
            deal_damage_to_unit_id(&mut state, unit, 20);
            unit
        });
        let cast = cast_healing(&state);
        let started = attempt(&mut state, 0, 0, cast, &Deathrites);
        assert_eq!(started["result"]["variant"], "Advanced");
        assert_eq!(state.avatar_of(0).unwrap().life, 19);
        let [route] = started["clause_routes"].as_array().unwrap().as_slice() else {
            panic!("expected one typed healing clause");
        };
        assert_eq!(route["route"], "Program");
        assert_eq!(route["handler"], "HealController");
        let raw = capture(&state);
        let continuation = &raw["death_flow"]["continuation"];
        assert_eq!(continuation["variant"], "Program");
        assert_eq!(continuation["fields"]["pc"], 1);
        let order = Action::OrderDeathrite { unit_id: doomed[1] };
        assert_eq!(state.action_player(), 1);
        assert!(expand_actions_with(&state, 1, &Deathrites).contains(&order));
        let waiting = capture(&state);
        let waiting_parity = capture_death_parity(&state);
        let refused = attempt(&mut state, 1, 0, order, &Deathrites);
        assert_eq!(refused["result"]["variant"], "Refused");
        assert_eq!(capture(&state), waiting);
        let resolved = attempt(&mut state, 2, 1, order, &Deathrites);
        assert_eq!(resolved["result"]["variant"], "Advanced");
        assert_eq!(state.avatar_of(0).unwrap().life, 17);
        assert_eq!(
            state.players[0].cemetery.as_slice(),
            &[card("Divine Healing")]
        );
        assert!(!state.has_pending_response());

        let transcript = [started, refused, resolved].map(|record| {
            ["result", "offers", "events", "random", "observations"]
                .map(|field| record[field].to_string())
        });
        (transcript, waiting_parity, capture_death_parity(&state))
    });
    assert_eq!(first, replay);

}

#[test]
#[cfg(feature = "ecs-replay")]
fn poison_nova_batches_other_nearby_minions_before_deathrites() {
    use sorcery_engine::ecs::snapshot::{attempt, capture, capture_death_parity};
    use sorcery_engine::effects::NativeCast;
    use sorcery_engine::StaticScriptRegistry;

    struct NovaRegistry(StaticScriptRegistry);
    impl ScriptRegistry for NovaRegistry {
        fn on_cast(&self, card: CardId) -> Option<HookFn> {
            self.0.on_cast(card)
        }

        fn native_cast(&self, card: CardId) -> Option<NativeCast> {
            self.0.native_cast(card)
        }

        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            matches!(card.def().name, "Field Laborers" | "Hellhounds").then_some(|_, _| {})
        }
    }

    let registry = NovaRegistry(StaticScriptRegistry::build());
    let spell = card("Poison Nova");
    let [first, replay] = [(); 2].map(|()| {
        let mut state = realm();
        state.sites[2] = Some(Site::played(card("Active Volcano"), 0, 2));
        state.players[0].hand[0] = spell;
        let opponent = state.unit_index(state.players[1].avatar_unit_id).unwrap();
        state.units[opponent].sq = 7;
        let caster =
            summon_token_at(&mut state, "Apprentice Wizard", 0, 2, Region::Surface).unwrap();
        let ally = summon_token_at(&mut state, "Bosk Troll", 0, 3, Region::Surface).unwrap();
        let doomed = [("Field Laborers", 7), ("Hellhounds", 8)]
            .map(|(name, sq)| summon_token_at(&mut state, name, 1, sq, Region::Surface).unwrap());
        let warded = summon_token_at(&mut state, "Bosk Troll", 1, 6, Region::Surface).unwrap();
        let phoenix =
            summon_token_at(&mut state, "Askelon Phoenix", 1, 7, Region::Surface).unwrap();
        let below = summon_token_at(&mut state, "Cave Trolls", 1, 7, Region::Underground).unwrap();
        let distant = summon_token_at(&mut state, "Bosk Troll", 1, 14, Region::Surface).unwrap();
        let warded_slot = state.unit_index(warded).unwrap();
        state.units[warded_slot].ward = true;
        let cast = Action::CastMagic {
            hand_idx: 0,
            caster_id: caster,
            target_sq: None,
            target_unit: None,
        };
        assert!(expand_actions_with(&state, 0, &registry).contains(&cast));
        let started = attempt(&mut state, 0, 0, cast, &registry);
        assert_eq!(started["result"]["variant"], "Advanced");
        let [route] = started["clause_routes"].as_array().unwrap().as_slice() else {
            panic!("expected one native damage clause");
        };
        assert_eq!(route["route"], "Native");
        assert_eq!(route["handler"], "AreaDamage");
        let raw = capture(&state);
        let continuation = &raw["death_flow"]["continuation"];
        assert_eq!(continuation["variant"], "Program");
        assert_eq!(continuation["fields"]["pc"], 1);
        assert_eq!(state.action_player(), 1, "Frames: {}", started["events"]);
        let offers = doomed.map(|unit_id| Action::OrderDeathrite { unit_id });
        assert_eq!(expand_actions_with(&state, 1, &registry), offers);
        let waiting = capture_death_parity(&state);
        for id in [ally, doomed[0], doomed[1]] {
            assert_eq!(
                waiting["units"][state.unit_index(id).unwrap()]["marked_for_death"],
                true
            );
        }
        assert!(!state.units[state.unit_index(warded).unwrap()].ward);
        assert!(!state.players[0].cemetery.contains(&spell));
        let assert_survivors = |state: &GameState| {
            for id in [caster, warded, phoenix, below, distant] {
                let survivor = state.units[state.unit_index(id).unwrap()];
                assert_eq!(survivor.damage, 0);
            }
            assert_eq!(state.avatar_of(0).unwrap().life, 20);
            assert_eq!(state.avatar_of(1).unwrap().life, 20);
            assert_eq!(
                state.units[state.unit_index(phoenix).unwrap()].temp_power,
                1
            );
        };
        assert_survivors(&state);
        let resolved = attempt(&mut state, 1, 1, offers[1], &registry);
        assert_eq!(resolved["result"]["variant"], "Advanced");
        assert!(!state.has_pending_response());
        assert_survivors(&state);
        for id in [ally, doomed[0], doomed[1]] {
            assert!(state.unit_index(id).is_none());
        }
        assert_eq!(
            state.players[0].cemetery.as_slice(),
            &[card("Bosk Troll"), spell]
        );
        assert_eq!(state.players[1].cemetery.len(), 2);

        let transcript = [started, resolved].map(|record| {
            ["result", "offers", "events", "random", "observations"]
                .map(|field| record[field].to_string())
        });
        (transcript, waiting, capture_death_parity(&state))
    });
    assert_eq!(first, replay);

}

#[test]
fn runtime_only_operands_preserve_target_and_order() {
    use sorcery_engine::{
        ecs::execute_hook,
        effects::{EffectCtx, EffectOp::*, HookKind, OpLoc, OpTarget, summon_token_at},
        grid::Region,
    };
    for selected in [false, true] {
        let mut s = realm();
        let source = summon_token_at(&mut s, "Bosk Troll", 0, 6, Region::Surface).unwrap();
        let victim = summon_token_at(&mut s, "Brown Bears", 1, 7, Region::Surface).unwrap();
        let ctx = EffectCtx {
            source_card: card("Bosk Troll"),
            source_unit: Some(source),
            controller: 0,
            sq: 6,
            region: Region::Surface,
            target_unit: Some(victim),
            target_sq: Some(8),
        };
        let (target, moved, untouched, original, count) = if selected {
            (OpTarget::ChosenUnit, victim, source, 6, 2)
        } else {
            (OpTarget::SelfUnit, source, victim, 7, 1)
        };
        let ops = [
            DisableUnit { target },
            SilenceUnit { target },
            MoveTo { target, dest: OpLoc::ChosenSq },
            ForceRegion { target, region: Region::Underground },
            ConjureTreasure { count, at: OpLoc::TargetUnitSq },
        ];
        execute_hook::<false>(&mut s, &ctx, &ops, HookKind::Genesis, &mut vec![]);
        let unit = &s.units[s.unit_index(moved).unwrap()];
        assert!(unit.disabled && unit.silenced);
        assert_eq!((unit.sq, unit.region), (8, Region::Underground));
        let other = &s.units[s.unit_index(untouched).unwrap()];
        assert!(!other.disabled && !other.silenced);
        assert_eq!((other.sq, other.region), (original, Region::Surface));
        assert_eq!(s.artifacts.len(), usize::from(count));
        // Location must resolve after movement, even when the source moved.
        let at = if selected { 8 } else { 7 };
        assert!(s.artifacts.iter().all(|a| a.sq == at && a.controller == 0));
    }
}
