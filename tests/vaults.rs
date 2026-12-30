use sorcery_engine::session::Player;
use sorcery_engine::engine::{CastSource, CastTarget, MovementTarget};
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::card_by_name;
use sorcery_engine::engine::{Action, DeckSpec, apply_action_with, create_game_in_format, ResponseTarget};
use sorcery_engine::grid::{CardinalDirection, Loc, Region, bit};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn realm() -> GameState {
    realm_with_driver()
}

fn realm_with_driver() -> GameState {
    let deck = || DeckSpec { collection: Vec::new(), avatar: card_by_name("Avatar of Earth").unwrap(), spellbook: vec![], atlas: vec![] };
    let mut state = create_game_in_format([deck(), deck()], 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card_by_name("Valley").unwrap(), 0, sq as u8));
    }
    state.sites[3] = Some(Site::played(card_by_name("Vaults of Zul").unwrap(), 0, 3));
    for player in 0..2 {
        for _ in 0..4 {
            state.players[player].atlas.push(card_by_name("Valley").unwrap());
            state.players[player].spellbook.push(card_by_name("Bone Spear").unwrap());
        }
    }
    state
}

fn act(state: &mut GameState, player: u8, action: Action) -> Result<(), &'static str> {
    apply_action_with::<false, _>(state, player, action, &StaticScriptRegistry::build(), &mut Vec::new())
}

#[test]
fn vaults_requires_declaring_a_split_when_an_avatar_stops_there() {
    let mut state = realm();
    let avatar = state.players[0].avatar_unit_id;
    act(&mut state, 0, Action::MoveUnit { unit_id: avatar, dest: Loc { sq: 3, region: Region::Surface } }).unwrap();
    assert!(state.has_pending_response());
    assert_eq!(state.players[0].atlas.len(), 4);
    assert_eq!(state.players[0].spellbook.len(), 4);
    assert!(expand_actions_with(&state, 0, &StaticScriptRegistry::build()).contains(&Action::DeclareDrawSplit { sites: 1 }));
}

#[test]
fn declared_draw_keeps_two_chains_choices_on_one_child() {
    use sorcery_engine::effects::summon_token_at;
    use sorcery_engine::engine::DeckChoice;
    use sorcery_engine::state::Artifact;

    let mut state = realm_with_driver();
    let minions = [5, 6, 7, 8].map(|sq| {
        summon_token_at(&mut state, "Hellhounds", 0, sq, Region::Surface).unwrap()
    });
    for player in [0, 1] {
        let id = state.alloc_id();
        state.artifacts.push(Artifact {
            id, card: card_by_name("Chains of Prometheus").unwrap(),
            owner: player, controller: player, sq: 3, region: Region::Surface,
            carried_by: None, tapped: false, facing: 0,
        });
    }
    let avatar = state.players[0].avatar_unit_id;
    act(&mut state, 0, Action::MoveUnit {
        unit_id: avatar, dest: Loc { sq: 3, region: Region::Surface },
    }).unwrap();
    let source = card_by_name("Vaults of Zul");
    let split = Action::DeclareDrawSplit { sites: 0 };
    let draw = Action::DrawChoice { deck: DeckChoice::Spellbook };
    assert_eq!(state.pending_choice_source(Player::P0, split), source);
    assert_eq!(state.pending_choice_source(Player::P1, split), None);
    assert_eq!(state.pending_choice_source(Player::P0, Action::DeclareDrawSplit { sites: 4 }), None);
    assert_eq!(state.pending_choice_source(Player::P0, draw), None);
    act(&mut state, 0, split).unwrap();
    assert_eq!(state.pending_choice_source(Player::P0, split), None);
    assert_eq!(state.pending_choice_source(Player::P0, draw), source);
    assert_eq!(state.pending_choice_source(Player::P1, draw), None);
    assert_eq!(state.pending_choice_source(Player::P0, Action::DrawChoice { deck: DeckChoice::Atlas }), None);
    let tap = |unit_id| Action::ChooseUnit { unit_id };
    act(&mut state, 0, draw).unwrap();
    assert_eq!(state.pending_declared_draw_source(), source);
    assert_eq!(state.pending_choice_source(Player::P0, draw), None);
    assert_ne!(state.pending_choice_source(Player::P0, tap(minions[0])), source);
    #[cfg(feature = "serde")]
    let before = sorcery_engine::ecs::snapshot::capture(&state);
    act(&mut state, 0, tap(minions[0])).unwrap();
    assert_eq!(state.players[0].hand.len(), 1);
    let offered = expand_actions_with(&state, 0, &StaticScriptRegistry::build());
    assert_eq!(offered, minions[1..].iter().copied().map(tap).collect::<Vec<_>>());
    #[cfg(feature = "serde")]
    {
        let after = sorcery_engine::ecs::snapshot::capture(&state);
        let first = &before["declared_draw"]["frames"]["driver"]["decision"];
        let next = &after["declared_draw"]["frames"]["driver"]["decision"];
        assert!(before["draw_flow"].is_null() && after["draw_flow"].is_null());
        assert_eq!(first["owner"], next["owner"]);
        assert_ne!(first["id"], next["id"]);
    }
    let mut queued = state.clone();
    sorcery_engine::engine::draw_spellbook(&mut queued, 0, 1);
    assert_eq!(queued.players[0].hand.len(), 1);
    assert_eq!(expand_actions_with(&queued, 0, &StaticScriptRegistry::build()), offered);
    act(&mut queued, 0, tap(minions[1])).unwrap();
    assert_eq!(queued.players[0].hand.len(), 2);
    act(&mut queued, 0, tap(minions[2])).unwrap();
    act(&mut queued, 0, draw).unwrap();
    act(&mut queued, 0, draw).unwrap();
    assert_eq!(queued.players[0].hand.len(), 4);
    assert!(!queued.has_pending_response());
    assert_eq!(state.players[0].hand.len(), 1);

    act(&mut state, 0, tap(minions[1])).unwrap();
    assert_eq!(state.pending_choice_source(Player::P0, draw), source);
    act(&mut state, 0, draw).unwrap();
    act(&mut state, 0, tap(minions[2])).unwrap();
    act(&mut state, 0, draw).unwrap();
    assert!(minions.into_iter().all(|id| state.units[state.unit_index(id).unwrap()].tapped));
    assert_eq!(state.players[0].hand.len(), 3);
    assert!(!state.has_pending_response());
    assert_eq!(state.pending_choice_source(Player::P0, draw), None);
}

