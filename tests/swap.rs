use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, Keywords, card_by_name};
use sorcery_engine::ecs::{
    query::{View, validate_world},
};
use sorcery_engine::effects::{
    EffectCtx, HookFn, HookKind, ScriptRegistry, SiteMovementHook, TraceHit, summon_token_at,
};
use sorcery_engine::engine::{
    Action, CastSource, CastTarget, DeckSpec, FootprintRotation, SwapTarget, apply_action_with,
    create_game_in_format,
};
use sorcery_engine::grid::{Border, CardinalDirection, Loc, Region, bit};
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site, Unit};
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
    let decks = std::array::from_fn(|_| DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    });
    let mut state =
        create_game_in_format(decks, 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Pond"), 0, sq as u8));
    }
    state.gain_mana(0, 20);
    state
}

fn minion(state: &mut GameState, name: &str, player: u8, sq: u8) -> u16 {
    summon_token_at(state, name, player, sq, Region::Surface).unwrap()
}

#[test]
fn swap_skips_rotations_of_board_fixed_shapes() {
    let registry = StaticScriptRegistry::build();
    for name in ["Jormungand", "Yog-Sothoth"] {
        let mut state = realm();
        let fixed = minion(&mut state, name, 0, 0);
        let other = minion(&mut state, "Foot Soldier", 1, 1);
        let third = minion(&mut state, "Foot Soldier", 0, 2);
        state.players[0].hand.push(card("Swap"));
        let actions = expand_actions_with(&state, 0, &registry);
        assert!(actions.contains(&cast(&state, target(other, 1), target(third, 2))));
        for action in actions {
            if let Action::CastSpell { target: CastTarget::Swap { first, second }, .. } = action {
                assert!(![first, second].iter().any(|t| matches!(
                    t, SwapTarget::RotatedMinion { unit_id, .. } if *unit_id == fixed
                )));
            }
        }
    }
}

fn unit(state: &GameState, id: u16) -> &Unit {
    &state.units[state.unit_index(id).unwrap()]
}

fn artifact(state: &GameState, id: u16) -> &Artifact {
    state
        .artifacts
        .iter()
        .find(|artifact| artifact.id == id)
        .unwrap()
}

fn item(state: &mut GameState, name: &str, owner: u8, at: Loc, bearer: Option<u16>) -> u16 {
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card(name),
        sq: at.sq,
        region: at.region,
        owner,
        controller: owner,
        carried_by: bearer,
        tapped: false,
        facing: 0,
    });
    id
}

fn target(unit_id: u16, sq: u8) -> SwapTarget {
    SwapTarget::Minion {
        unit_id,
        at: surface(sq),
        placement: None,
    }
}

fn cast(state: &GameState, first: SwapTarget, second: SwapTarget) -> Action {
    Action::CastSpell {
        source: CastSource::Hand(0),
        caster_id: state.players[0].avatar_unit_id,
        target: CastTarget::Swap { first, second },
    }
}

#[track_caller]
fn act(state: &mut GameState, action: Action) -> Vec<TraceHit> {
    let registry = StaticScriptRegistry::build();
    act_with(state, action, &registry)
}

#[track_caller]
fn act_with(
    state: &mut GameState,
    action: Action,
    registry: &impl ScriptRegistry,
) -> Vec<TraceHit> {
    assert!(
        expand_actions_with(state, 0, registry).contains(&action),
        "missing {action:?}"
    );
    let mut trace = vec![];
    apply_action_with::<true, _>(state, 0, action, registry, &mut trace).unwrap();
    assert!(validate_world(View::new(state)).is_ok());
    trace
}

fn face(artifact_id: u16, direction: CardinalDirection) -> Action {
    Action::ChooseFacing {
        artifact_id,
        direction,
    }
}

