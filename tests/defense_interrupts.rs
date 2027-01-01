use sorcery_engine::engine::Activation;
use sorcery_engine::engine::CastSource;
use sorcery_engine::engine::ResponseTarget;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{
    HookFn, ScriptRegistry, SiteMovementHook, deal_damage_to_unit_id, summon_token_at,
};
use sorcery_engine::engine::{
    Action, AttackTarget, DeckChoice, DeckSpec, apply_action_with,
    create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};

fn realm() -> GameState {
    realm_with_driver()
}

fn realm_with_driver() -> GameState {
    let deck = || DeckSpec {
        collection: vec![],
        avatar: card_by_name("Avatar of Earth").unwrap(),
        spellbook: vec![],
        atlas: vec![],
    };
    let mut state = create_game_in_format(
        [deck(), deck()], 1, 0, GameFormat::Constructed,     );
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, slot) in state.sites.iter_mut().enumerate() {
        *slot = Some(Site::played(card_by_name("Valley").unwrap(), 1, sq as u8));
    }
    state
}

fn minion(state: &mut GameState, name: &str, player: u8, sq: u8) -> u16 {
    let id = summon_token_at(state, name, player, sq, Region::Surface).unwrap();
    let index = state.unit_index(id).unwrap();
    state.units[index].entered_turn = 1;
    id
}

fn attack<R: ScriptRegistry>(state: &mut GameState, attacker_id: u16, registry: &R) {
    act(
        state,
        0,
        Action::MoveAndAttack {
            attacker_id,
            dest: Loc {
                sq: 3,
                region: Region::Surface,
            },
            target: AttackTarget::Site,
        },
        registry,
    );
}

fn act<R: ScriptRegistry>(state: &mut GameState, player: u8, action: Action, registry: &R) {
    apply_action_with::<false, _>(state, player, action, registry, &mut Vec::new()).unwrap();
}

fn movement_attempt(
    state: &mut GameState, player: u8, action: Action, registry: &impl ScriptRegistry,
    history: &mut Vec<String>,
) {
    #[cfg(feature = "serde")]
    {
        let step = history.len() + 1;
        let record = sorcery_engine::ecs::snapshot::attempt_for_parity(state, step, player, action, registry);
        assert_eq!(record["result"]["variant"], "Advanced", "{}", record["result"]);
        history.push(record.to_string());
    }
    #[cfg(not(feature = "serde"))]
    {
        let mut trace = Vec::new();
        apply_action_with::<true, _>(state, player, action, registry, &mut trace).unwrap();
        let offers = [0, 1].map(|seat| expand_actions_with(state, seat, registry));
        history.push(format!("{trace:?} {offers:?}"));
    }
}

fn carry_whip(state: &mut GameState, carrier: u16, sq: u8) {
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card_by_name("Bull Whip").unwrap(),
        owner: 0,
        controller: 0,
        sq,
        region: Region::Surface,
        carried_by: Some(carrier),
        tapped: false,
        facing: 0,
    });
}

#[test]
fn dodge_roll_casts_only_before_defense_and_moves_an_immobile_ally() {
    dodge_roll_moves_an_immobile_ally();
}

fn dodge_roll_moves_an_immobile_ally() {
    use sorcery_engine::cards::Keywords;

    let mut state = realm_with_driver();
    let registry = sorcery_engine::StaticScriptRegistry::build();
    let caster_id = state.players[1].avatar_unit_id;
    let attacker = minion(&mut state, "Captain Baldassare", 0, 2);
    let target = minion(&mut state, "Foot Soldier", 1, 2);
    let target_index = state.unit_index(target).unwrap();
    state.units[target_index].extra_keywords.0 |= Keywords::IMMOBILE | Keywords::VOIDWALK;
    state.sites[1] = Some(Site::played(card_by_name("Stream").unwrap(), 1, 1));
    state.sites[3] = Some(Site::played(card_by_name("Stream").unwrap(), 1, 3));
    state.sites[7] = None;
    let roll = card_by_name("Dodge Roll").unwrap();
    let spell = card_by_name("Zap!").unwrap();
    state.players[1].hand.push(roll);
    state.players[1].spellbook.push(spell);
    let cast = Action::CastResponse { source: CastSource::Hand(0), caster_id, target: ResponseTarget::AttackedAlly };
    assert!(apply_action_with::<false, _>(&mut state, 1, cast, &registry, &mut Vec::new()).is_err());
    let attack = Action::AttackUnit { attacker_id: attacker, target_id: target };
    act(&mut state, 0, attack, &registry);
    let choices = expand_actions_with(&state, 1, &registry);
    assert!(choices.contains(&cast));
    assert!(!choices.contains(&Action::Defend { units: 0 }));
    let mut pass = state.clone();
    act(&mut pass, 1, Action::PassAttackResponses, &registry);
    assert_eq!(pass.players[1].hand.as_slice(), &[roll]);
    assert!(pass.unit_index(target).is_none());

    act(&mut state, 1, cast, &registry);
    assert!(!state.players[1].cemetery.contains(&roll));
    let choices = expand_actions_with(&state, 1, &registry);
    let move_to = |sq, region| Action::Evade { dest: Some(Loc { sq, region }) };
    assert!(choices.contains(&move_to(3, Region::Surface)));
    assert!(!choices.contains(&move_to(7, Region::Void)));
    assert!(!choices.contains(&move_to(8, Region::Surface)));
    assert!(choices.contains(&Action::Evade { dest: None }));
    act(&mut state, 1, move_to(3, Region::Surface), &registry);
    let unit = state.units[state.unit_index(target).unwrap()];
    assert_eq!((unit.sq, unit.damage, unit.tapped), (3, 0, false));
    assert_eq!(state.players[1].cemetery.as_slice(), &[roll, spell]);
    assert!(!state.has_pending_response());
}