fn finish_draw(state: &mut GameState, player: u8) {
    use sorcery_engine::engine::DeckChoice;
    act(state, player, Action::DeclareDrawSplit { sites: 1 }).unwrap();
    act(state, player, Action::DrawChoice { deck: DeckChoice::Atlas }).unwrap();
    for _ in 0..2 { act(state, player, Action::DrawChoice { deck: DeckChoice::Spellbook }).unwrap(); }
}

fn evict_from_west(state: &mut GameState) {
    state.sites[0] = Some(Site::played(card_by_name("Pond").unwrap(), 0, 0));
    state.players[0].hand.push(card_by_name("Wave of Eviction").unwrap());
    let caster_id = state.players[0].avatar_unit_id;
    let enemy = state.unit_index(state.players[1].avatar_unit_id).unwrap();
    state.units[enemy].sq = 2;
    act(state, 0, Action::CastSpell {
        source: CastSource::Hand(0),
        caster_id,
        target: CastTarget::Movement(MovementTarget::Line { origin: 0, direction: CardinalDirection::East }),
    }).unwrap();
}

#[test]
fn wave_of_eviction_resolves_a_vaults_stop_before_repeating_the_push() {
    let mut state = realm();
    evict_from_west(&mut state);
    assert_eq!(state.avatar_of(1).unwrap().sq, 3);
    assert!(state.sites[3].unwrap().vault_claimed);
    assert_eq!(state.action_player(), 1);
    assert_eq!(state.terrain_masks().water & bit(4), 0);

    finish_draw(&mut state, 1);
    assert_eq!(state.avatar_of(1).unwrap().sq, 4);
    assert_ne!(state.terrain_masks().water & bit(4), 0);
    assert!(!state.has_pending_response());
    assert_eq!(state.action_player(), 0);
}

#[test]
fn wave_of_eviction_does_not_resume_after_the_vaults_draw_ends_the_game() {
    let mut state = realm();
    state.players[1].atlas.clear();
    evict_from_west(&mut state);
    act(&mut state, 1, Action::DeclareDrawSplit { sites: 1 }).unwrap();
    act(&mut state, 1, Action::DrawChoice { deck: sorcery_engine::engine::DeckChoice::Atlas }).unwrap();
    assert_eq!(state.phase, Phase::Over);
    assert_eq!(state.winner, Some(0));
    assert_eq!(state.avatar_of(1).unwrap().sq, 3);
    assert_eq!(state.terrain_masks().water & bit(4), 0);
}

#[test]
fn vaults_skips_the_players_next_actual_turn_once() {
    use sorcery_engine::engine::DeckChoice;
    let mut state = realm();
    let avatar = state.players[0].avatar_unit_id;
    act(&mut state, 0, Action::MoveUnit { unit_id: avatar, dest: Loc { sq: 3, region: Region::Surface } }).unwrap();
    finish_draw(&mut state, 0);
    assert!(!state.has_pending_response());
    act(&mut state, 0, Action::EndTurn).unwrap();
    assert_eq!((state.active_player, state.turn), (1, 4));
    act(&mut state, 1, Action::DrawChoice { deck: DeckChoice::Atlas }).unwrap();
    act(&mut state, 1, Action::EndTurn).unwrap();
    assert_eq!((state.active_player, state.turn), (1, 5));
    assert!(state.units[state.unit_index(avatar).unwrap()].tapped);
    act(&mut state, 1, Action::DrawChoice { deck: DeckChoice::Atlas }).unwrap();
    act(&mut state, 1, Action::EndTurn).unwrap();
    assert_eq!((state.active_player, state.turn), (0, 6));
}

#[test]
fn vaults_played_under_an_avatar_does_not_trigger() {
    let mut state = realm();
    state.sites[2] = None;
    state.players[0].hand.push(card_by_name("Vaults of Zul").unwrap());
    act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 2 }).unwrap();
    assert!(!state.has_pending_response());
    assert!(!state.sites[2].unwrap().vault_claimed);
}