#[test]
fn swap_chooses_both_sentinel_facings_before_either_teleport() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let first = item(&mut state, "Sentinel Trap", 0, surface(6), None);
    let second = item(&mut state, "Sentinel Trap", 1, surface(8), None);
    let east = minion(&mut state, "Foot Soldier", 1, 9);
    let north = minion(&mut state, "Foot Soldier", 0, 11);
    state.players[0].spellbook.push(card("Swap"));
    state.players[1].spellbook.push(card("Swap"));
    state.players[0].hand.push(card("Swap"));
    let action = cast(
        &state,
        SwapTarget::Artifact(first),
        SwapTarget::Artifact(second),
    );
    let before_payment = state.available_mana(0);
    let trace = act(&mut state, action);
    assert_eq!(state.available_mana(0), before_payment - 3);
    assert!(state.players[0].hand.is_empty());
    assert!(state.players[0].cemetery.is_empty());
    assert!(
        trace
            .iter()
            .all(|hit| !matches!(hit.hook_kind, HookKind::ArtifactTeleport { .. }))
    );

    let first_choice = face(first, CardinalDirection::East);
    let second_choice = face(second, CardinalDirection::North);
    assert_eq!(
        expand_actions_with(&state, 0, &registry),
        CardinalDirection::ALL.map(|dir| face(first, dir))
    );
    assert!(expand_actions_with(&state, 1, &registry).is_empty());
    let before = format!("{state:?}");
    for (player, invalid) in [(1, first_choice), (0, second_choice)] {
        assert!(
            apply_action_with::<true, _>(&mut state, player, invalid, &registry, &mut vec![])
                .is_err()
        );
        assert_eq!(format!("{state:?}"), before);
    }
    #[cfg(feature = "serde")]
    let first_frame = sorcery_engine::ecs::snapshot::capture(&state);
    assert!(act(&mut state, first_choice).is_empty());
    assert_eq!(
        (artifact(&state, first).sq, artifact(&state, first).facing),
        (6, 0)
    );
    assert_eq!(
        (artifact(&state, second).sq, artifact(&state, second).facing),
        (8, 0)
    );
    assert_eq!(
        expand_actions_with(&state, 0, &registry),
        CardinalDirection::ALL.map(|dir| face(second, dir))
    );
    let view = sorcery_engine::ecs::observation::observe_for_policy(
        &state,
        0u8.try_into().unwrap(),
        &registry,
    );
    assert_eq!(
        view.visible_choices,
        CardinalDirection::ALL.map(|dir| face(second, dir))
    );
    #[cfg(feature = "serde")]
    {
        let second_frame = sorcery_engine::ecs::snapshot::capture(&state);
        let first_decision = &first_frame["swap_facing"]["frame"]["driver"]["decision"]["id"];
        let second_decision = &second_frame["swap_facing"]["frame"]["driver"]["decision"]["id"];
        assert!(!first_decision.is_null() && !second_decision.is_null());
        assert_ne!(first_decision, second_decision);
    }
    let before = format!("{state:?}");
    assert!(
        apply_action_with::<true, _>(&mut state, 0, first_choice, &registry, &mut vec![])
            .is_err()
    );
    assert_eq!(format!("{state:?}"), before);

    let trace = act(&mut state, second_choice);
    assert_eq!(
        (artifact(&state, first).sq, artifact(&state, first).facing),
        (8, 1)
    );
    assert_eq!(
        (artifact(&state, second).sq, artifact(&state, second).facing),
        (6, 0)
    );
    assert_eq!(artifact(&state, second).controller, 1);
    assert_eq!(state.players[0].cemetery.as_slice(), [card("Swap")]);
    assert_eq!(
        trace
            .iter()
            .filter(|hit| matches!(hit.hook_kind, HookKind::ArtifactTeleport { .. }))
            .count(),
        2
    );
    assert!(!state.has_pending_response());

    act(&mut state, Action::EndTurn);
    assert!(state.unit_index(east).is_none());
    assert!(state.unit_index(north).is_none());
}

struct ObservesLanding;