#[test]
fn dodge_roll_releases_only_disables_held_by_the_departed_site() {
    let registry = sorcery_engine::StaticScriptRegistry::build();
    for (origin, stays_disabled) in [("Permafrost", false), ("Stream", true)] {
        let mut state = realm_with_driver();
        state.sites[2] = Some(Site::played(card_by_name(origin).unwrap(), 1, 2));
        state.sites[3] = Some(Site::played(card_by_name("Stream").unwrap(), 1, 3));
        let caster_id = state.players[1].avatar_unit_id;
        let attacker_id = minion(&mut state, "Captain Baldassare", 0, 2);
        let target_id = minion(&mut state, "Foot Soldier", 1, 2);
        let index = state.unit_index(target_id).unwrap();
        state.units[index].disabled = true;
        state.players[1].hand.push(card_by_name("Dodge Roll").unwrap());
        act(&mut state, 0, Action::AttackUnit { attacker_id, target_id }, &registry);
        act(&mut state, 1, Action::CastResponse { source: CastSource::Hand(0), caster_id, target: ResponseTarget::AttackedAlly }, &registry);
        act(&mut state, 1, Action::Evade {
            dest: Some(Loc { sq: 3, region: Region::Surface }),
        }, &registry);
        let target = &state.units[state.unit_index(target_id).unwrap()];
        assert_eq!(target.sq, 3);
        assert_eq!(target.is_disabled(), stays_disabled, "leaving {origin}");
    }
}

#[test]
fn dodge_roll_reaches_the_cemetery_when_a_vaults_draw_ends_the_game() {
    let registry = sorcery_engine::StaticScriptRegistry::build();
    let roll = card_by_name("Dodge Roll").unwrap();
    let mut state = realm_with_driver();
    state.sites[1] = Some(Site::played(card_by_name("Stream").unwrap(), 1, 1));
    state.sites[3] = Some(Site::played(card_by_name("Vaults of Zul").unwrap(), 1, 3));
    state.sites[4] = Some(Site::played(card_by_name("Stream").unwrap(), 1, 4));
    let avatar = state.players[1].avatar_unit_id;
    let index = state.unit_index(avatar).unwrap();
    state.units[index].sq = 2;
    state.players[1].hand.push(roll);
    let attacker = minion(&mut state, "Bosk Troll", 0, 2);

    act(&mut state, 0, Action::AttackUnit { attacker_id: attacker, target_id: avatar }, &registry);
    act(&mut state, 1, Action::CastResponse { source: CastSource::Hand(0), caster_id: avatar, target: ResponseTarget::AttackedAlly }, &registry);
    act(&mut state, 1, Action::Evade {
        dest: Some(Loc { sq: 3, region: Region::Surface }),
    }, &registry);
    assert!(state.players[1].cemetery.is_empty());
    act(&mut state, 1, Action::DeclareDrawSplit { sites: 3 }, &registry);
    act(&mut state, 1, Action::DrawChoice { deck: DeckChoice::Atlas }, &registry);

    assert_eq!(state.phase, Phase::Over);
    assert_eq!(state.winner, Some(0));
    assert_eq!(state.players[1].cemetery.as_slice(), [roll]);
    assert!(!state.has_pending_response());
}

#[test]
fn dodge_roll_cannot_pay_maddening_bells_on_an_opponents_turn() {
    use sorcery_engine::state::Artifact;
    let mut state = realm();
    let registry = sorcery_engine::StaticScriptRegistry::build();
    let attacker = minion(&mut state, "Bosk Troll", 0, 2);
    let target = minion(&mut state, "Field Laborers", 1, 2);
    let wizard = minion(&mut state, "Apprentice Wizard", 1, 3);
    let caster_id = state.players[1].avatar_unit_id;
    let bell = state.alloc_id();
    state.realm.artifacts.push(Artifact {
        id: bell, card: card_by_name("Maddening Bells").unwrap(), owner: 0, controller: 0,
        sq: state.avatar_of(1).unwrap().sq, region: Region::Surface,
        carried_by: None, tapped: false, facing: 0,
    });
    for sq in [1, 3] {
        state.sites[sq] = Some(Site::played(card_by_name("Stream").unwrap(), 1, sq as u8));
    }
    let roll = card_by_name("Dodge Roll").unwrap();
    state.players[1].hand.push(roll);
    let cast = |caster_id| Action::CastResponse { source: CastSource::Hand(0), caster_id, target: ResponseTarget::AttackedAlly };
    act(&mut state, 0, Action::AttackUnit { attacker_id: attacker, target_id: target }, &registry);
    let choices = expand_actions_with(&state, 1, &registry);
    assert!(!choices.contains(&cast(caster_id)));
    assert!(choices.contains(&cast(wizard)));
    assert!(apply_action_with::<false, _>(&mut state, 1, cast(caster_id), &registry, &mut Vec::new()).is_err());
    assert_eq!(state.players[1].hand.as_slice(), &[roll]);
    act(&mut state, 1, cast(wizard), &registry);
    act(&mut state, 1, Action::Evade { dest: None }, &registry);
    assert!(state.players[1].cemetery.contains(&roll));
    assert!(state.pending_attack().is_some());
}

