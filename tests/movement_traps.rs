use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, Keywords, card_by_name};
use sorcery_engine::ecs::{
    query::{View, validate_world},
};
use sorcery_engine::effects::{
    EffectCtx, HookFn, HookKind, ScriptRegistry, SiteMovementHook, TraceHit,
    deal_damage_simultaneously, summon_token_at,
};
use sorcery_engine::engine::{
    Action, DeckChoice, DeckSpec, FlightPath, apply_action_with,
    create_game_in_format,
};
use sorcery_engine::grid::{Border, CardinalDirection, Loc, Region, bit};
use sorcery_engine::state::{Artifact, Aura, GameFormat, GameState, Phase, Site, Unit};
use sorcery_engine::StaticScriptRegistry;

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
    let mut state =
        create_game_in_format(decks, 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Spire"), 0, sq as u8));
    }
    state
}

fn minion(state: &mut GameState, name: &str, owner: u8, sq: u8) -> u16 {
    summon_token_at(state, name, owner, sq, Region::Surface).unwrap()
}

fn unit(state: &GameState, id: u16) -> &Unit {
    &state.units[state.unit_index(id).unwrap()]
}

fn carried_item(state: &mut GameState, unit_id: u16, sq: u8) {
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card("Bull Whip"),
        owner: 0,
        controller: 0,
        sq,
        region: Region::Surface,
        carried_by: Some(unit_id),
        tapped: false,
        facing: 0,
    });
}

fn border_wall(state: &mut GameState, name: &str) {
    let id = state.alloc_id();
    state.auras.push(Aura {
        id,
        card: card(name),
        owner: 0,
        controller: 0,
        sq_mask: bit(6) | bit(11),
        entered_turn: 1,
        entered_at: 1,
        animation: None,
        copied_from: None,
        mesmerism: None,
        border: Some(Border {
            square: 6,
            direction: CardinalDirection::North,
        }),
    });
}

fn spring(sq: u8, target_sq: u8, target_unit: Option<u16>) -> Action {
    Action::SpringTrap {
        sq,
        target_sq: Some(target_sq),
        target_unit,
    }
}

#[track_caller]
fn act<R: ScriptRegistry>(state: &mut GameState, action: Action, registry: &R) -> Vec<TraceHit> {
    act_for(state, 0, action, registry)
}

#[track_caller]
fn act_for<R: ScriptRegistry>(
    state: &mut GameState,
    player: u8,
    action: Action,
    registry: &R,
) -> Vec<TraceHit> {
    assert!(
        expand_actions_with(state, player, registry).contains(&action),
        "missing {action:?}"
    );
    let mut trace = vec![];
    apply_action_with::<true, _>(state, player, action, registry, &mut trace).unwrap();
    assert!(validate_world(View::new(state)).is_ok());
    trace
}

fn avalanche(sq: u8) -> Action {
    Action::SpringTrap {
        sq,
        target_sq: None,
        target_unit: None,
    }
}