impl ScriptRegistry for ObservesLanding {
    fn site_movement(&self, source: CardId) -> Option<SiteMovementHook> {
        fn check_facing(
            state: &mut GameState,
            site: Site,
            unit_id: u16,
            from: Option<Loc>,
            to: Loc,
            final_step: bool,
        ) {
            if to.sq == site.sq && from.is_some() {
                let trap = state
                    .artifacts
                    .iter()
                    .find(|artifact| artifact.card == card("Sentinel Trap"))
                    .unwrap();
                assert_eq!((trap.sq, trap.facing), (6, 2));
            }
            StaticScriptRegistry::build()
                .site_movement(site.card)
                .unwrap()(state, site, unit_id, from, to, final_step);
        }
        (source == card("Bottomless Pit")).then_some(check_facing)
    }

    fn deathrite(&self, source: CardId) -> Option<HookFn> {
        fn check_swap_pending(state: &mut GameState, _: &EffectCtx) {
            assert!(!state.players[0].cemetery.contains(&card("Swap")));
        }
        matches!(source.def().name, "Field Laborers" | "Foot Soldier").then_some(check_swap_pending)
    }
}

#[test]
fn swap_commits_sentinel_facing_before_arrival_and_waits_for_deathrites() {
    let mut state = realm();
    state.sites[8] = Some(Site::played(card("Bottomless Pit"), 1, 8));
    let beast = minion(&mut state, "Beast of Burden", 0, 6);
    let first = minion(&mut state, "Field Laborers", 0, 6);
    let second = minion(&mut state, "Foot Soldier", 0, 6);
    for id in [first, second] {
        let slot = state.unit_index(id).unwrap();
        state.units[slot].carried_by = Some(beast);
    }
    let trap = item(&mut state, "Sentinel Trap", 1, surface(8), None);
    state.players[0].hand.push(card("Swap"));
    let action = cast(&state, target(beast, 6), SwapTarget::Artifact(trap));
    let trace = act_with(&mut state, action, &ObservesLanding);
    assert_eq!(unit(&state, beast).sq, 6);
    assert!(
        trace
            .iter()
            .all(|hit| hit.hook_kind != HookKind::SiteMovement)
    );
    let trace = act_with(
        &mut state,
        face(trap, CardinalDirection::South),
        &ObservesLanding,
    );
    assert!(state.has_pending_response());
    assert!(state.players[0].cemetery.is_empty());
    assert!(trace.iter().any(|hit| matches!(
        hit.hook_kind, HookKind::ArtifactTeleport { artifact, .. } if artifact == trap
    )));
    assert!(trace.iter().all(|hit| hit.hook_kind != HookKind::SiteMovement));
    assert_eq!(
        (artifact(&state, trap).sq, artifact(&state, trap).facing),
        (6, 2)
    );

    // §§235–236. The Pit controller orders all three arrivals. Each rider's
    // Deathrite interrupts its own landing before the next arrival resolves.
    let entrants = [beast, first, second];
    let order = |unit_id| Action::OrderSummonSite { unit_id, sq: 8, granted: false };
    assert!(expand_actions_with(&state, 0, &ObservesLanding).is_empty());
    let choices = expand_actions_with(&state, 1, &ObservesLanding);
    assert_eq!(choices.len(), entrants.len());
    for lead in entrants {
        assert!(choices.contains(&order(lead)));
        let mut declared = state.clone();
        let mut trace = vec![];
        apply_action_with::<true, _>(&mut declared, 1, order(lead), &ObservesLanding, &mut trace)
            .unwrap();
        assert!(trace.is_empty());
        assert!(declared.players[0].cemetery.is_empty());
        let rest: Vec<_> = entrants.into_iter().filter(|&id| id != lead).collect();
        let choices = expand_actions_with(&declared, 1, &ObservesLanding);
        assert_eq!(choices.len(), 2);
        for i in 0..2 {
            let mut branch = declared.clone();
            let next = order(rest[i]);
            assert!(choices.contains(&next));
            let mut trace = vec![];
            apply_action_with::<true, _>(&mut branch, 1, next, &ObservesLanding, &mut trace)
                .unwrap();
            let mut events = trace.iter().map(|hit| (hit.hook_kind, hit.card));
            for id in [lead, rest[i], rest[1 - i]] {
                assert_eq!(events.next(), Some((HookKind::SiteMovement, card("Bottomless Pit"))));
                if id != beast {
                    assert_eq!(events.next(), Some((HookKind::Deathrite, unit(&state, id).card)));
                }
                assert!(branch.unit_index(id).is_none());
            }
            assert!(events.next().is_none());
            assert!(!branch.has_pending_response());
            let cemetery = &branch.players[0].cemetery;
            assert_eq!(cemetery.last(), Some(&card("Swap")));
            assert_eq!(cemetery.iter().filter(|&&id| id == card("Swap")).count(), 1);
            let sentinel = artifact(&branch, trap);
            assert_eq!((sentinel.sq, sentinel.facing), (6, 2));
            assert!(validate_world(View::new(&branch)).is_ok());
        }
    }
}