#[test]
fn wisp_evades_before_defense_and_captain_baldassare_still_discards() {
    let mut state = realm();
    let registry = sorcery_engine::StaticScriptRegistry::build();
    let attacker = minion(&mut state, "Captain Baldassare", 0, 2);
    let wisp = minion(&mut state, "Wills-o'-the-Wisp", 1, 2);
    let defender = minion(&mut state, "Field Laborers", 1, 3);
    let spells = ["Zap!", "Bone Spear", "Lash", "Firebolts"].map(|name| card_by_name(name).unwrap());
    state.players[1].spellbook.extend(spells);
    state.sites[8] = None;
    act(&mut state, 0, Action::AttackUnit { attacker_id: attacker, target_id: wisp }, &registry);
    assert_eq!(state.players[1].spellbook.as_slice(), spells);
    assert_eq!(state.action_player(), 1);
    let evade = Action::Evade { dest: Some(Loc { sq: 8, region: Region::Void }) };
    let choices = expand_actions_with(&state, 1, &registry);
    assert!(choices.contains(&evade));
    assert!(choices.contains(&Action::Evade { dest: None }));
    assert!(!choices.contains(&Action::PassAttackResponses), "staying is the only way to pass");
    assert!(!choices.iter().any(|action| matches!(action, Action::Defend { .. })));
    let too_far = Action::Evade { dest: Some(Loc { sq: 19, region: Region::Surface }) };
    assert!(apply_action_with::<false, _>(&mut state, 1, too_far, &registry, &mut Vec::new()).is_err());

    act(&mut state, 1, evade, &registry);
    assert_eq!(state.players[1].spellbook.as_slice(), &spells[..1]);
    assert_eq!(state.players[1].cemetery.as_slice(), &[spells[3], spells[2], spells[1]]);
    assert!(expand_actions_with(&state, 1, &registry).contains(&Action::Defend { units: 0 }));
    defend(&mut state, &[defender], &registry);
    let wisp = state.units[state.unit_index(wisp).unwrap()];
    assert_eq!((wisp.sq, wisp.region, wisp.damage), (8, Region::Void, 0));
    assert!(state.unit_index(defender).is_none());
    assert!(!state.has_pending_response());
}

#[test]
fn captain_discards_remaining_cards_before_a_mutually_lethal_fight() {
    let mut state = realm();
    let registry = sorcery_engine::StaticScriptRegistry::build();
    let attacker = minion(&mut state, "Captain Baldassare", 0, 2);
    let target = minion(&mut state, "Bosk Troll", 1, 2);
    let spell = card_by_name("Zap!").unwrap();
    state.players[1].spellbook.push(spell);
    act(&mut state, 0, Action::AttackUnit { attacker_id: attacker, target_id: target }, &registry);
    assert!(state.players[1].cemetery.contains(&spell));
    assert!(state.players[1].spellbook.is_empty());
    assert!(state.unit_index(attacker).is_none());
    assert!(state.unit_index(target).is_none());
    assert_eq!(state.phase, Phase::Main);
}

#[test]
fn sir_kay_untaps_before_the_defend_window_for_a_weaker_target() {
    let registry = sorcery_engine::StaticScriptRegistry::build();
    let mut state = realm();
    let kay = minion(&mut state, "Sir Kay", 0, 2);
    let target = minion(&mut state, "Bosk Troll", 1, 2);
    minion(&mut state, "Field Laborers", 1, 3);
    let action = Action::AttackUnit { attacker_id: kay, target_id: target };

    let mut silent = state.clone();
    let slot = silent.unit_index(kay).unwrap();
    silent.units[slot].silenced = true;
    act(&mut silent, 0, action, &registry);
    assert!(silent.units[slot].tapped);

    let mut equal = state.clone();
    let index = equal.unit_index(target).unwrap();
    equal.units[index].power_mod = 1;
    act(&mut equal, 0, action, &registry);
    assert!(equal.units[equal.unit_index(kay).unwrap()].tapped);

    act(&mut state, 0, action, &registry);
    assert!(!state.units[state.unit_index(kay).unwrap()].tapped);
    assert!(expand_actions_with(&state, 1, &registry).contains(&Action::Defend { units: 0 }));
}

#[test]
fn wisp_teleport_deathrites_resolve_before_the_attackers_trigger() {
    let [first, replay] = [wisp_teleport_deathrites(), wisp_teleport_deathrites()];
    assert_eq!(first, replay);
}