#[test]
fn vaults_claim_is_shared_by_both_avatars() {
    let mut state = realm();
    let first = state.players[0].avatar_unit_id;
    act(&mut state, 0, Action::MoveUnit { unit_id: first, dest: Loc { sq: 3, region: Region::Surface } }).unwrap();
    finish_draw(&mut state, 0);
    state.active_player = 1;
    state.turn = 4;
    state.phase = Phase::Main;
    let second = state.players[1].avatar_unit_id;
    let index = state.unit_index(second).unwrap();
    state.units[index].sq = 4;
    act(&mut state, 1, Action::MoveUnit { unit_id: second, dest: Loc { sq: 3, region: Region::Surface } }).unwrap();
    let choices = expand_actions_with(&state, 1, &StaticScriptRegistry::build());
    assert!(!choices.is_empty());
    assert!(choices.iter().all(|choice| matches!(choice, Action::ChooseMoveAttack { .. })));
    act(&mut state, 1, Action::ChooseMoveAttack { attacker_id: second, target: None }).unwrap();
    assert!(!state.has_pending_response());
    assert_eq!(state.players[1].atlas.len(), 4);
    assert_eq!(state.players[1].spellbook.len(), 4);
}

#[test]
fn vaults_does_not_trigger_when_avatar_passes_through() {
    use sorcery_engine::movement::MovePath;
    let mut state = realm();
    let avatar = state.players[0].avatar_unit_id;
    let index = state.unit_index(avatar).unwrap();
    state.units[index].card = card_by_name("Rimland Nomads").unwrap();
    let path = MovePath::from_steps(&[Loc { sq: 3, region: Region::Surface }, Loc { sq: 4, region: Region::Surface }]).unwrap();
    act(&mut state, 0, Action::MoveByPath { unit_id: avatar, path, attack: None }).unwrap();
    assert!(!state.has_pending_response());
    assert!(!state.sites[3].unwrap().vault_claimed);
}

#[test]
fn vaults_finishes_draws_before_the_player_chooses_an_attack() {
    use sorcery_engine::effects::summon_token_at;
    use sorcery_engine::engine::AttackTarget;
    let mut state = realm();
    let avatar = state.players[0].avatar_unit_id;
    let enemy = summon_token_at(&mut state, "Bosk Troll", 1, 3, Region::Surface).unwrap();
    act(&mut state, 0, Action::MoveUnit { unit_id: avatar, dest: Loc { sq: 3, region: Region::Surface } }).unwrap();
    assert!(state.has_pending_response());
    assert!(state.pending_attack().is_none());
    let choice = Action::ChooseMoveAttack { attacker_id: avatar, target: Some(AttackTarget::Unit(enemy)) };
    assert!(!sorcery_engine::actions::expand_actions_without_hooks(&state, 0).contains(&choice));
    finish_draw(&mut state, 0);
    assert!(sorcery_engine::actions::expand_actions_without_hooks(&state, 0).contains(&choice));
    act(&mut state, 0, choice).unwrap();
    assert!(state.pending_attack().is_some() || state.unit_index(enemy).is_none() || state.units[state.unit_index(enemy).unwrap()].damage > 0);
}

#[test]
fn dodge_roll_waits_for_vaults_draws_before_completing_the_attack() {
    let [first, replay] = [dodge_roll_vaults_custody(), dodge_roll_vaults_custody()];
    assert_eq!(first, replay);
}