#[test]
fn swap_does_not_offer_sentinel_facing_without_a_teleport() {
    let mut state = realm();
    let trap = item(&mut state, "Sentinel Trap", 1, surface(6), None);
    let item_id = item(&mut state, "Bull Whip", 0, surface(6), None);
    let warded = minion(&mut state, "Field Laborers", 1, 8);
    let slot = state.unit_index(warded).unwrap();
    state.units[slot].ward = true;
    state.artifacts[0].facing = 3;
    state.players[0].hand.push(card("Swap"));

    let mut prevented = state.clone();
    let action = cast(&prevented, target(warded, 8), SwapTarget::Artifact(trap));
    act(&mut prevented, action);
    assert!(!unit(&prevented, warded).ward);
    assert!(!prevented.has_pending_response());
    assert_eq!(
        (
            artifact(&prevented, trap).sq,
            artifact(&prevented, trap).facing
        ),
        (6, 3)
    );
    assert_eq!(prevented.players[0].cemetery.as_slice(), [card("Swap")]);

    let action = cast(
        &state,
        SwapTarget::Artifact(trap),
        SwapTarget::Artifact(item_id),
    );
    act(&mut state, action);
    assert!(!state.has_pending_response());
    assert_eq!(
        (artifact(&state, trap).sq, artifact(&state, trap).facing),
        (6, 3)
    );
    assert_eq!(state.players[0].cemetery.as_slice(), [card("Swap")]);
}

#[test]
fn swap_exchanges_artifact_bearers_even_at_the_same_location() {
    let mut state = realm();
    let first = minion(&mut state, "Field Laborers", 0, 6);
    let second = minion(&mut state, "Field Laborers", 1, 6);
    let whip = item(&mut state, "Bull Whip", 0, surface(6), Some(first));
    let bow = item(&mut state, "Fail-not Bow", 1, surface(6), Some(second));
    state.players[0].hand.push(card("Swap"));
    let action = cast(
        &state,
        SwapTarget::Artifact(whip),
        SwapTarget::Artifact(bow),
    );
    let trace = act(&mut state, action);
    assert!(
        trace
            .iter()
            .all(|hit| !matches!(hit.hook_kind, HookKind::ArtifactTeleport { .. }))
    );
    assert_eq!(
        (
            artifact(&state, whip).owner,
            state.realm.controller(whip.try_into().unwrap()),
            artifact(&state, whip).carried_by
        ),
        (0, Some(1), Some(second))
    );
    assert_eq!(
        (
            artifact(&state, bow).owner,
            state.realm.controller(bow.try_into().unwrap()),
            artifact(&state, bow).carried_by
        ),
        (1, Some(0), Some(first))
    );
    assert_eq!(state.players[0].cemetery.as_slice(), [card("Swap")]);
}