fn wisp_teleport_deathrites() -> Vec<String> {
    fn kill_bystanders(state: &mut GameState, site: Site, _: u16, from: Option<Loc>, to: Loc, _: bool) {
        if from.is_none() || to.sq != site.sq { return }
        let bystanders: Vec<_> = state.units.iter().filter(|unit| unit.card.def().name == "Field Laborers")
            .map(|unit| unit.id).collect();
        for bystander in bystanders { deal_damage_to_unit_id(state, bystander, 30); }
    }
    fn kill_captain(state: &mut GameState, _: &sorcery_engine::effects::EffectCtx) {
        if let Some(captain) = state.units.iter().find(|unit| unit.card.def().name == "Captain Baldassare").map(|unit| unit.id) {
            deal_damage_to_unit_id(state, captain, 30);
        }
    }
    struct Registry;
    impl ScriptRegistry for Registry {
        fn site_movement(&self, card: CardId) -> Option<SiteMovementHook> {
            (card.def().name == "Active Volcano").then_some(kill_bystanders)
        }
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            (card.def().name == "Field Laborers").then_some(kill_captain)
        }
    }
    let mut state = realm_with_driver();
    state.sites[3] = Some(Site::played(card_by_name("Active Volcano").unwrap(), 1, 3));
    let captain = minion(&mut state, "Captain Baldassare", 0, 2);
    let wisp = minion(&mut state, "Wills-o'-the-Wisp", 1, 2);
    let bystanders = [15, 19].map(|sq| minion(&mut state, "Field Laborers", 1, sq));
    let spell = card_by_name("Zap!").unwrap();
    state.players[1].spellbook.push(spell);

    let mut history = Vec::new();
    movement_attempt(&mut state, 0, Action::AttackUnit { attacker_id: captain, target_id: wisp }, &Registry, &mut history);
    #[cfg(feature = "serde")]
    let before = sorcery_engine::ecs::snapshot::capture(&state);
    movement_attempt(&mut state, 1, Action::Evade { dest: Some(Loc { sq: 3, region: Region::Surface }) }, &Registry, &mut history);
    #[cfg(feature = "serde")]
    {
        let paused = sorcery_engine::ecs::snapshot::capture(&state);
        let death = &paused["death_flow"];
        let frame = &death["continuation"]["fields"]["fields"]["battle"]["combat_frame"];
        assert!(frame["id"].is_string());
        assert_eq!(frame["id"], before["battle"]["combat_frame"]["id"]);
        assert!(frame["decision"].is_null());
        let driver = &death["frames"]["driver"];
        let stack = driver["stack"].as_array().unwrap();
        assert_eq!(stack.len(), 3);
        assert_eq!(stack[0]["id"], frame["id"]);
        assert_eq!(stack[0]["payload"]["variant"], "Combat");
        assert_eq!(stack[0]["slot"]["fields"], stack[1]["id"]);
        assert_eq!(stack[1]["payload"]["variant"], "Settlement");
        assert_eq!(stack[1]["parent"], stack[0]["id"]);
        assert_eq!(stack[1]["slot"]["fields"], stack[2]["id"]);
        assert_eq!(stack[2]["parent"], stack[1]["id"]);
        assert_eq!(stack[2]["payload"]["variant"], "Wave");
        assert_eq!(driver["decision"]["owner"], stack[2]["id"]);
    }
    let order = Action::OrderDeathrite { unit_id: bystanders[1] };
    assert!(expand_actions_with(&state, 1, &Registry).contains(&order));
    assert_eq!(state.players[1].spellbook.as_slice(), &[spell]);
    movement_attempt(&mut state, 1, order, &Registry, &mut history);
    assert!(state.unit_index(captain).is_none());
    assert_eq!(state.players[1].spellbook.as_slice(), &[spell]);
    assert!(!state.has_pending_response());
    history
}

#[test]
fn defending_unburrow_resolves_desert_before_allocating_damage() {
    let mut state = realm();
    let registry = sorcery_engine::StaticScriptRegistry::build();
    state.sites[8] = Some(Site::played(card_by_name("Red Desert").unwrap(), 1, 8));
    let attacker = minion(&mut state, "Felbog Frog Men", 0, 2);
    let first = minion(&mut state, "Foot Soldier", 1, 2);
    let second = minion(&mut state, "Foot Soldier", 1, 2);
    let mummy = summon_token_at(&mut state, "Khamaseen Mummy", 1, 2, Region::Underground).unwrap();
    let slot = state.unit_index(mummy).unwrap();
    state.units[slot].entered_turn = 1;
    let units = [first, second, mummy].into_iter().fold(0, |bits, id| {
        bits | (1 << state.unit_index(id).unwrap())
    });
    act(&mut state, 0, Action::AttackSite { attacker_id: attacker, sq: 2 }, &registry);
    for action in [
        Action::ChooseDefender { unit_id: first },
        Action::ChooseDefender { unit_id: second },
        Action::Defend { units },
        Action::ChooseGenesisTarget { id: None, at: Some(Loc { sq: 8, region: Region::Surface }) },
        Action::ChooseSiteGenesisTarget { source_sq: 8, target_sq: 2 },
    ] {
        assert!(expand_actions_with(&state, 1, &registry).contains(&action), "{action:?}");
        act(&mut state, 1, action, &registry);
    }
    // Scorch kills both soldiers. The surviving Mummy must finish its defense.
    assert!(state.unit_index(first).is_none() && state.unit_index(second).is_none());
    assert!(state.unit_index(attacker).is_none());
    assert!(!state.has_pending_response());
}