fn dodge_roll_vaults_custody() -> Vec<String> {
    use sorcery_engine::cards::CardId;
    use sorcery_engine::effects::{EffectCtx, HookFn, ScriptRegistry, SiteMovementHook, deal_damage_to_unit_id, summon_token_at};
    use sorcery_engine::engine::DeckChoice;
    use sorcery_engine::state::Artifact;

    struct Registry;
    fn noop(_: &mut GameState, _: &EffectCtx) {}
    fn kill_bystanders(state: &mut GameState, site: Site, _: u16, from: Option<Loc>, to: Loc, _: bool) {
        if from.is_none() || to.sq != site.sq { return; }
        let bystanders: Vec<_> = state.units.iter()
            .filter(|unit| unit.card.def().name == "Field Laborers")
            .map(|unit| unit.id).collect();
        for id in bystanders { deal_damage_to_unit_id(state, id, 30); }
    }
    impl ScriptRegistry for Registry {
        fn site_movement(&self, card: CardId) -> Option<SiteMovementHook> {
            (card.def().name == "Vaults of Zul").then_some(kill_bystanders)
        }
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            (card.def().name == "Field Laborers").then_some(noop)
        }
    }
    let registry = Registry;
    let mut history = Vec::new();
    let mut attempt = |state: &mut GameState, player, action, accepted: bool| {
        #[cfg(feature = "serde")]
        {
            let record = sorcery_engine::ecs::snapshot::attempt_for_parity(
                state, history.len() + 1, player, action, &registry,
            );
            assert_eq!(record["result"]["variant"], if accepted { "Advanced" } else { "Refused" });
            history.push(record.to_string());
        }
        #[cfg(not(feature = "serde"))]
        {
            let mut trace = Vec::new();
            let result = apply_action_with::<true, _>(state, player, action, &registry, &mut trace);
            assert_eq!(result.is_ok(), accepted, "{result:?}");
            let offers = [0, 1].map(|seat| expand_actions_with(state, seat, &registry));
            history.push(format!("{result:?} {trace:?} {offers:?}"));
        }
    };
    let mut state = realm_with_driver();
    let roll = card_by_name("Dodge Roll").unwrap();
    let avatar = state.players[1].avatar_unit_id;
    let index = state.unit_index(avatar).unwrap();
    state.units[index].sq = 2;
    for sq in [9, 10] {
        state.sites[sq] = Some(Site::played(card_by_name("Stream").unwrap(), 1, sq as u8));
    }
    let minions = [9, 10].map(|sq| summon_token_at(&mut state, "Bosk Troll", 1, sq, Region::Surface).unwrap());
    let bystanders = [14, 19].map(|sq| summon_token_at(&mut state, "Field Laborers", 0, sq, Region::Surface).unwrap());
    let id = state.alloc_id();
    state.artifacts.push(Artifact { id, card: card_by_name("Chains of Prometheus").unwrap(), owner: 0, controller: 0, sq: 2, region: Region::Surface, carried_by: None, tapped: false, facing: 0 });
    state.players[1].hand.push(roll);
    let attacker = state.players[0].avatar_unit_id;
    attempt(&mut state, 0, Action::AttackUnit { attacker_id: attacker, target_id: avatar }, true);
    #[cfg(feature = "serde")]
    let attack = sorcery_engine::ecs::snapshot::capture(&state);
    attempt(&mut state, 1, Action::CastResponse { source: CastSource::Hand(0), caster_id: avatar, target: ResponseTarget::AttackedAlly }, true);
    #[cfg(feature = "serde")]
    let dodge = sorcery_engine::ecs::snapshot::capture(&state);
    attempt(&mut state, 1, Action::Evade { dest: Some(Loc { sq: 3, region: Region::Surface }) }, true);
    assert!(!state.sites[3].unwrap().vault_claimed);
    assert!(!state.players[1].cemetery.contains(&roll));
    let order = Action::OrderDeathrite { unit_id: bystanders[1] };
    assert!(expand_actions_with(&state, 0, &registry).contains(&order));
    #[cfg(feature = "serde")]
    {
        let snapshot = sorcery_engine::ecs::snapshot::capture(&state);
        let driver = &snapshot["death_flow"]["frames"]["driver"];
        let stack = driver["stack"].as_array().unwrap();
        assert_eq!(stack[0]["id"], dodge["battle"]["combat_frame"]["id"]);
        assert_eq!(stack[0]["payload"]["fields"]["fields"]["variant"], "FinishDodgeRoll");
        assert_eq!(driver["decision"]["owner"], stack[2]["id"]);
    }
    attempt(&mut state, 0, order, true);
    assert!(bystanders.iter().all(|&id| state.unit_index(id).is_none()));
    assert!(state.sites[3].unwrap().vault_claimed);
    assert!(!state.players[1].cemetery.contains(&roll));
    #[cfg(feature = "serde")]
    {
        let paused = sorcery_engine::ecs::snapshot::capture(&state);
        let parent = &paused["declared_draw"]["continuation"]["fields"]["fields"]["battle"]["combat_frame"];
        let first = &attack["battle"]["combat_frame"];
        let second = &dodge["battle"]["combat_frame"];
        assert_eq!(first["id"], second["id"]);
        assert_ne!(first["decision"], second["decision"]);
        assert_eq!(parent["id"], second["id"]);
        assert!(parent["decision"].is_null());
        let draw = &paused["declared_draw"]["frames"];
        let stack = draw["driver"]["stack"].as_array().unwrap();
        assert_eq!(stack.len(), 2);
        assert_eq!(stack[0]["id"], second["id"]);
        assert_eq!(stack[0]["payload"]["variant"], "Combat");
        assert_eq!(stack[0]["slot"]["variant"], "Waiting");
        assert_eq!(stack[0]["slot"]["fields"], stack[1]["id"]);
        assert_eq!(stack[1]["parent"], stack[0]["id"]);
        assert_eq!(draw["driver"]["decision"]["owner"], stack[1]["id"]);
    }
    attempt(&mut state, 1, Action::DeclareDrawSplit { sites: 1 }, true);
    let mut terminal = state.clone();
    terminal.players[1].atlas.clear();
    attempt(&mut terminal, 1, Action::DrawChoice { deck: DeckChoice::Atlas }, true);
    assert_eq!(terminal.phase, Phase::Over);
    assert!(!terminal.has_pending_response());
    assert_eq!(terminal.avatar_of(1).unwrap().sq, 3);

    attempt(&mut state, 1, Action::DrawChoice { deck: DeckChoice::Atlas }, true);
    #[cfg(feature = "serde")]
    {
        let snapshot = sorcery_engine::ecs::snapshot::capture(&state);
        let driver = &snapshot["declared_draw"]["frames"]["driver"];
        let stack = driver["stack"].as_array().unwrap();
        assert_eq!(stack.len(), 3);
        assert_eq!(stack[0]["id"], attack["battle"]["combat_frame"]["id"]);
        assert_eq!(stack[1]["parent"], stack[0]["id"]);
        assert_eq!(stack[1]["slot"]["fields"], stack[2]["id"]);
        assert_eq!(stack[2]["payload"]["variant"], "Chains");
        assert_eq!(stack[2]["parent"], stack[1]["id"]);
        assert_eq!(driver["decision"]["owner"], stack[2]["id"]);
    }
    let waiting = format!("{state:?}");
    attempt(&mut state, 1, Action::ChooseUnit { unit_id: minions[0] }, false);
    assert_eq!(format!("{state:?}"), waiting);
    for (chosen, other) in [(minions[0], minions[1]), (minions[1], minions[0])] {
        let mut branch = state.clone();
        attempt(&mut branch, 0, Action::ChooseUnit { unit_id: chosen }, true);
        assert!(branch.units[branch.unit_index(chosen).unwrap()].tapped);
        assert!(!branch.units[branch.unit_index(other).unwrap()].tapped);
        assert!(!branch.players[1].cemetery.contains(&roll));
        for _ in 0..2 {
            attempt(&mut branch, 1, Action::DrawChoice { deck: DeckChoice::Spellbook }, true);
        }
        assert_eq!(branch.players[1].cemetery.iter().filter(|&&card| card == roll).count(), 1);
        assert_eq!(branch.avatar_of(1).unwrap().life, 20);
        assert!(!branch.has_pending_response());
    }
    assert_eq!(format!("{state:?}"), waiting);
    history
}