#[test]
fn swap_transfers_the_cage_slot_and_a_ward_prevents_both_moves() {
    let mut state = realm();
    let prisoner = minion(&mut state, "Field Laborers", 0, 6);
    let replacement = minion(&mut state, "Atlas Wanderers", 1, 10);
    state.players[0].hand.push(card("Cage of Sidrak"));
    act(
        &mut state,
        Action::CastArtifact {
            hand_idx: 0,
            sq: 6,
            region: Region::Surface,
        },
    );
    let cage = state.artifacts[0].id;
    assert_eq!(unit(&state, prisoner).cage(), Some(cage));
    state.players[0].hand.push(card("Swap"));
    let action = cast(&state, target(prisoner, 6), target(replacement, 10));

    let mut warded = state.clone();
    let slot = warded.unit_index(replacement).unwrap();
    warded.units[slot].ward = true;
    act(&mut warded, action);
    assert!(!unit(&warded, replacement).ward);
    assert_eq!(
        (unit(&warded, prisoner).sq, unit(&warded, prisoner).cage()),
        (6, Some(cage))
    );
    assert_eq!(unit(&warded, replacement).sq, 10);

    let trace = act(&mut state, action);
    assert_eq!(
        trace
            .iter()
            .filter(|hit| matches!(hit.hook_kind, HookKind::Teleport { .. }))
            .count(),
        2
    );
    assert_eq!(
        (unit(&state, prisoner).sq, unit(&state, prisoner).cage()),
        (10, None)
    );
    assert!(unit(&state, prisoner).tapped);
    assert!(!unit(&state, prisoner).is_disabled());
    assert_eq!(
        (
            unit(&state, replacement).sq,
            unit(&state, replacement).cage()
        ),
        (6, Some(cage))
    );
    assert!(unit(&state, replacement).is_disabled() && unit(&state, replacement).tapped);

    let loose = item(&mut state, "Bull Whip", 0, surface(7), None);
    state.players[0].hand.push(card("Swap"));
    let action = cast(
        &state,
        SwapTarget::Artifact(cage),
        SwapTarget::Artifact(loose),
    );
    act(&mut state, action);
    assert_eq!(artifact(&state, cage).sq, 7);
    assert_eq!(
        (
            unit(&state, replacement).sq,
            unit(&state, replacement).cage()
        ),
        (7, Some(cage))
    );
}

#[test]
fn swap_moves_a_minion_into_an_artifact_slot_when_the_bearer_can_carry_it() {
    for (name, can_carry) in [("Beast of Burden", true), ("Field Laborers", false)] {
        let mut state = realm();
        let incoming = minion(&mut state, "Field Laborers", 0, 6);
        let bearer = minion(&mut state, name, 0, 7);
        let whip = item(&mut state, "Bull Whip", 0, surface(7), Some(bearer));
        state.players[0].hand.push(card("Swap"));
        let action = cast(&state, target(incoming, 6), SwapTarget::Artifact(whip));
        act(&mut state, action);
        assert_eq!(
            (unit(&state, incoming).sq, unit(&state, incoming).carried_by),
            (7, can_carry.then_some(bearer))
        );
        assert_eq!(
            (artifact(&state, whip).sq, artifact(&state, whip).carried_by),
            (6, None)
        );
    }
}

#[test]
fn swap_requires_a_shared_region_and_explicit_oversized_placement() {
    let mut state = realm();
    let giant = minion(&mut state, "Mountain Giant", 0, 6);
    let bow = item(&mut state, "Fail-not Bow", 0, surface(7), Some(giant));
    let loose = item(&mut state, "Bull Whip", 0, surface(8), None);
    let underwater = item(
        &mut state,
        "Treasure",
        0,
        Loc {
            sq: 8,
            region: Region::Underwater,
        },
        None,
    );
    state.players[0].hand.push(card("Swap"));
    let explicit = SwapTarget::Minion {
        unit_id: giant,
        at: surface(12),
        placement: Some(surface(7)),
    };
    let registry = StaticScriptRegistry::build();
    let before = format!("{state:?}");
    let offers = expand_actions_with(&state, 0, &registry);
    for invalid in [
        cast(&state, explicit, SwapTarget::Artifact(underwater)),
        cast(&state, target(giant, 12), SwapTarget::Artifact(loose)),
        cast(
            &state,
            SwapTarget::Artifact(loose),
            SwapTarget::Artifact(loose),
        ),
        cast(
            &state,
            SwapTarget::Minion {
                unit_id: giant,
                at: surface(13),
                placement: Some(surface(7)),
            },
            SwapTarget::Artifact(loose),
        ),
    ] {
        assert!(!offers.contains(&invalid));
        assert!(
            apply_action_with::<false, _>(&mut state, 0, invalid, &registry, &mut vec![])
                .is_err()
        );
        assert_eq!(format!("{state:?}"), before);
    }
    let action = cast(&state, explicit, SwapTarget::Artifact(loose));
    act(&mut state, action);
    assert_eq!(unit(&state, giant).sq, 7);
    assert_eq!(
        (artifact(&state, bow).sq, artifact(&state, bow).carried_by),
        (8, Some(giant))
    );
    assert_eq!(
        (
            artifact(&state, loose).sq,
            artifact(&state, loose).carried_by
        ),
        (12, None)
    );
}