#[test]
fn framed_combat_keeps_legal_defense_groups_and_republishes_damage_choices() {
    use sorcery_engine::effects::NoopRegistry;

    let run = || {
        let mut state = realm_with_driver();
        let attacker = minion(&mut state, "Greater Blood Demon", 0, 2);
        let defenders: [_; 4] = std::array::from_fn(|_| minion(&mut state, "Field Laborers", 1, 2));
        let group = defenders[..3].iter().fold(0, |bits, &id| bits | (1 << state.unit_index(id).unwrap()));
        let mut history = Vec::new();
        movement_attempt(
            &mut state, 0, Action::AttackSite { attacker_id: attacker, sq: 2 },
            &NoopRegistry, &mut history,
        );
        #[cfg(feature = "serde")]
        let first = sorcery_engine::ecs::snapshot::capture(&state);
        let select = Action::ChooseDefender { unit_id: defenders[0] };
        assert!(expand_actions_with(&state, 1, &NoopRegistry).contains(&select));
        movement_attempt(&mut state, 1, select, &NoopRegistry, &mut history);
        let waiting = format!("{state:?}");
        assert!(apply_action_with::<true, _>(&mut state, 1, select, &NoopRegistry, &mut Vec::new()).is_err());
        assert_eq!(format!("{state:?}"), waiting);

        let defend = Action::Defend { units: group };
        assert!(!expand_actions_with(&state, 1, &NoopRegistry).contains(&defend));
        movement_attempt(&mut state, 1, defend, &NoopRegistry, &mut history);
        #[cfg(feature = "serde")]
        let allocation = sorcery_engine::ecs::snapshot::capture(&state);
        let invalid = Action::AllocateDamage { target_id: defenders[3], amount: 1 };
        let waiting = format!("{state:?}");
        assert!(apply_action_with::<true, _>(&mut state, 0, invalid, &NoopRegistry, &mut Vec::new()).is_err());
        assert_eq!(format!("{state:?}"), waiting);
        let hit = |index| Action::AllocateDamage { target_id: defenders[index], amount: 1 };
        movement_attempt(&mut state, 0, hit(0), &NoopRegistry, &mut history);
        #[cfg(feature = "serde")]
        {
            let next = sorcery_engine::ecs::snapshot::capture(&state);
            for frame in [&allocation, &next] {
                assert_eq!(frame["battle"]["combat_frame"]["id"], first["battle"]["combat_frame"]["id"]);
            }
            assert_ne!(next["battle"]["combat_frame"]["decision"], allocation["battle"]["combat_frame"]["decision"]);
        }
        movement_attempt(&mut state, 0, hit(1), &NoopRegistry, &mut history);
        assert_eq!(state.units[state.unit_index(defenders[0]).unwrap()].damage, 1);
        assert_eq!(state.units[state.unit_index(defenders[1]).unwrap()].damage, 1);
        assert!(state.unit_index(defenders[2]).is_none());
        assert!(!state.units[state.unit_index(defenders[3]).unwrap()].tapped);
        assert!(!state.has_pending_response());
        history
    };
    let [first, replay] = [run(), run()];
    assert_eq!(first, replay);
}

#[test]
fn move_and_attack_offers_a_target_created_by_the_arrival_trigger() {
    fn replace_target(state: &mut GameState, site: Site, _: u16, from: Option<Loc>, to: Loc, _: bool) {
        if from.is_some() && to.sq == site.sq {
            let old_target = state.units.iter().find(|unit| unit.card.def().name == "Bosk Troll").unwrap().id;
            deal_damage_to_unit_id(state, old_target, 30);
            summon_token_at(state, "Foot Soldier", 1, to.sq, to.region).unwrap();
        }
    }
    struct Arrival;
    impl ScriptRegistry for Arrival {
        fn site_movement(&self, card: CardId) -> Option<SiteMovementHook> {
            (card.def().name == "Active Volcano").then_some(replace_target)
        }
    }

    let mut state = realm();
    state.sites[3] = Some(Site::played(card_by_name("Active Volcano").unwrap(), 0, 3));
    let attacker = minion(&mut state, "Greater Blood Demon", 0, 2);
    let removed = minion(&mut state, "Bosk Troll", 1, 3);
    let dest = Loc { sq: 3, region: Region::Surface };
    let movement = Action::MoveUnit { unit_id: attacker, dest };
    let legal = expand_actions_with(&state, 0, &Arrival);
    assert!(legal.contains(&movement));
    assert!(!legal.contains(&Action::MoveAndAttack { attacker_id: attacker, dest, target: AttackTarget::Unit(removed) }));

    act(&mut state, 0, movement, &Arrival);
    assert_eq!(state.action_player(), 0);
    assert!(state.unit_index(removed).is_none());
    assert!(expand_actions_with(&state, 1, &Arrival).is_empty());
    let new = state.units.iter().find(|unit| unit.card.def().name == "Foot Soldier").unwrap().id;
    let choose = |target| Action::ChooseMoveAttack { attacker_id: attacker, target };
    assert_eq!(expand_actions_with(&state, 0, &Arrival), [choose(Some(AttackTarget::Unit(new))), choose(None)]);
    assert!(apply_action_with::<false, _>(&mut state, 0, choose(Some(AttackTarget::Unit(removed))), &Arrival, &mut Vec::new()).is_err());
    act(&mut state, 0, choose(Some(AttackTarget::Unit(new))), &Arrival);
    assert!(state.unit_index(new).is_none());
    assert!(!state.has_pending_response());
}

fn defend<R: ScriptRegistry>(state: &mut GameState, ids: &[u16], registry: &R) {
    let units = ids
        .iter()
        .fold(0, |mask, &id| mask | (1 << state.unit_index(id).unwrap()));
    act(state, 1, Action::Defend { units }, registry);
}

#[test]
fn defending_avatar_loots_vaults_before_the_fight() {
    let [first, replay] = [defending_avatar_vaults(), defending_avatar_vaults()];
    assert_eq!(first, replay);
}