#[test]
fn both_avatars_moved_to_the_vaults_simultaneously_each_loot() {
    vaults_draw_queue();
}

fn vaults_draw_queue() {
    use sorcery_engine::grid::CardinalDirection;
    let mut state = realm_with_driver();
    state.sites[0] = Some(Site::played(card_by_name("Spire").unwrap(), 0, 0));
    state.players[0].hand.push(card_by_name("Windblast").unwrap());
    let first = state.players[0].avatar_unit_id;
    let second = state.players[1].avatar_unit_id;
    let index = state.unit_index(second).unwrap();
    state.units[index].sq = 2;
    act(&mut state, 0, Action::CastSpell {
        source: CastSource::Hand(0),
        caster_id: first,
        target: CastTarget::Movement(MovementTarget::Direction(CardinalDirection::East)),
    }).unwrap();
    assert_eq!(state.units[state.unit_index(first).unwrap()].sq, 3);
    assert_eq!(state.units[state.unit_index(second).unwrap()].sq, 3);
    assert_eq!(state.action_player(), 0);
    let order = expand_actions_with(&state, 0, &StaticScriptRegistry::build());
    assert_eq!(order, [Action::ChoosePlayer { player: 0 }, Action::ChoosePlayer { player: 1 }]);
    assert_eq!(state.choice_purpose(order[0]), Some(sorcery_engine::engine::ChoicePurpose::FirstDraw));
    assert_eq!(state.pending_choice_source(Player::P0, order[0]), sorcery_engine::cards::card_by_name("Vaults of Zul"));
    assert_eq!(state.pending_choice_source(Player::P1, order[0]), None);
    assert_eq!(state.pending_choice_source(Player::P0, Action::ChoosePlayer { player: 2 }), None);
    assert!(expand_actions_with(&state, 1, &StaticScriptRegistry::build()).is_empty());
    let waiting = format!("{state:?}");
    assert!(act(&mut state, 1, Action::ChoosePlayer { player: 1 }).is_err());
    assert!(act(&mut state, 0, Action::ChoosePlayer { player: 2 }).is_err());
    assert_eq!(format!("{state:?}"), waiting);
    #[cfg(feature = "serde")]
    let order_frame = {
        let snapshot = sorcery_engine::ecs::snapshot::capture(&state);
        snapshot["vault_order"]["frame"]["driver"]["decision"]["owner"]
            .as_str().map(|id| id.parse::<u64>().unwrap())
    };
    act(&mut state, 0, Action::ChoosePlayer { player: 1 }).unwrap();
    assert_eq!(state.action_player(), 1);
    #[cfg(feature = "serde")]
    let root_id = |state: &GameState| {
        let snapshot = sorcery_engine::ecs::snapshot::capture(state);
        snapshot["declared_draw"]["frames"]["root"]
            .as_str().map(|id| id.parse::<u64>().unwrap())
    };
    #[cfg(feature = "serde")]
    let first_root = root_id(&state);
    #[cfg(feature = "serde")]
    {
        assert!(first_root.unwrap() > order_frame.unwrap());
    }
    finish_draw(&mut state, 1);
    assert_eq!(state.action_player(), 0);
    #[cfg(feature = "serde")]
    {
        assert!(root_id(&state).unwrap() > first_root.unwrap());
    }
    finish_draw(&mut state, 0);
    assert_eq!(state.players[0].spellbook.len(), 2);
    assert_eq!(state.players[1].spellbook.len(), 2);
    act(&mut state, 0, Action::EndTurn).unwrap();
    assert_eq!((state.active_player, state.turn), (1, 4));
}