#[test]
fn avalanche_sweeps_forward_disables_stationary_minions_and_expires_for_its_controller() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.sites[6] = Some(Site::played(card("Avalanche"), 0, 6));
    state.sites[11] = Some(Site::played(card("Pond"), 0, 11));
    let starting = minion(&mut state, "Field Laborers", 0, 6);
    let downstream = minion(&mut state, "Field Laborers", 1, 11);
    let terminal = minion(&mut state, "Field Laborers", 1, 16);
    let unaffected = minion(&mut state, "Field Laborers", 1, 7);
    let underwater =
        summon_token_at(&mut state, "Coral-Reef Kelpie", 1, 11, Region::Underwater).unwrap();
    let avatar = state.players[0].avatar_unit_id;
    let avatar_slot = state.unit_index(avatar).unwrap();
    state.units[avatar_slot].sq = 6;
    let terminal_slot = state.unit_index(terminal).unwrap();
    state.units[terminal_slot].disabled = true;
    state.players[0].spellbook.push(card("Windblast"));
    state.players[1].spellbook.push(card("Windblast"));

    let before = format!("{state:?}");
    let invalid = spring(6, 7, Some(starting));
    assert!(
        apply_action_with::<true, _>(&mut state, 0, invalid, &registry, &mut vec![]).is_err()
    );
    assert_eq!(format!("{state:?}"), before);
    let mut blocked = state.clone();
    border_wall(&mut blocked, "Wall of Ice");
    act(&mut blocked, avalanche(6), &registry);
    assert_eq!(unit(&blocked, starting).sq, 6);
    assert!(unit(&blocked, starting).is_disabled());
    assert_eq!(unit(&blocked, downstream).sq, 16);

    let mana = state.available_mana(0);
    let trace = act(&mut state, avalanche(6), &registry);
    assert_eq!(state.available_mana(0), mana - 2);
    assert_eq!(state.sites[6].unwrap().card, card("Avalanche"));
    assert!(!state.has_pending_response());
    for id in [starting, downstream, terminal] {
        assert_eq!(unit(&state, id).sq, 16);
        assert!(unit(&state, id).is_disabled());
    }
    assert_eq!(unit(&state, avatar).sq, 16);
    assert!(!unit(&state, avatar).is_disabled());
    assert_eq!(unit(&state, unaffected).sq, 7);
    assert!(!unit(&state, unaffected).is_disabled());
    assert_eq!(
        (unit(&state, underwater).sq, unit(&state, underwater).region),
        (11, Region::Underwater)
    );
    assert!(!unit(&state, underwater).is_disabled());
    let pushed: Vec<_> = trace
        .iter()
        .filter_map(|hit| match hit.hook_kind {
            HookKind::ForcedStep { mover, to } if mover == starting => Some(to.sq),
            _ => None,
        })
        .collect();
    assert_eq!(pushed, [11, 16]);

    act(&mut state, Action::EndTurn, &registry);
    assert_eq!(state.active_player, 1);
    assert!(unit(&state, downstream).is_disabled());
    act_for(
        &mut state,
        1,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
        &registry,
    );
    act_for(&mut state, 1, Action::EndTurn, &registry);
    assert_eq!(state.active_player, 0);
    assert!(!unit(&state, starting).is_disabled());
    assert!(!unit(&state, downstream).is_disabled());
    assert!(unit(&state, terminal).is_disabled());
}

#[test]
fn avalanche_moves_from_player_twos_edge_and_stops_at_the_first_void() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.active_player = 1;
    state.sites[16] = Some(Site::played(card("Avalanche"), 1, 16));
    state.sites[6] = None;
    state.gain_mana(1, 2);
    let starting = minion(&mut state, "Field Laborers", 1, 16);
    let last = minion(&mut state, "Field Laborers", 0, 11);
    let beyond = minion(&mut state, "Field Laborers", 0, 1);
    act_for(&mut state, 1, avalanche(16), &registry);
    assert_eq!(unit(&state, starting).sq, 11);
    assert!(unit(&state, starting).is_disabled());
    assert_eq!(unit(&state, last).sq, 11);
    assert!(unit(&state, last).is_disabled());
    assert_eq!(unit(&state, beyond).sq, 1);
    assert!(!unit(&state, beyond).is_disabled());
}

#[test]
fn avalanche_disables_the_full_starting_cohort_before_deathrites_and_resumes_after_a_vault_draw() {
    let mut state = realm();
    state.sites[6] = Some(Site::played(card("Avalanche"), 0, 6));
    state.sites[11] = Some(Site::played(card("Vaults of Zul"), 0, 11));
    border_wall(&mut state, "Wall of Fire");
    let avatar = state.players[0].avatar_unit_id;
    let avatar_slot = state.unit_index(avatar).unwrap();
    state.units[avatar_slot].sq = 6;
    let first = minion(&mut state, "Monks of Kobalsa", 0, 6);
    let second = minion(&mut state, "Monks of Kobalsa", 0, 6);
    for id in [first, second] {
        let slot = state.unit_index(id).unwrap();
        state.units[slot].damage = 1;
    }
    let already_held = minion(&mut state, "Field Laborers", 1, 16);
    state.players[0].atlas.extend([card("Valley"); 3]);

    act(&mut state, avalanche(6), &Interrupts);
    assert!(state.has_pending_response());
    assert_eq!(unit(&state, avatar).sq, 11);
    assert!(unit(&state, already_held).is_disabled());
    assert!(!state.sites[11].unwrap().vault_claimed);

    act(
        &mut state,
        Action::OrderDeathrite { unit_id: first },
        &Interrupts,
    );
    assert!(state.sites[11].unwrap().vault_claimed);
    assert_eq!(unit(&state, avatar).sq, 11);
    act(
        &mut state,
        Action::DeclareDrawSplit { sites: 3 },
        &Interrupts,
    );
    for remaining in (0..3).rev() {
        act(
            &mut state,
            Action::DrawChoice {
                deck: DeckChoice::Atlas,
            },
            &Interrupts,
        );
        if remaining > 0 {
            assert_eq!(unit(&state, avatar).sq, 11);
        }
    }
    assert_eq!(unit(&state, avatar).sq, 16);
    assert!(!state.has_pending_response());
}