fn defending_avatar_vaults() -> Vec<String> {
    let registry = sorcery_engine::StaticScriptRegistry::build();
    let mut state = realm_with_driver();
    state.sites[3] = Some(Site::played(card_by_name("Vaults of Zul").unwrap(), 1, 3));
    let attacker = minion(&mut state, "Bosk Troll", 0, 2);
    let defender = state.players[1].avatar_unit_id;
    let index = state.unit_index(defender).unwrap();
    state.units[index].sq = 4;
    for _ in 0..3 {
        state.players[1]
            .spellbook
            .push(card_by_name("Lash").unwrap());
    }
    let mut history = Vec::new();
    movement_attempt(
        &mut state, 0,
        Action::MoveAndAttack {
            attacker_id: attacker, dest: Loc { sq: 3, region: Region::Surface }, target: AttackTarget::Site,
        },
        &registry, &mut history,
    );
    #[cfg(feature = "serde")]
    let before = sorcery_engine::ecs::snapshot::capture(&state);
    let life = state.avatar_of(1).unwrap().life;
    let units = 1 << state.unit_index(defender).unwrap();
    movement_attempt(&mut state, 1, Action::Defend { units }, &registry, &mut history);
    assert_eq!(state.avatar_of(1).unwrap().sq, 3);
    assert_eq!(state.avatar_of(1).unwrap().life, life);
    #[cfg(feature = "serde")]
    {
        let draw = &sorcery_engine::ecs::snapshot::capture(&state)["declared_draw"];
        let driver = &draw["frames"]["driver"];
        let stack = driver["stack"].as_array().unwrap();
        assert_eq!(stack.len(), 2);
        assert_eq!(stack[0]["id"], before["battle"]["combat_frame"]["id"]);
        assert_eq!(stack[0]["payload"]["fields"]["variant"], "Defense");
        assert_eq!(stack[0]["slot"]["fields"], stack[1]["id"]);
        assert_eq!(stack[1]["parent"], stack[0]["id"]);
        assert_eq!(driver["decision"]["owner"], stack[1]["id"]);
    }
    movement_attempt(
        &mut state,
        1,
        Action::DeclareDrawSplit { sites: 0 },
        &registry,
        &mut history,
    );
    for _ in 0..3 {
        movement_attempt(
            &mut state,
            1,
            Action::DrawChoice {
                deck: DeckChoice::Spellbook,
            },
            &registry,
            &mut history,
        );
    }
    assert_eq!(state.players[1].hand.len(), 3);
    assert_eq!(state.avatar_of(1).unwrap().life, life - 3);
    assert!(!state.has_pending_response());
    history
}

#[test]
fn pending_deathrites_interrupt_defense_before_the_next_defender_moves() {
    struct Registry;
    fn damage_on_arrival(
        state: &mut GameState,
        site: Site,
        id: u16,
        from: Option<Loc>,
        to: Loc,
        _: bool,
    ) {
        if from.is_none()
            || to.sq != site.sq
            || state
                .unit_index(id)
                .is_none_or(|i| state.units[i].card.def().name != "Hellhounds")
        {
            return;
        }
        let hounds: Vec<_> = state
            .units
            .iter()
            .filter(|u| u.card.def().name == "Hellhounds")
            .map(|u| u.id)
            .collect();
        for hound in hounds {
            deal_damage_to_unit_id(state, hound, 30);
        }
    }
    impl ScriptRegistry for Registry {
        fn site_movement(&self, card: CardId) -> Option<SiteMovementHook> {
            (card.def().name == "Active Volcano").then_some(damage_on_arrival)
        }
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            (card.def().name == "Hellhounds").then_some(|_, _| {})
        }
    }
    let mut state = realm();
    state.sites[3] = Some(Site::played(card_by_name("Active Volcano").unwrap(), 1, 3));
    let attacker = minion(&mut state, "Bosk Troll", 0, 2);
    let first = minion(&mut state, "Hellhounds", 1, 4);
    let second = minion(&mut state, "Bosk Troll", 1, 8);
    let other = minion(&mut state, "Hellhounds", 1, 19);
    attack(&mut state, attacker, &Registry);
    act(&mut state, 1, Action::ChooseDefender { unit_id: first }, &Registry);

    assert_eq!(state.units[state.unit_index(second).unwrap()].sq, 8);
    let order = Action::OrderDeathrite { unit_id: other };
    assert!(expand_actions_with(&state, 1, &Registry).contains(&order));
    act(&mut state, 1, order, &Registry);

    assert!(state.unit_index(first).is_none());
    assert!(state.unit_index(other).is_none());
    assert_eq!(state.units[state.unit_index(second).unwrap()].sq, 8);
    defend(&mut state, &[second], &Registry);
    assert!(state.unit_index(attacker).is_none());
    assert!(state.unit_index(second).is_none());
    assert!(!state.has_pending_response());
}

struct BystanderDeathrites {
    remove_exit: bool,
}

fn damage_on_arrival(
    state: &mut GameState,
    site: Site,
    _id: u16,
    from: Option<Loc>,
    to: Loc,
    _: bool,
) {
    if from.is_none() || to.sq != site.sq {
        return;
    }
    let bystanders: Vec<_> = state
        .units
        .iter()
        .filter(|unit| unit.card.def().name == "Field Laborers")
        .map(|unit| unit.id)
        .collect();
    for id in bystanders {
        deal_damage_to_unit_id(state, id, 30);
    }
}

impl ScriptRegistry for BystanderDeathrites {
    fn site_movement(&self, card: CardId) -> Option<SiteMovementHook> {
        matches!(card.def().name, "Active Volcano" | "Vaults of Zul").then_some(damage_on_arrival)
    }

    fn deathrite(&self, card: CardId) -> Option<HookFn> {
        if card.def().name != "Field Laborers" {
            return None;
        }
        if self.remove_exit {
            Some(|state, _| state.sites[4] = None)
        } else {
            Some(|_, _| {})
        }
    }
}

#[test]
fn a_defender_resumes_its_remaining_path_after_intermediate_deathrites() {
    defender_resumes_after_deathrites();
}