#[test]
fn vault_draws_are_owned_by_an_avatar_moved_out_of_turn() {
    use sorcery_engine::grid::CardinalDirection;
    let mut state = realm();
    state.sites[0] = Some(Site::played(card_by_name("Spire").unwrap(), 0, 0));
    state.players[0].hand.push(card_by_name("Windblast").unwrap());
    let first = state.players[0].avatar_unit_id;
    let second = state.players[1].avatar_unit_id;
    let index = state.unit_index(first).unwrap();
    state.units[index].sq = 1;
    let index = state.unit_index(second).unwrap();
    state.units[index].sq = 2;
    act(&mut state, 0, Action::CastSpell {
        source: CastSource::Hand(0),
        caster_id: first,
        target: CastTarget::Movement(MovementTarget::Direction(CardinalDirection::East)),
    }).unwrap();
    assert_eq!(state.action_player(), 1);
    assert!(expand_actions_with(&state, 0, &StaticScriptRegistry::build()).is_empty());
    finish_draw(&mut state, 1);
    assert_eq!(state.players[1].spellbook.len(), 2);
    act(&mut state, 0, Action::EndTurn).unwrap();
    assert_eq!((state.active_player, state.turn), (0, 4));
}

#[test]
fn vaults_triggers_when_a_route_is_interrupted_after_entering() {
    use sorcery_engine::cards::CardId;
    use sorcery_engine::effects::{ScriptRegistry, SiteMovementHook};
    use sorcery_engine::movement::MovePath;
    struct ChangingRealm;
    fn remove_next_site(state: &mut GameState, site: Site, _unit: u16, from: Option<Loc>, to: Loc, _final: bool) {
        if from.is_some() && to.sq == site.sq { state.sites[4] = None; }
    }
    impl ScriptRegistry for ChangingRealm {
        fn site_movement(&self, card: CardId) -> Option<SiteMovementHook> {
            (card.def().name == "Vaults of Zul").then_some(remove_next_site)
        }
    }
    let mut state = realm();
    let avatar = state.players[0].avatar_unit_id;
    let index = state.unit_index(avatar).unwrap();
    state.units[index].card = card_by_name("Rimland Nomads").unwrap();
    let path = MovePath::from_steps(&[Loc { sq: 3, region: Region::Surface }, Loc { sq: 4, region: Region::Surface }]).unwrap();
    apply_action_with::<false, _>(&mut state, 0, Action::MoveByPath { unit_id: avatar, path, attack: None }, &ChangingRealm, &mut Vec::new()).unwrap();
    assert!(state.has_pending_response());
    assert!(state.sites[3].unwrap().vault_claimed);
    assert_eq!(state.units[state.unit_index(avatar).unwrap()].sq, 3);
}

#[test]
fn vaults_resolves_chains_before_resuming_an_attack() {
    use sorcery_engine::effects::summon_token_at;
    use sorcery_engine::engine::{AttackTarget, DeckChoice};
    use sorcery_engine::state::Artifact;
    let mut state = realm();
    let avatar = state.players[0].avatar_unit_id;
    let enemy = summon_token_at(&mut state, "Bosk Troll", 1, 3, Region::Surface).unwrap();
    let first = summon_token_at(&mut state, "Bosk Troll", 0, 2, Region::Surface).unwrap();
    let second = summon_token_at(&mut state, "Bosk Troll", 0, 4, Region::Surface).unwrap();
    let id = state.alloc_id();
    state.artifacts.push(Artifact { id, card: card_by_name("Chains of Prometheus").unwrap(), owner: 0, controller: 0, sq: 2, region: Region::Surface, carried_by: None, tapped: false, facing: 0 });
    act(&mut state, 0, Action::MoveAndAttack { attacker_id: avatar, dest: Loc { sq: 3, region: Region::Surface }, target: AttackTarget::Unit(enemy) }).unwrap();
    act(&mut state, 0, Action::DeclareDrawSplit { sites: 1 }).unwrap();
    act(&mut state, 0, Action::DrawChoice { deck: DeckChoice::Atlas }).unwrap();
    assert_eq!(state.units[state.unit_index(enemy).unwrap()].damage, 0);
    act(&mut state, 0, Action::ChooseUnit { unit_id: first }).unwrap();
    act(&mut state, 0, Action::DrawChoice { deck: DeckChoice::Spellbook }).unwrap();
    assert!(state.units[state.unit_index(second).unwrap()].tapped);
    assert_eq!(state.units[state.unit_index(enemy).unwrap()].damage, 0);
    act(&mut state, 0, Action::DrawChoice { deck: DeckChoice::Spellbook }).unwrap();
    assert!(state.pending_attack().is_some() || state.unit_index(enemy).is_none() || state.units[state.unit_index(enemy).unwrap()].damage > 0);
}