#[test]
fn swap_rotates_an_oversized_minions_cargo_around_its_targeted_portion() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let giant = minion(&mut state, "Mountain Giant", 0, 6);
    let bow = item(&mut state, "Fail-not Bow", 0, surface(6), Some(giant));
    let whip = item(&mut state, "Bull Whip", 0, surface(12), Some(giant));
    let ordinary = minion(&mut state, "Foot Soldier", 1, 8);
    state.players[0].hand.push(card("Swap"));
    let turned = |unit_id, at, placement, rotation| SwapTarget::RotatedMinion {
        unit_id,
        at: surface(at),
        placement: surface(placement),
        rotation,
    };
    let offer = |at, placement, rotation| {
        cast(
            &state,
            turned(giant, at, placement, rotation),
            target(ordinary, 8),
        )
    };
    let actions = expand_actions_with(&state, 0, &registry);
    for (placement, rotation) in [
        (8, FootprintRotation::Clockwise),
        (3, FootprintRotation::HalfTurn),
        (2, FootprintRotation::Counterclockwise),
    ] {
        assert!(actions.contains(&offer(7, placement, rotation)));
    }
    let action = offer(7, 8, FootprintRotation::Clockwise);
    let before = format!("{state:?}");
    for invalid in [
        offer(7, 7, FootprintRotation::Clockwise),
        offer(13, 8, FootprintRotation::Clockwise),
        cast(
            &state,
            SwapTarget::Minion {
                unit_id: giant,
                at: surface(7),
                placement: Some(surface(8)),
            },
            turned(ordinary, 8, 7, FootprintRotation::Clockwise),
        ),
    ] {
        assert!(!actions.contains(&invalid));
        assert!(
            apply_action_with::<true, _>(&mut state, 0, invalid, &registry, &mut vec![])
                .is_err()
        );
        assert_eq!(format!("{state:?}"), before);
    }
    act(&mut state, action);
    assert_eq!(
        sorcery_engine::ecs::geometry::occupied_squares(unit(&state, giant)),
        bit(8) | bit(9) | bit(13) | bit(14)
    );
    assert_eq!(unit(&state, ordinary).sq, 7);
    assert_eq!(
        (artifact(&state, bow).sq, artifact(&state, bow).carried_by),
        (13, Some(giant))
    );
    assert_eq!(
        (artifact(&state, whip).sq, artifact(&state, whip).carried_by),
        (9, Some(giant))
    );
    assert!(validate_world(View::new(&state)).is_ok());
}