fn defender_resumes_after_deathrites() {
    let registry = BystanderDeathrites { remove_exit: false };
    let mut state = realm_with_driver();
    state.sites[3] = Some(Site::played(card_by_name("Active Volcano").unwrap(), 1, 3));
    let attacker = minion(&mut state, "Bosk Troll", 0, 1);
    let defender = minion(&mut state, "Rimland Nomads", 1, 4);
    let bystanders = [15, 19].map(|sq| minion(&mut state, "Field Laborers", 1, sq));
    let index = state.unit_index(defender).unwrap();
    state.units[index].temp_power = 4;
    act(
        &mut state,
        0,
        Action::MoveAndAttack {
            attacker_id: attacker,
            dest: Loc {
                sq: 2,
                region: Region::Surface,
            },
            target: AttackTarget::Site,
        },
        &registry,
    );
    defend(&mut state, &[defender], &registry);

    assert_eq!(state.units[state.unit_index(defender).unwrap()].sq, 3);
    let order = Action::OrderDeathrite {
        unit_id: bystanders[1],
    };
    assert!(expand_actions_with(&state, 1, &registry).contains(&order));
    act(&mut state, 1, order, &registry);

    let defender = state.units[state.unit_index(defender).unwrap()];
    assert_eq!((defender.sq, defender.damage), (2, 3));
    assert!(state.unit_index(attacker).is_none());
    assert!(!state.has_pending_response());
}

#[test]
fn move_and_attack_resumes_its_declared_path_after_intermediate_deathrites() {
    for remove_exit in [false, true] {
        let first = interrupted_walk(remove_exit);
        let replay = interrupted_walk(remove_exit);
        assert_eq!(first, replay);
    }
}

fn interrupted_walk(remove_exit: bool) -> Vec<String> {
    use sorcery_engine::movement::MovePath;

    let mut history = Vec::new();
    let registry = BystanderDeathrites { remove_exit };
    let mut state = realm_with_driver();
    state.sites[3] = Some(Site::played(card_by_name("Active Volcano").unwrap(), 1, 3));
    let mover = minion(&mut state, "Rimland Nomads", 0, 2);
    carry_whip(&mut state, mover, 2);
    let bystanders = [15, 19].map(|sq| minion(&mut state, "Field Laborers", 1, sq));
    let path = MovePath::from_steps(&[3, 4].map(|sq| Loc {
        sq,
        region: Region::Surface,
    }))
    .unwrap();
    let life = state.avatar_of(1).unwrap().life;
    movement_attempt(
        &mut state,
        0,
        Action::MoveByPath {
            unit_id: mover,
            path,
            attack: None,
        },
        &registry,
        &mut history,
    );

    assert_eq!(state.units[state.unit_index(mover).unwrap()].sq, 3);
    assert_eq!(state.artifacts[0].sq, 3);
    assert_eq!(state.artifacts[0].carried_by, Some(mover));
    assert_eq!(state.avatar_of(1).unwrap().life, life);
    #[cfg(feature = "serde")]
    {
        let paused = sorcery_engine::ecs::snapshot::capture(&state);
        let death = &paused["death_flow"];
        assert_eq!(death["continuation"]["variant"], "MoveAttack");
        let driver = &death["frames"]["driver"];
        let [caller, settlement, wave] = driver["stack"].as_array().unwrap().as_slice() else {
            panic!("expected the movement caller, settlement and Deathrite wave");
        };
        assert_eq!(caller["payload"]["variant"], "Movement");
        assert_eq!(caller["slot"]["fields"], settlement["id"]);
        assert_eq!(wave["payload"]["variant"], "Wave");
        assert_eq!(driver["decision"]["owner"], wave["id"]);
    }
    let order = Action::OrderDeathrite {
        unit_id: bystanders[1],
    };
    assert!(expand_actions_with(&state, 1, &registry).contains(&order));
    movement_attempt(&mut state, 1, order, &registry, &mut history);

    let unit = state.units[state.unit_index(mover).unwrap()];
    assert_eq!(unit.sq, if remove_exit { 3 } else { 4 });
    assert_eq!(state.artifacts[0].sq, unit.sq);
    assert_eq!(state.artifacts[0].carried_by, Some(mover));
    assert_eq!(state.avatar_of(1).unwrap().life, life);
    let choose = Action::ChooseMoveAttack {
        attacker_id: mover,
        target: Some(AttackTarget::Site),
    };
    assert!(expand_actions_with(&state, 0, &registry).contains(&choose));
    movement_attempt(&mut state, 0, choose, &registry, &mut history);
    assert_eq!(
        state.avatar_of(1).unwrap().life,
        life - state.unit_attack(&unit)
    );
    assert!(!state.has_pending_response());
    history
}

#[test]
fn walking_carrier_detaches_only_the_passenger_barred_by_gnome_hollows() {
    use sorcery_engine::effects::NoopRegistry;

    let run = || {
        let mut state = realm_with_driver();
        state.sites[3] = Some(Site::played(card_by_name("Gnome Hollows").unwrap(), 1, 3));
        let carrier = minion(&mut state, "Beast of Burden", 0, 2);
        let blocked = minion(&mut state, "Bosk Troll", 0, 2);
        let travels = minion(&mut state, "Field Laborers", 0, 2);
        for passenger in [blocked, travels] {
            let index = state.unit_index(passenger).unwrap();
            state.units[index].carried_by = Some(carrier);
        }
        carry_whip(&mut state, carrier, 2);
        let mut history = Vec::new();
        movement_attempt(
            &mut state,
            0,
            Action::MoveUnit {
                unit_id: carrier,
                dest: Loc {
                    sq: 3,
                    region: Region::Surface,
                },
            },
            &NoopRegistry,
            &mut history,
        );
        let at = |id| {
            let row = &state.units[state.unit_index(id).unwrap()];
            (row.sq, row.carried_by)
        };
        assert_eq!(at(carrier), (3, None));
        assert_eq!(at(travels), (3, Some(carrier)));
        assert_eq!(at(blocked), (2, None));
        assert_eq!(
            (state.artifacts[0].sq, state.artifacts[0].carried_by),
            (3, Some(carrier))
        );
        history
    };
    let [first, replay] = [run(), run()];
    assert_eq!(first, replay);
}