#[test]
fn vaults_completion_waits_for_the_final_draw_deaths() {
    use sorcery_engine::effects::{HookFn, ScriptRegistry};
    struct DrawOnDeath;
    impl ScriptRegistry for DrawOnDeath {
        fn deathrite(&self, card: sorcery_engine::cards::CardId) -> Option<HookFn> {
            match card.def().name {
                "Apprentice Wizard" => Some(|state, ctx| {
                    sorcery_engine::engine::draw_spellbook(state, ctx.controller, 1);
                }),
                _ => None,
            }
        }
    }
    let act = |state: &mut GameState, player, action| {
        apply_action_with::<false, _>(state, player, action, &DrawOnDeath, &mut Vec::new())
    };
    use sorcery_engine::effects::summon_token_at;
    use sorcery_engine::engine::DeckChoice;

    let mut state = realm_with_driver();
    let avatar = state.players[0].avatar_unit_id;
    act(&mut state, 0, Action::MoveUnit {
        unit_id: avatar, dest: Loc { sq: 3, region: Region::Surface },
    }).unwrap();
    act(&mut state, 0, Action::DeclareDrawSplit { sites: 0 }).unwrap();
    let draw = Action::DrawChoice { deck: DeckChoice::Spellbook };
    act(&mut state, 0, draw).unwrap();
    act(&mut state, 0, draw).unwrap();

    // Inject lethal damage just before the final state-based scan.
    let victims = [5, 6].map(|sq| {
        let id = summon_token_at(&mut state, "Apprentice Wizard", 1, sq, Region::Surface).unwrap();
        let slot = state.unit_index(id).unwrap();
        state.units[slot].damage = 30;
        id
    });
    act(&mut state, 0, draw).unwrap();
    assert_eq!(state.players[0].hand.len(), 3);
    #[cfg(feature = "serde")]
    assert_eq!(sorcery_engine::ecs::snapshot::capture(&state)["skipped_turns"][0], 0);
    #[cfg(feature = "serde")]
    {
        let snapshot = sorcery_engine::ecs::snapshot::capture(&state);
        let driver = &snapshot["death_flow"]["frames"]["driver"];
        let stack = driver["stack"].as_array().unwrap();
        assert_eq!(stack.len(), 3);
        assert_eq!(stack[0]["payload"]["variant"], "DrawCompletion");
        assert_eq!(stack[1]["parent"], stack[0]["id"]);
        assert_eq!(driver["decision"]["owner"], stack[2]["id"]);
    }
    for unit_id in victims {
        let mut branch = state.clone();
        act(&mut branch, 1, Action::OrderDeathrite { unit_id }).unwrap();
        assert_eq!(branch.players[0].hand.len(), 3);
        assert_eq!(branch.players[1].hand.len(), 2);
        #[cfg(feature = "serde")]
        assert_eq!(sorcery_engine::ecs::snapshot::capture(&branch)["skipped_turns"][0], 1);
        assert!(!branch.has_pending_response());
    }
}

fn simultaneous_vaults(mut state: GameState) -> GameState {
    state.sites[6] = Some(Site::played(card_by_name("Avalanche").unwrap(), 0, 6));
    state.sites[11] = Some(Site::played(card_by_name("Vaults of Zul").unwrap(), 0, 11));
    for player in 0..2 {
        let slot = state.unit_index(state.players[player].avatar_unit_id).unwrap();
        state.units[slot].sq = 6;
    }
    act(&mut state, 0, Action::SpringTrap { sq: 6, target_sq: None, target_unit: None }).unwrap();
    state
}

#[test]
fn avalanche_waits_for_both_vault_draws_in_either_order() {
    let mut state = simultaneous_vaults(realm());
    let positions = |s: &GameState| [0, 1].map(|p| s.avatar_of(p).unwrap().sq);
    assert_eq!(positions(&state), [11, 11]);
    #[cfg(feature = "serde")]
    assert_eq!(sorcery_engine::ecs::snapshot::capture(&state)["vault_order"]["caller"]["variant"], "Avalanche");
    let waiting = format!("{state:?}");
    assert!(act(&mut state, 1, Action::ChoosePlayer { player: 1 }).is_err());
    assert_eq!(format!("{state:?}"), waiting);
    for first in [0, 1] {
        let mut branch = state.clone();
        act(&mut branch, 0, Action::ChoosePlayer { player: first }).unwrap();
        finish_draw(&mut branch, first);
        assert_eq!(positions(&branch), [11, 11]);
        let second = 1 - first;
        assert_eq!(branch.action_player(), second);
        let mut terminal = branch.clone();
        terminal.players[second as usize].atlas.clear();
        act(&mut terminal, second, Action::DeclareDrawSplit { sites: 1 }).unwrap();
        act(&mut terminal, second, Action::DrawChoice {
            deck: sorcery_engine::engine::DeckChoice::Atlas,
        }).unwrap();
        assert_eq!(terminal.phase, Phase::Over);
        assert_eq!(terminal.winner, Some(first));
        assert_eq!(positions(&terminal), [11, 11]);

        finish_draw(&mut branch, second);
        assert_eq!(positions(&branch), [16, 16]);
        assert!(!branch.has_pending_response());
    }
}

#[test]
fn simultaneous_vault_draws_match_lean_at_every_step() {
    check_draw_traces(simultaneous_vaults(realm()), None);
}

#[test]
fn simultaneous_vault_draws_match_lean_through_chains() {
    use sorcery_engine::effects::summon_token_at;
    use sorcery_engine::state::Artifact;

    let mut state = realm();
    // Seven tied minions leave at least two choices for the sixth tap.
    let targets = [0, 1].map(|player| {
        let id = state.alloc_id();
        state.artifacts.push(Artifact {
            id,
            card: card_by_name("Chains of Prometheus").unwrap(),
            owner: player,
            controller: player,
            sq: 3,
            region: Region::Surface,
            carried_by: None,
            tapped: false,
            facing: 0,
        });
        [0, 1, 2, 3, 4, 5, 7].map(|sq| {
            summon_token_at(&mut state, "Hellhounds", player, sq, Region::Surface).unwrap()
        })
    });
    check_draw_traces(simultaneous_vaults(state), Some(targets));
}

