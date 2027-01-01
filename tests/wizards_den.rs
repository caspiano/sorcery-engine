use sorcery_engine::session::Player;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::observation::observe_for_policy;
use sorcery_engine::effects::{HookKind, TraceHit, summon_token_at};
use sorcery_engine::engine::{Action, DeckSpec, Picks, apply_action_with, create_game_in_format};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

const DEN: u8 = 7;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let decks = std::array::from_fn(|_| DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    });
    let mut state = create_game_in_format(decks, 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for (sq, name, owner) in [
        (0, "Spire", 0),
        (1, "Spire", 1),
        (2, "Aqueduct", 0),
        (3, "Aqueduct", 0),
        (5, "Valley", 0),
        (6, "Valley", 0),
        (8, "Valley", 1),
        (11, "Forge", 0),
        (12, "Forge", 0),
        (19, "Valley", 1),
    ] {
        state.sites[usize::from(sq)] = Some(Site::played(card(name), owner, sq));
    }
    for (player, sq) in [(0, 6), (1, 19)] {
        let id = state.players[player].avatar_unit_id;
        let slot = state.unit_index(id).unwrap();
        state.units[slot].sq = sq;
        state.units[slot].region = Region::Surface;
    }
    state
}

#[track_caller]
fn commit(
    state: &mut GameState,
    player: u8,
    action: Action,
    registry: &StaticScriptRegistry,
) -> Vec<TraceHit> {
    assert!(
        expand_actions_with(state, player, registry).contains(&action),
        "{action:?}"
    );
    let mut trace = Vec::new();
    apply_action_with::<true, _>(state, player, action, registry, &mut trace).unwrap();
    trace
}

fn attack(state: &mut GameState, registry: &StaticScriptRegistry) -> Vec<TraceHit> {
    state.active_player = 1;
    let attacker = state.players[1].avatar_unit_id;
    let slot = state.unit_index(attacker).unwrap();
    state.units[slot].sq = DEN;
    state.units[slot].tapped = false;
    state.units[slot].power_mod = -1;
    let mut trace = commit(
        state,
        1,
        Action::AttackSite {
            attacker_id: attacker,
            sq: DEN,
        },
        registry,
    );
    let pass = Action::Defend { units: Picks::NONE };
    if expand_actions_with(state, 0, registry).contains(&pass) {
        trace.extend(commit(state, 0, pass, registry));
    }
    trace
}

fn assert_only_defense_check(trace: &[TraceHit]) {
    assert!(matches!(trace, [TraceHit {
        controller: 1,
        hook_kind: HookKind::DefenseCheck { sq: DEN, .. },
        ..
    }]), "{trace:?}");
}

#[test]
fn genesis_draw_returns_through_chains_before_the_first_undefended_attack() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let chains = state.alloc_id();
    state.artifacts.push(Artifact {
        id: chains,
        owner: 1,
        controller: 1,
        card: card("Chains of Prometheus"),
        sq: 8,
        region: Region::Surface,
        carried_by: None,
        facing: 0,
        tapped: false,
    });
    let warriors =
        [5, 6].map(|sq| summon_token_at(&mut state, "Bosk Troll", 0, sq, Region::Surface).unwrap());
    state.players[0]
        .hand
        .extend([card("Wizard's Den"), card("Pond")]);
    state.players[0].spellbook.push(card("Zap!"));
    commit(
        &mut state,
        0,
        Action::AvatarPlaySite {
            hand_idx: 0,
            sq: DEN,
        },
        &registry,
    );

    assert_eq!(
        expand_actions_with(&state, 0, &registry),
        warriors.map(|unit_id| Action::ChooseUnit { unit_id })
    );
    commit(
        &mut state,
        0,
        Action::ChooseUnit {
            unit_id: warriors[1],
        },
        &registry,
    );
    assert_eq!(
        state.players[0].hand.as_slice(),
        [card("Pond"), card("Zap!")]
    );
    assert!(!state.sites[usize::from(DEN)].unwrap().successfully_attacked);

    let trace = attack(&mut state, &registry);
    assert!(
        trace
            .iter()
            .any(|row| row.hook_kind == HookKind::SiteAttackTrigger { sq: DEN })
    );
    assert_eq!(state.players[0].cemetery.as_slice(), [card("Zap!")]);
    assert_eq!(state.players[0].hand.as_slice(), [card("Pond")]);
    assert_eq!(state.avatar_of(0).unwrap().life, 20);
    assert!(!state.has_pending_response());
}