#[test]
fn persecutor_resolves_arrival_deathrites_before_its_vaults_stop() {
    let registry = BystanderDeathrites { remove_exit: false };
    let mut state = realm();
    state.sites[3] = Some(Site::played(card_by_name("Vaults of Zul").unwrap(), 1, 3));
    let avatar = state.players[0].avatar_unit_id;
    let index = state.unit_index(avatar).unwrap();
    state.units[index].card = card_by_name("Persecutor").unwrap();
    state.units[index].sq = 2;
    minion(&mut state, "Greater Blood Demon", 1, 4);
    let bystanders = [15, 19].map(|sq| minion(&mut state, "Field Laborers", 1, sq));
    let step = Action::ActivateAbility {
        source_id: avatar,
        ability: Activation::Printed { slot: 0, target_sq: Some(3), target_unit: None },
    };
    assert!(expand_actions_with(&state, 0, &registry).contains(&step));
    act(&mut state, 0, step, &registry);

    assert_eq!(state.avatar_of(0).unwrap().sq, 3);
    assert!(!state.sites[3].unwrap().vault_claimed);
    let order = Action::OrderDeathrite {
        unit_id: bystanders[1],
    };
    assert!(expand_actions_with(&state, 1, &registry).contains(&order));
    act(&mut state, 1, order, &registry);

    assert!(state.sites[3].unwrap().vault_claimed);
    assert_eq!(
        state.pending_declared_draw_source(),
        card_by_name("Vaults of Zul")
    );
    assert!(bystanders.iter().all(|&id| state.unit_index(id).is_none()));
}

#[test]
fn a_preselected_attack_waits_for_an_arrival_draw_then_rechecks_its_target() {
    struct Arrival;
    fn draw(state: &mut GameState, site: Site, _: u16, from: Option<Loc>, to: Loc, _: bool) {
        if from.is_some() && to.sq == site.sq {
            sorcery_engine::engine::draw_spellbook(state, 0, 1);
        }
    }
    impl ScriptRegistry for Arrival {
        fn site_movement(&self, card: CardId) -> Option<SiteMovementHook> {
            (card.def().name == "Active Volcano").then_some(draw)
        }
    }
    let mut state = realm_with_driver();
    let card = |name| card_by_name(name).unwrap();
    state.sites[3] = Some(Site::played(card("Active Volcano"), 0, 3));
    state.players[0].spellbook.push(card("Blink"));
    let attacker_id = minion(&mut state, "Bosk Troll", 0, 2);
    let victim = minion(&mut state, "Skeleton", 1, 3);
    let a = minion(&mut state, "Bosk Troll", 0, 10);
    minion(&mut state, "Bosk Troll", 0, 11);
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id, card: card("Chains of Prometheus"), owner: 0, controller: 0, sq: 4,
        region: Region::Surface, carried_by: None, tapped: false, facing: 0,
    });
    let attack = Action::MoveAndAttack {
        attacker_id, dest: Loc { sq: 3, region: Region::Surface },
        target: AttackTarget::Unit(victim),
    };
    act(&mut state, 0, attack, &Arrival);
    assert!(state.unit_index(victim).is_some());
    let tap = Action::ChooseUnit { unit_id: a };
    assert!(expand_actions_with(&state, 0, &Arrival).contains(&tap));
    let mut removed = state.clone();
    let slot = removed.unit_index(victim).unwrap();
    removed.remove_unit(slot);
    let replacement = minion(&mut removed, "Skeleton", 1, 3);
    act(&mut removed, 0, tap, &Arrival);
    assert!(removed.unit_index(replacement).is_some());
    act(&mut state, 0, tap, &Arrival);
    assert!(state.unit_index(victim).is_none());
    assert_eq!(state.players[0].hand.as_slice(), &[card("Blink")]);
    assert!(!state.has_pending_response());
}

#[test]
fn cemetery_push_resolves_before_defender_damage_allocation() {
    let registry = sorcery_engine::StaticScriptRegistry::build();
    let mut state = realm();
    state.sites[3] = Some(Site::played(card_by_name("Sold-out Cemetery").unwrap(), 1, 3));
    let attacker = minion(&mut state, "Bosk Troll", 0, 2);
    let first = minion(&mut state, "Skeleton", 1, 3);
    let second = minion(&mut state, "Bone Rabble", 1, 8);
    attack(&mut state, attacker, &registry);
    act(&mut state, 1, Action::ChooseDefender { unit_id: first }, &registry);
    defend(&mut state, &[first, second], &registry);

    // The arriving defender pushes the first defender away. Only one fighter
    // remains, so damage must resolve without asking for an allocation.
    let choices = expand_actions_with(&state, 1, &registry);
    let push = Action::ChooseUnitStep { unit_id: first, dest: Loc { sq: 4, region: Region::Surface } };
    assert!(choices.contains(&push), "push the first defender");
    assert!(expand_actions_with(&state, 0, &registry).is_empty());
    act(&mut state, 1, push, &registry);
    assert_eq!(state.units[state.unit_index(first).unwrap()].sq, 4);
    assert!(state.unit_index(second).is_none());
    assert!(!state.has_pending_response());
}