fn check_draw_traces(initial: GameState, chains: Option<[[u16; 7]; 2]>) {
    use sorcery_engine::engine::DeckChoice::{Atlas, Spellbook};

    let registry = StaticScriptRegistry::build();
    let mut cases = 0;
    for line in include_str!("../verification/fixtures/declared-draw.txt").lines() {
        let mut fields = line.split_whitespace();
        let cards = fields.next().unwrap().as_bytes();
        for (stop, expected) in fields.enumerate() {
            for first in [0, 1] {
                let mut state = initial.clone();
                act(&mut state, 0, Action::ChoosePlayer { player: first }).unwrap();
                // Only the selected pile of the player who decks out is shortened.
                if stop < 6 {
                    let start = stop / 3 * 3;
                    let player = if start == 0 { first } else { 1 - first };
                    let seat = &mut state.players[player as usize];
                    let prior = cards[start..stop]
                        .iter()
                        .filter(|&&c| c == cards[stop])
                        .count();
                    match cards[stop] {
                        b'A' => seat.atlas.truncate(prior),
                        b'S' => seat.spellbook.truncate(prior),
                        _ => unreachable!(),
                    }
                }
                assert_eq!(expected.len(), 2 * (stop + 1).min(6));
                for (i, pair) in expected.as_bytes().chunks_exact(2).enumerate() {
                    let player = if i < 3 { first } else { 1 - first };
                    assert_eq!(state.action_player(), player);
                    if i % 3 == 0 {
                        let sites = cards[i..i + 3].iter().filter(|&&c| c == b'A').count() as u8;
                        let splits: Vec<_> = (0..=3)
                            .map(|sites| Action::DeclareDrawSplit { sites })
                            .collect();
                        assert_eq!(expand_actions_with(&state, player, &registry), splits);
                        act(&mut state, player, Action::DeclareDrawSplit { sites }).unwrap();
                    }
                    let offered: Vec<_> = [(1, Atlas), (2, Spellbook)]
                        .into_iter()
                        .filter(|(bit, _)| (pair[0] - b'0') & bit != 0)
                        .map(|(_, deck)| Action::DrawChoice { deck })
                        .collect();
                    assert_eq!(expand_actions_with(&state, player, &registry), offered);
                    let deck = if cards[i] == b'A' { Atlas } else { Spellbook };
                    let draw = Action::DrawChoice { deck };
                    let mut rejected = state.clone();
                    assert!(act(&mut rejected, 1 - player, draw).is_err());
                    if offered.len() == 1 {
                        let other = if deck == Atlas { Spellbook } else { Atlas };
                        assert!(
                            act(&mut rejected, player, Action::DrawChoice { deck: other })
                                .is_err()
                        );
                    }
                    assert_eq!(expand_actions_with(&rejected, player, &registry), offered);
                    let seat = &state.players[player as usize];
                    let top = match deck {
                        Atlas => seat.atlas.last(),
                        Spellbook => seat.spellbook.last(),
                    }
                    .copied();
                    let mut hand = seat.hand.clone();
                    hand.extend(top);
                    act(&mut state, player, draw).unwrap();
                    if let Some(targets) = &chains
                        && top.is_some()
                    {
                        // The active player breaks ties among the drawer’s minions.
                        let chooser = 0;
                        let ids = &targets[player as usize];
                        for tap in 0..2 {
                            let remaining = &ids[2 * (i % 3) + tap..];
                            let choices: Vec<_> = remaining
                                .iter()
                                .map(|&unit_id| Action::ChooseUnit { unit_id })
                                .collect();
                            assert_eq!(state.action_player(), chooser);
                            assert_eq!(state.players[player as usize].hand, hand);
                            assert_eq!([0, 1].map(|p| state.avatar_of(p).unwrap().sq), [11; 2]);
                            assert!(act(&mut state, chooser, draw).is_err());
                            assert!(act(&mut state, 1 - chooser, choices[0]).is_err());
                            if tap == 1 {
                                let stale = Action::ChooseUnit {
                                    unit_id: ids[2 * (i % 3)],
                                };
                                assert!(act(&mut state, chooser, stale).is_err());
                            }
                            assert_eq!(expand_actions_with(&state, chooser, &registry), choices);
                            act(&mut state, chooser, choices[0]).unwrap();
                            assert!(state.units[state.unit_index(remaining[0]).unwrap()].tapped);
                        }
                    }
                    assert_eq!(state.players[player as usize].hand, hand);
                    let positions = [0, 1].map(|p| state.avatar_of(p).unwrap().sq);
                    assert_eq!(positions, if pair[1] == b'r' { [16; 2] } else { [11; 2] });
                    match pair[1] {
                        b'd' => assert_eq!(state.action_player(), player),
                        b'n' => assert_eq!(state.action_player(), 1 - player),
                        b'x' => {
                            assert_eq!(state.phase, Phase::Over);
                            assert_eq!(state.winner, Some(1 - player));
                        }
                        b'r' => {
                            assert_eq!(state.phase, Phase::Main);
                            assert!(!state.has_pending_response());
                        }
                        _ => unreachable!(),
                    }
                }
                cases += 1;
            }
        }
    }
    assert_eq!(cases, 64 * 7 * 2);
}