#[test]
fn swap_rotation_preserves_the_region_of_each_oversized_portion() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let giant = minion(&mut state, "Mountain Giant", 0, 6);
    let index = state.unit_index(giant).unwrap();
    state.units[index].extra_keywords = Keywords(Keywords::VOIDWALK);
    state.sites[12] = None;
    let relic = item(
        &mut state,
        "Fail-not Bow",
        0,
        Loc {
            sq: 12,
            region: Region::Void,
        },
        Some(giant),
    );
    let second = minion(&mut state, "Foot Soldier", 1, 8);
    state.players[0].hand.push(card("Swap"));
    let action = cast(
        &state,
        SwapTarget::RotatedMinion {
            unit_id: giant,
            at: surface(7),
            placement: surface(8),
            rotation: FootprintRotation::Clockwise,
        },
        target(second, 8),
    );
    // Both destination footprints admit a Voidwalker. Only square 9
    // keeps the original Void portion in its region after the rotation.
    state.sites[14] = None;
    let before = format!("{state:?}");
    assert!(!expand_actions_with(&state, 0, &registry).contains(&action));
    assert!(
        apply_action_with::<true, _>(&mut state, 0, action, &registry, &mut vec![]).is_err()
    );
    assert_eq!(format!("{state:?}"), before);
    state.sites[14] = Some(Site::played(card("Pond"), 0, 14));
    state.sites[9] = None;
    assert!(expand_actions_with(&state, 0, &registry).contains(&action));
    act(&mut state, action);
    let cargo = artifact(&state, relic);
    assert_eq!(
        (cargo.sq, cargo.region, cargo.carried_by),
        (9, Region::Void, Some(giant))
    );
    assert!(validate_world(View::new(&state)).is_ok());
}

#[test]
fn swap_rotates_an_animated_wall_and_uses_its_previous_shape_for_arrival() {
    struct WatchWall;
    impl ScriptRegistry for WatchWall {
        fn site_movement(&self, source: CardId) -> Option<SiteMovementHook> {
            fn site_move(_: &mut GameState, site: Site, _: u16, _: Option<Loc>, _: Loc, _: bool) {
                assert!(matches!(site.sq, 6 | 12));
            }
            (source == card("Pond")).then_some(site_move)
        }
    }

    let mut state = realm();
    state.units[0].card = card("Enchantress");
    let wall = state.alloc_id();
    state.auras.push(sorcery_engine::state::Aura {
        animation: None,
        copied_from: None,
        mesmerism: None,
        owner: 0,
        id: wall,
        card: card("Wall of Fire"),
        controller: 0,
        sq_mask: bit(6) | bit(7),
        entered_turn: 1,
        entered_at: 1,
        border: Some(Border {
            square: 6,
            direction: CardinalDirection::East,
        }),
    });
    state.players[0].hand.extend([card("Swap"), card("Swap")]);
    let from = item(&mut state, "Bull Whip", 1, surface(12), None);
    let other = item(&mut state, "Fail-not Bow", 1, surface(8), None);
    let animation_cast = cast(
        &state,
        SwapTarget::Artifact(from),
        SwapTarget::Artifact(other),
    );
    act(&mut state, animation_cast);
    act(
        &mut state,
        Action::AnimateAura {
            aura_id: Some(wall),
        },
    );
    assert_eq!(
        sorcery_engine::ecs::geometry::occupied_squares(unit(&state, wall)),
        bit(6) | bit(7)
    );
    let action = cast(
        &state,
        SwapTarget::RotatedMinion {
            unit_id: wall,
            at: surface(6),
            placement: surface(7),
            rotation: FootprintRotation::Clockwise,
        },
        SwapTarget::Artifact(other),
    );
    assert!(expand_actions_with(&state, 0, &WatchWall).contains(&action));
    act_with(&mut state, action, &WatchWall);
    let trace = act_with(
        &mut state,
        Action::AnimateAura { aura_id: None },
        &WatchWall,
    );
    assert_eq!(
        trace
            .iter()
            .filter(|event| event.hook_kind == HookKind::SiteMovement)
            .count(),
        2
    );
    assert_eq!(
        sorcery_engine::ecs::geometry::occupied_squares(unit(&state, wall)),
        bit(7) | bit(12)
    );
    assert_eq!(state.auras[0].sq_mask, bit(7) | bit(12));
    assert_eq!(
        state.auras[0].border,
        Some(Border {
            square: 12,
            direction: CardinalDirection::South
        })
    );
    assert_eq!(artifact(&state, other).sq, 6);
    assert!(validate_world(View::new(&state)).is_ok());
}