#[test]
fn springstem_flings_a_disabled_enemy_over_brambles_and_then_lands_at_the_pit() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.sites[6] = None;
    state.sites[11] = Some(Site::played(card("Bottomless Pit"), 0, 11));
    state.players[0].hand.push(card("Springstem Meadow"));
    act(
        &mut state,
        Action::AvatarPlaySite { hand_idx: 0, sq: 6 },
        &registry,
    );
    assert_eq!(state.sites[6].unwrap().card, card("Spire"));
    assert_eq!(
        state.sites[6].unwrap().face_down,
        Some(card("Springstem Meadow"))
    );
    let enemy = minion(&mut state, "Field Laborers", 1, 6);
    let index = state.unit_index(enemy).unwrap();
    state.units[index].disabled = true;
    let other = minion(&mut state, "Field Laborers", 1, 7);
    border_wall(&mut state, "Wall of Brambles");
    let before = format!("{state:?}");
    for (player, invalid) in [
        (1, spring(6, 11, Some(enemy))),
        (0, spring(6, 11, Some(other))),
        (0, spring(6, 19, Some(enemy))),
    ] {
        assert!(
            apply_action_with::<true, _>(&mut state, player, invalid, &registry, &mut vec![])
                .is_err()
        );
        assert_eq!(format!("{state:?}"), before);
    }
    let mana = state.available_mana(0);
    let trace = act(&mut state, spring(6, 11, Some(enemy)), &registry);
    assert_eq!(state.available_mana(0), mana - 1);
    assert_eq!(state.sites[6].unwrap().card, card("Springstem Meadow"));
    assert!(state.sites[6].unwrap().face_down.is_none());
    assert!(
        trace
            .iter()
            .all(|hit| !matches!(hit.hook_kind, HookKind::WallOfBrambles { .. }))
    );
    assert!(trace.iter().any(
        |hit| hit.card == card("Bottomless Pit") && hit.hook_kind == HookKind::SiteMovement
    ));
    assert!(state.unit_index(enemy).is_none());
    assert!(state.players[1].cemetery.contains(&card("Field Laborers")));
    assert_eq!(unit(&state, other).sq, 7);
    assert!(!state.has_pending_response());
}

fn flight(source: u8, target: u8, mover: u16, route: &[u8]) -> Action {
    Action::SpringTrapAlong {
        sq: source,
        target_sq: target,
        target_unit: mover,
        path: FlightPath::from_squares(route).unwrap(),
    }
}

fn flight_steps(trace: &[TraceHit], id: u16) -> Vec<u8> {
    trace
        .iter()
        .filter_map(|hit| match hit.hook_kind {
            HookKind::ForcedStep { mover, to } if mover == id => Some(to.sq),
            _ => None,
        })
        .collect()
}