#[test]
fn the_first_attack_orders_the_den_with_splendor_and_returns_after_the_discard_choice() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.sites[usize::from(DEN)] = Some(Site::played(card("Wizard's Den"), 0, DEN));
    state.gain_mana(0, 10);
    state.players[0].hand.push(card("Sylvan Splendor"));
    commit(
        &mut state,
        0,
        Action::CastAura {
            hand_idx: 0,
            anchor_sq: 6,
        },
        &registry,
    );
    let aura_id = state.auras[0].id;
    state.players[0]
        .hand
        .extend([card("Pond"), card("Zap!"), card("Lash")]);
    assert_only_defense_check(&attack(&mut state, &registry));

    let den = Action::OrderAttackedSite { sq: DEN };
    let splendor = Action::OrderAttackedSiteAura { aura_id };
    assert_eq!(expand_actions_with(&state, 0, &registry), [den, splendor]);
    assert_eq!(
        observe_for_policy(&state, 0u8.try_into().unwrap(), &registry).visible_choices,
        [den, splendor]
    );
    let mut branch = state.clone();
    commit(&mut state, 0, den, &registry);
    commit(&mut branch, 0, splendor, &registry);
    assert_eq!(state.auras.len(), 1);
    assert!(branch.auras.is_empty());

    let discard = Action::discard(2);
    let site = state.sites[usize::from(DEN)].unwrap().card;
    assert_eq!(state.pending_choice_source(Player::P0, discard), Some(site));
    assert_eq!(state.pending_choice_source(Player::P1, discard), None);
    assert_eq!(state.pending_choice_source(Player::P0, Action::discard(0)), None);
    let offers = [Action::discard(1), discard];
    assert_eq!(expand_actions_with(&state, 0, &registry), offers);
    assert_eq!(expand_actions_with(&branch, 0, &registry), offers);
    assert!(expand_actions_with(&state, 1, &registry).is_empty());
    let before = format!("{state:?}");
    for (player, rejected) in [
        (1, discard),
        (0, Action::discard(0)),
    ] {
        assert!(
            apply_action_with::<true, _>(&mut state, player, rejected, &registry, &mut Vec::new())
                .is_err()
        );
    }
    assert_eq!(format!("{state:?}"), before);

    #[cfg(feature = "serde")]
    {
        use sorcery_engine::ecs::snapshot::attempt_for_parity;
        let mut replay = state.clone();
        let left = attempt_for_parity(&mut state, 1, 0, discard, &registry);
        let right = attempt_for_parity(&mut replay, 1, 0, discard, &registry);
        assert_eq!(left, right);
        assert_eq!(left["result"]["variant"], "Advanced");
    }
    #[cfg(not(feature = "serde"))]
    commit(&mut state, 0, discard, &registry);
    commit(&mut branch, 0, discard, &registry);
    assert_eq!(
        state.players[0].cemetery.as_slice(),
        [card("Lash"), card("Sylvan Splendor")]
    );
    assert_eq!(
        branch.players[0].cemetery.as_slice(),
        [card("Sylvan Splendor"), card("Lash")]
    );
    assert_eq!(
        state.players[0].hand.as_slice(),
        [card("Pond"), card("Zap!")]
    );
    assert!(state.auras.is_empty());
    assert!(!state.has_pending_response());

    assert_only_defense_check(&attack(&mut state, &registry));
    assert_eq!(
        state.players[0].hand.as_slice(),
        [card("Pond"), card("Zap!")]
    );
}

#[test]
fn successful_defense_preserves_the_first_attack_and_an_empty_spell_hand_reveals_only_backs() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.sites[usize::from(DEN)] = Some(Site::played(card("Wizard's Den"), 0, DEN));
    let attacker = summon_token_at(&mut state, "Bosk Troll", 1, DEN, Region::Surface).unwrap();
    let defender = summon_token_at(&mut state, "Bosk Troll", 0, DEN, Region::Surface).unwrap();
    let attacker_slot = state.unit_index(attacker).unwrap();
    let defender_slot = state.unit_index(defender).unwrap();
    state.units[attacker_slot].entered_turn = 1;
    state.units[defender_slot].entered_turn = 1;
    state.active_player = 1;
    state.players[0].hand.extend([card("Pond"), card("Forge")]);

    commit(
        &mut state,
        1,
        Action::AttackSite {
            attacker_id: attacker,
            sq: DEN,
        },
        &registry,
    );
    commit(
        &mut state,
        0,
        Action::Defend {
            units: [defender].into(),
        },
        &registry,
    );
    assert!(!state.sites[usize::from(DEN)].unwrap().successfully_attacked);
    let visible = |state: &GameState| observe_for_policy(state, 1u8.try_into().unwrap(), &registry);
    assert_eq!(visible(&state).players[0].revealed_hand_backs.site, 0);

    attack(&mut state, &registry);
    assert!(state.sites[usize::from(DEN)].unwrap().successfully_attacked);
    let view = visible(&state);
    assert_eq!(view.players[0].revealed_hand_backs.site, 2);
    assert!(view.players[0].revealed_hand.is_empty());

    state.players[0].hand.push(card("Zap!"));
    let after_defense = state.players[0].cemetery.len();
    assert_only_defense_check(&attack(&mut state, &registry));
    assert_eq!(state.players[0].cemetery.len(), after_defense);
    state.sites[usize::from(DEN)] = Some(Site::played(card("Wizard's Den"), 0, DEN));
    attack(&mut state, &registry);
    assert_eq!(
        &state.players[0].cemetery.as_slice()[after_defense..],
        [card("Zap!")]
    );
}