#[test]
fn springstem_selects_tied_shortest_routes_before_running_entry_triggers() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.sites[6] = Some(Site::played(card("Springstem Meadow"), 0, 6));
    state.sites[10] = Some(Site::played(card("Bottomless Pit"), 0, 10));
    border_wall(&mut state, "Wall of Air");
    let mover = minion(&mut state, "Field Laborers", 1, 6);
    let routes: Vec<_> = expand_actions_with(&state, 0, &registry).into_iter().filter(
        |action| matches!(action, Action::SpringTrapAlong { sq: 6, target_sq: 11, target_unit, .. } if *target_unit == mover),
    ).collect();
    assert_eq!(
        routes,
        [5, 7, 10, 12].map(|via| flight(6, 11, mover, &[via, 11]))
    );
    let before = format!("{state:?}");
    for invalid in [
        spring(6, 11, Some(mover)),
        flight(6, 11, mover, &[10, 15, 11]),
    ] {
        assert!(
            apply_action_with::<true, _>(&mut state, 0, invalid, &registry, &mut vec![])
                .is_err()
        );
        assert_eq!(format!("{state:?}"), before);
    }

    let mut pit = state.clone();
    let trace = act(&mut pit, flight(6, 11, mover, &[10, 11]), &registry);
    assert_eq!(flight_steps(&trace, mover), [10]);
    assert!(pit.unit_index(mover).is_none());
    assert!(!pit.has_pending_response());

    let trace = act(&mut state, flight(6, 11, mover, &[12, 11]), &registry);
    assert_eq!(flight_steps(&trace, mover), [12, 11]);
    assert_eq!(unit(&state, mover).sq, 11);
    assert!(!state.has_pending_response());
}

struct DetourDeathrites {
    victims: [u16; 2],
}

impl ScriptRegistry for DetourDeathrites {
    fn deathrite(&self, card: CardId) -> Option<HookFn> {
        Interrupts.deathrite(card)
    }

    fn site_movement(&self, card: CardId) -> Option<SiteMovementHook> {
        fn arrival(
            state: &mut GameState,
            site: Site,
            _: u16,
            from: Option<Loc>,
            to: Loc,
            final_step: bool,
        ) {
            if site.sq == 10 && to.sq == 10 && from.is_some() {
                assert!(!final_step);
                let victims: Vec<_> = state
                    .units
                    .iter()
                    .filter(|unit| unit.sq == 3 && !unit.is_avatar)
                    .map(|unit| unit.id)
                    .collect();
                deal_damage_simultaneously(state, &victims, 9);
            } else if site.sq == 11 && to.sq == 11 && from.is_some() {
                assert!(final_step);
                state.gain_mana(0, 1);
            }
        }
        (card.def().name == "Spire").then_some(arrival)
    }
}

#[test]
fn springstem_resumes_a_unique_shortest_detour_after_intermediate_deathrites() {
    let mut state = realm();
    state.sites[6] = Some(Site::played(card("Springstem Meadow"), 0, 6));
    for square in [5, 7, 12] {
        state.sites[square] = None;
    }
    border_wall(&mut state, "Wall of Air");
    let mover = minion(&mut state, "Field Laborers", 1, 6);
    let victims = [
        minion(&mut state, "Field Laborers", 0, 3),
        minion(&mut state, "Foot Soldier", 0, 3),
    ];
    let registry = DetourDeathrites { victims };
    let mana = state.available_mana(0);
    let trace = act(&mut state, spring(6, 11, Some(mover)), &registry);
    assert_eq!(flight_steps(&trace, mover), [10]);
    assert_eq!(unit(&state, mover).sq, 10);
    assert!(state.has_pending_response());
    assert_eq!(state.available_mana(0), mana - 1);

    let trace = act(
        &mut state,
        Action::OrderDeathrite {
            unit_id: registry.victims[0],
        },
        &registry,
    );
    assert_eq!(flight_steps(&trace, mover), [11]);
    assert_eq!(unit(&state, mover).sq, 11);
    assert_eq!(
        trace
            .iter()
            .filter(|hit| hit.hook_kind == HookKind::Deathrite)
            .count(),
        2
    );
    assert_eq!(state.available_mana(0), mana);
    assert!(!state.has_pending_response());
}

#[test]
fn springstem_preserves_an_oversized_units_void_anchor_at_a_surface_landing() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.sites[7] = Some(Site::played(card("Springstem Meadow"), 0, 7));
    let giant = minion(&mut state, "Mountain Giant", 0, 6);
    let slot = state.unit_index(giant).unwrap();
    state.units[slot].extra_keywords = Keywords(Keywords::VOIDWALK);
    state.sites[6] = None;
    state.sites[5] = None;
    state.units[slot].region = Region::Void;
    carried_item(&mut state, giant, 7);

    // The footprint's Meadow portion moves from 7 to 11, while its anchor
    // moves diagonally from 6 to 10 into The Void.
    state.sites[10] = None;
    act(&mut state, spring(7, 11, Some(giant)), &registry);
    assert_eq!(
        (unit(&state, giant).sq, unit(&state, giant).region),
        (10, Region::Void)
    );
    assert_eq!(
        (state.artifacts[0].sq, state.artifacts[0].region),
        (11, Region::Surface)
    );
    assert_eq!(state.artifacts[0].carried_by, Some(giant));
}

#[test]
fn springstem_translates_an_oversized_footprint_from_the_meadow_portion() {
    let mut state = realm();
    state.sites[7] = Some(Site::played(card("Springstem Meadow"), 0, 7));
    let giant = minion(&mut state, "Mountain Giant", 0, 6);
    carried_item(&mut state, giant, 12);
    act(
        &mut state,
        spring(7, 8, Some(giant)),
        &StaticScriptRegistry::build(),
    );
    assert_eq!(unit(&state, giant).sq, 7);
    assert_eq!(
        (state.artifacts[0].sq, state.artifacts[0].carried_by),
        (13, Some(giant))
    );
}

struct Interrupts;

impl ScriptRegistry for Interrupts {
    fn deathrite(&self, card: CardId) -> Option<HookFn> {
        fn noop(_: &mut GameState, _: &EffectCtx) {}
        matches!(
            card.def().name,
            "Field Laborers" | "Foot Soldier" | "Monks of Kobalsa"
        )
        .then_some(noop)
    }

    fn site_movement(&self, card: CardId) -> Option<SiteMovementHook> {
        fn arrival(state: &mut GameState, site: Site, _: u16, from: Option<Loc>, to: Loc, _: bool) {
            if from.is_some() && to.sq == site.sq && site.sq == 11 {
                state.gain_mana(0, 1);
            }
        }
        (card.def().name == "Spire").then_some(arrival)
    }
}

#[test]
fn springstem_settles_crossing_deathrites_before_the_surviving_landing() {
    let mut state = realm();
    state.sites[6] = Some(Site::played(card("Springstem Meadow"), 0, 6));
    border_wall(&mut state, "Wall of Fire");
    let beast = minion(&mut state, "Beast of Burden", 0, 6);
    let first = minion(&mut state, "Field Laborers", 0, 6);
    let second = minion(&mut state, "Foot Soldier", 0, 6);
    let beast_slot = state.unit_index(beast).unwrap();
    state.units[beast_slot].power_mod = 4;
    for id in [first, second] {
        let slot = state.unit_index(id).unwrap();
        state.units[slot].carried_by = Some(beast);
    }
    let mana = state.available_mana(0);
    let initial = act(&mut state, spring(6, 11, Some(beast)), &Interrupts);
    assert!(state.has_pending_response());
    assert_eq!(unit(&state, beast).sq, 11);
    assert_eq!(state.available_mana(0), mana - 1);
    assert!(
        initial
            .iter()
            .any(|hit| matches!(hit.hook_kind, HookKind::WallOfFire { .. }))
    );
    assert!(
        !initial
            .iter()
            .any(|hit| hit.hook_kind == HookKind::SiteMovement)
    );
    let settled = act(
        &mut state,
        Action::OrderDeathrite { unit_id: first },
        &Interrupts,
    );
    let landing = settled
        .iter()
        .position(|hit| hit.hook_kind == HookKind::SiteMovement)
        .unwrap();
    let rites: Vec<_> = settled
        .iter()
        .enumerate()
        .filter(|(_, hit)| hit.hook_kind == HookKind::Deathrite)
        .collect();
    assert_eq!(rites.len(), 2);
    assert!(rites.iter().all(|&(index, _)| index < landing));
    assert_eq!(state.available_mana(0), mana);
    assert!(!state.has_pending_response());
}

#[test]
fn landslide_swaps_adjacent_sites_and_preserves_oversized_occupants() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.sites[6] = Some(Site::played(card("Landslide"), 0, 6));
    state.sites[1] = Some(Site::played(card("Bedrock"), 1, 1));
    state.sites[7] = Some(Site::played(card("Pond"), 1, 7));
    state.sites[7].as_mut().unwrap().ward = true;
    let giant = minion(&mut state, "Mountain Giant", 0, 6);
    let ally = minion(&mut state, "Foot Soldier", 0, 6);
    let enemy = minion(&mut state, "Field Laborers", 1, 7);
    carried_item(&mut state, ally, 6);
    let before = format!("{state:?}");
    for invalid in [
        spring(6, 1, None),
        spring(6, 12, None),
        spring(6, 7, Some(enemy)),
    ] {
        assert!(
            apply_action_with::<false, _>(&mut state, 0, invalid, &registry, &mut vec![])
                .is_err()
        );
        assert_eq!(format!("{state:?}"), before);
    }
    let mana = state.available_mana(0);
    let trace = act(&mut state, spring(6, 7, None), &registry);
    assert_eq!(state.available_mana(0), mana - 2);
    let landslide = state.sites[7].unwrap();
    assert_eq!(
        (landslide.card, landslide.face_down, landslide.owner),
        (card("Landslide"), None, 0)
    );
    let pond = state.sites[6].unwrap();
    assert_eq!((pond.card, pond.ward, pond.owner), (card("Pond"), true, 1));
    assert_eq!(
        (
            unit(&state, giant).sq,
            unit(&state, ally).sq,
            unit(&state, enemy).sq
        ),
        (6, 7, 6)
    );
    assert_eq!(
        (state.artifacts[0].sq, state.artifacts[0].carried_by),
        (7, Some(ally))
    );
    assert_eq!(
        trace
            .iter()
            .filter(|hit| matches!(hit.hook_kind, HookKind::SiteShift { .. }))
            .count(),
        2
    );
    assert!(
        trace
            .iter()
            .all(|hit| hit.hook_kind != HookKind::SiteMovement)
    );
}

#[test]
fn avalanche_checks_occupied_pass_at_crossing_and_releases_its_guard() {
    let registry = StaticScriptRegistry::build();
    for occupied in [false, true] {
        let mut state = realm();
        state.sites[6] = Some(Site::played(card("Avalanche"), 0, 6));
        state.sites[11] = Some(Site::played(card("Mountain Pass"), 1, 11));
        let flyer = minion(&mut state, "Sacred Scarabs", 0, 6);
        let guard = minion(&mut state, "Bosk Troll", 1, if occupied { 11 } else { 12 });
        let avatar = state.players[0].avatar_unit_id;
        let slot = state.unit_index(avatar).unwrap();
        state.units[slot].sq = 6;
        act(&mut state, avalanche(6), &registry);
        assert!(unit(&state, flyer).is_disabled());
        assert_eq!(unit(&state, flyer).sq, if occupied { 6 } else { 16 });
        assert_eq!(unit(&state, guard).sq, if occupied { 16 } else { 12 });
        assert_eq!(unit(&state, avatar).sq, 16, "the pass only bars minions");
    }
}

#[test]
fn avalanche_respects_the_top_border_of_a_hostile_great_wall() {
    let registry = StaticScriptRegistry::build();
    for controller in [0, 1] {
        let mut state = realm();
        state.sites[6] = Some(Site::played(card("Avalanche"), 0, 6));
        state.sites[11] = Some(Site::played(card("Great Wall"), controller, 11));
        let enemy = minion(&mut state, "Bosk Troll", 1 - controller, 6);
        let ally = minion(&mut state, "Bosk Troll", controller, 6);
        act(&mut state, avalanche(6), &registry);
        assert_eq!(unit(&state, enemy).sq, if controller == 0 { 11 } else { 6 });
        assert_eq!(unit(&state, ally).sq, 16);
        assert!(unit(&state, enemy).is_disabled());
    }
}
