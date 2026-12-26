use sorcery_engine::engine::PreventionKind;
use sorcery_engine::engine::{CastSource, CastTarget, MovementTarget};
use sorcery_engine::engine::ResponseTarget;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{
    EffectCtx, HookFn, HookKind, ScriptRegistry, SiteMovementHook, TraceHit, summon_token_at,
};
use sorcery_engine::engine::{
    Action, DamagePrevention, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{Border, CardinalDirection::North, Loc, Region, bit};
use sorcery_engine::movement::MovePath;
use sorcery_engine::state::{GameFormat, GameState, Phase, PlayerId, Site};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let decks = std::array::from_fn(|_| DeckSpec {
        avatar: card("Avatar of Earth"),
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
    state.sites[4] = Some(Site::played(card("Arid Desert"), 0, 4));
    state.players[0].hand.push(card("Wall of Fire"));
    state.gain_mana(0, 10);
    state
}

fn wall() -> Action {
    Action::CastBorderAura {
        hand_idx: 0,
        border: Border {
            square: 6,
            direction: North,
        },
    }
}

fn surface(sq: u8) -> Loc {
    Loc {
        sq,
        region: Region::Surface,
    }
}

fn summon(state: &mut GameState, name: &str, player: PlayerId, sq: u8, region: Region) -> u16 {
    let id = summon_token_at(state, name, player, sq, region).unwrap();
    let index = state.unit_index(id).unwrap();
    state.units[index].entered_turn = 1;
    id
}

#[track_caller]
fn commit(
    state: &mut GameState,
    player: PlayerId,
    action: Action,
    registry: &impl ScriptRegistry,
) -> Vec<TraceHit> {
    assert!(
        expand_actions_with(state, player, registry).contains(&action),
        "missing {action:?}"
    );
    let mut trace = Vec::new();
    apply_action_with::<true, _>(state, player, action, registry, &mut trace).unwrap();
    trace
}

#[test]
fn fire_wall_offers_both_a_crossing_and_a_safe_path() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let walker = summon(&mut state, "Fine Courser", 0, 6, Region::Surface);
    let slot = state.unit_index(walker).unwrap();
    state.units[slot].power_mod = 4;
    commit(&mut state, 0, wall(), &registry);
    assert_eq!(state.auras[0].sq_mask, bit(6) | bit(11));
    let route = |via| Action::MoveByPath {
        unit_id: walker,
        path: MovePath::from_steps(&[surface(via), surface(12)]).unwrap(),
        attack: None,
    };
    let mut safe = state.clone();
    commit(&mut safe, 0, route(7), &registry);
    assert_eq!((safe.units[slot].sq, safe.units[slot].damage), (12, 0));
    let trace = commit(&mut state, 0, route(11), &registry);
    assert_eq!((state.units[slot].sq, state.units[slot].damage), (12, 3));
    assert_eq!(
        trace
            .iter()
            .filter(|hit| matches!(hit.hook_kind, HookKind::WallOfFire { .. }))
            .count(),
        1
    );
}

#[test]
fn fire_wall_prevention_finishes_before_the_walker_enters_bottomless_pit() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.sites[11] = Some(Site::played(card("Bottomless Pit"), 1, 11));
    let walker = summon(&mut state, "Tufted Turtles", 0, 6, Region::Surface);
    let slot = state.unit_index(walker).unwrap();
    state.units[slot].ward = true;
    commit(&mut state, 0, wall(), &registry);
    let opening = commit(
        &mut state,
        0,
        Action::MoveUnit { unit_id: walker, dest: surface(11) },
        &registry,
    );
    assert_eq!(state.units[slot].sq, 11);
    assert!(state.units[slot].ward);
    assert!(!opening.iter().any(|hit| hit.card == card("Bottomless Pit")));
    let prevent = |effect| Action::ChooseDamagePrevention { unit_id: walker, effect };
    let mut spends_ward = state.clone();
    let death = commit(&mut spends_ward, 0, prevent(DamagePrevention::Ward), &registry);
    assert!(spends_ward.unit_index(walker).is_none());
    let survival = commit(&mut state, 0, prevent(DamagePrevention::Spend(PreventionKind::Printed)), &registry);
    let turtle = &state.units[state.unit_index(walker).unwrap()];
    assert_eq!(turtle.damage, 0);
    assert!(!turtle.ward);
    commit(
        &mut state, 0, Action::ChooseMoveAttack { attacker_id: walker, target: None }, &registry,
    );
    assert!(!state.has_pending_response());
    for trace in [death, survival] {
        assert_eq!(trace.iter().filter(|hit| hit.card == card("Bottomless Pit")).count(), 1);
        assert!(!trace.iter().any(|hit| matches!(hit.hook_kind, HookKind::WallOfFire { .. })));
    }
}

struct Interrupts;

impl ScriptRegistry for Interrupts {
    fn deathrite(&self, card: CardId) -> Option<HookFn> {
        fn noop(_: &mut GameState, _: &EffectCtx) {}
        matches!(card.def().name, "Field Laborers" | "Foot Soldier").then_some(noop)
    }

    fn site_movement(&self, card: CardId) -> Option<SiteMovementHook> {
        fn entered(
            state: &mut GameState,
            site: Site,
            id: u16,
            from: Option<Loc>,
            to: Loc,
            _: bool,
        ) {
            if from.is_some() && to.sq == site.sq && site.sq == 11 {
                assert_eq!(
                    state.units[state.unit_index(id).unwrap()].region,
                    Region::Surface
                );
                state.gain_mana(0, 1);
            }
        }
        matches!(card.def().name, "Spire" | "Stream").then_some(entered)
    }
}

#[test]
fn fire_wall_settles_both_carried_deathrites_before_arrival_once() {
    let run = || {
        let mut state = realm();
        let mover = summon(&mut state, "Beast of Burden", 0, 6, Region::Surface);
        let rider = summon(&mut state, "Field Laborers", 0, 6, Region::Surface);
        let other_rider = summon(&mut state, "Foot Soldier", 0, 6, Region::Surface);
        let mover_slot = state.unit_index(mover).unwrap();
        state.units[mover_slot].power_mod = 4;
        let units =
            (1 << state.unit_index(rider).unwrap()) | (1 << state.unit_index(other_rider).unwrap());
        commit(&mut state, 0, wall(), &Interrupts);
        commit(
            &mut state,
            0,
            Action::PickUpCargo {
                unit_id: mover,
                artifacts: 0,
                units,
            },
            &Interrupts,
        );
        let mana = state.available_mana(0);
        let mut trace = commit(
            &mut state,
            0,
            Action::MoveUnit {
                unit_id: mover,
                dest: surface(11),
            },
            &Interrupts,
        );
        assert!(state.has_pending_response());
        assert_eq!(state.available_mana(0), mana);
        assert_eq!(state.units[mover_slot].sq, 11);
        assert!(
            !trace
                .iter()
                .any(|hit| matches!(hit.hook_kind, HookKind::SiteMovement))
        );
        trace.extend(commit(
            &mut state,
            0,
            Action::OrderDeathrite {
                unit_id: other_rider,
            },
            &Interrupts,
        ));
        assert!(!state.has_pending_response());
        assert_eq!(state.available_mana(0), mana + 1);
        assert_eq!(state.units[state.unit_index(mover).unwrap()].damage, 3);
        assert!(state.unit_index(rider).is_none());
        assert!(state.unit_index(other_rider).is_none());
        assert_eq!(
            trace
                .iter()
                .filter(|hit| matches!(hit.hook_kind, HookKind::WallOfFire { .. }))
                .count(),
            1
        );
        trace
            .into_iter()
            .map(|hit| (hit.card, hit.controller, hit.hook_kind))
            .collect::<Vec<_>>()
    };
    let [first, replay] = [run(), run()];
    assert_eq!(first, replay);

}

#[test]
fn fire_wall_burns_a_dodge_roll_as_forced_traversal() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let attacker = summon(&mut state, "Field Laborers", 0, 6, Region::Surface);
    let dodger = summon(&mut state, "Bosk Troll", 1, 6, Region::Surface);
    state.players[1].hand.push(card("Dodge Roll"));
    for sq in [10, 12] {
        state.sites[sq as usize] = Some(Site::played(card("Stream"), 1, sq));
    }
    let caster_id = state.players[1].avatar_unit_id;
    commit(&mut state, 0, wall(), &registry);
    commit(
        &mut state,
        0,
        Action::AttackUnit {
            attacker_id: attacker,
            target_id: dodger,
        },
        &registry,
    );
    commit(
        &mut state,
        1,
        Action::CastResponse { source: CastSource::Hand(0), caster_id, target: ResponseTarget::AttackedAlly },
        &registry,
    );
    commit(
        &mut state,
        1,
        Action::Evade {
            dest: Some(surface(11)),
        },
        &registry,
    );
    assert!(state.unit_index(dodger).is_none());
    assert_eq!(state.players[1].cemetery[0], card("Bosk Troll"));
    assert_eq!(state.players[1].cemetery[1], card("Dodge Roll"));
    assert!(!state.has_pending_response());
}

#[test]
fn dodge_roll_retains_the_paid_spell_during_fire_prevention() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let attacker = summon(&mut state, "Field Laborers", 0, 6, Region::Surface);
    let dodger = summon(&mut state, "Tufted Turtles", 1, 6, Region::Surface);
    let slot = state.unit_index(dodger).unwrap();
    state.units[slot].ward = true;
    state.players[1].hand.push(card("Dodge Roll"));
    for sq in [10, 12] {
        state.sites[sq as usize] = Some(Site::played(card("Stream"), 1, sq));
    }
    let caster_id = state.players[1].avatar_unit_id;
    commit(&mut state, 0, wall(), &registry);
    commit(&mut state, 0, Action::AttackUnit { attacker_id: attacker, target_id: dodger }, &registry);
    commit(&mut state, 1, Action::CastResponse { source: CastSource::Hand(0), caster_id, target: ResponseTarget::AttackedAlly }, &registry);
    let mut trace = commit(&mut state, 1, Action::Evade { dest: Some(surface(11)) }, &registry);
    assert_eq!(state.action_player(), 1);
    assert!(state.players[1].hand.is_empty() && state.players[1].cemetery.is_empty());
    trace.extend(commit(
        &mut state,
        1,
        Action::ChooseDamagePrevention { unit_id: dodger, effect: DamagePrevention::Spend(PreventionKind::Printed) },
        &registry,
    ));
    let turtle = &state.units[state.unit_index(dodger).unwrap()];
    assert_eq!((turtle.sq, turtle.damage, turtle.ward), (11, 0, true));
    assert_eq!(state.players[1].cemetery.as_slice(), &[card("Dodge Roll")]);
    assert!(!state.has_pending_response());
    assert_eq!(trace.iter().filter(|hit| matches!(hit.hook_kind, HookKind::WallOfFire { .. })).count(), 1);
}

#[test]
fn fire_wall_burns_airborne_crossings_and_skips_teleports_corners_and_subsurface() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let flier = summon(&mut state, "Plumed Pegasus", 0, 6, Region::Surface);
    let burrower = summon(&mut state, "Cave Trolls", 0, 6, Region::Underground);
    let walker = summon(&mut state, "Albespine Pikemen", 0, 6, Region::Surface);
    let caster_id = state.players[0].avatar_unit_id;
    state.players[0].hand.push(card("Blink"));
    commit(&mut state, 0, wall(), &registry);
    let movement = |unit_id, dest| Action::MoveUnit { unit_id, dest };

    let mut crossing = state.clone();
    commit(&mut crossing, 0, movement(flier, surface(11)), &registry);
    assert!(crossing.unit_index(flier).is_none());
    let mut corner = state.clone();
    commit(&mut corner, 0, movement(flier, surface(12)), &registry);
    assert_eq!(corner.units[corner.unit_index(flier).unwrap()].damage, 0);
    let mut underground = state.clone();
    commit(
        &mut underground,
        0,
        movement(
            burrower,
            Loc {
                sq: 11,
                region: Region::Underground,
            },
        ),
        &registry,
    );
    assert_eq!(
        underground.units[underground.unit_index(burrower).unwrap()].damage,
        0
    );

    commit(
        &mut state,
        0,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: None,
            target_unit: None,
        },
        &registry,
    );
    commit(
        &mut state,
        0,
        Action::Teleport {
            unit_id: walker,
            dest: surface(11),
        },
        &registry,
    );
    assert_eq!(state.units[state.unit_index(walker).unwrap()].damage, 0);
}

#[test]
fn windblast_settles_fire_crossings_before_batch_arrival_once() {
    let run = || {
        let mut state = realm();
        let survives = summon(&mut state, "Beast of Burden", 0, 6, Region::Surface);
        let first = summon(&mut state, "Field Laborers", 0, 6, Region::Surface);
        let second = summon(&mut state, "Foot Soldier", 0, 6, Region::Surface);
        let slot = state.unit_index(survives).unwrap();
        state.units[slot].power_mod = 4;
        state.players[0].hand.push(card("Windblast"));
        let caster_id = state.players[0].avatar_unit_id;
        commit(&mut state, 0, wall(), &Interrupts);
        let mana = state.available_mana(0);
        let wind = Action::CastSpell {
            source: CastSource::Hand(0),
            caster_id,
            target: CastTarget::Movement(MovementTarget::Direction(North)),
        };
        let mut trace = commit(&mut state, 0, wind, &Interrupts);
        assert!(state.has_pending_response());
        assert_eq!(state.auras[0].sq_mask, bit(11) | bit(16));
        assert_eq!(state.available_mana(0), mana - 2);
        assert_eq!((state.units[slot].sq, state.units[slot].damage), (11, 3));
        assert!(
            !trace
                .iter()
                .any(|hit| matches!(hit.hook_kind, HookKind::SiteMovement))
        );

        trace.extend(commit(
            &mut state,
            0,
            Action::OrderDeathrite { unit_id: second },
            &Interrupts,
        ));
        assert!(!state.has_pending_response());
        assert_eq!(state.available_mana(0), mana - 1);
        assert!(state.unit_index(first).is_none() && state.unit_index(second).is_none());
        assert_eq!(state.units[state.unit_index(survives).unwrap()].damage, 3);
        assert_eq!(
            trace
                .iter()
                .filter(|hit| matches!(hit.hook_kind, HookKind::WallOfFire { .. }))
                .count(),
            1
        );
        trace
            .into_iter()
            .map(|hit| (hit.card, hit.controller, hit.hook_kind))
            .collect::<Vec<_>>()
    };
    let [first, replay] = [run(), run()];
    assert_eq!(first, replay);

}

fn wave(state: &mut GameState) -> Action {
    state.sites[6] = Some(Site::played(card("Stream"), 0, 6));
    state.players[0].hand.push(card("Wave of Eviction"));
    Action::CastSpell {
        source: CastSource::Hand(0),
        caster_id: state.players[0].avatar_unit_id,
        target: CastTarget::Movement(MovementTarget::Line { origin: 6, direction: North }),
    }
}

#[test]
fn wave_waits_for_fire_prevention_before_its_next_push() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let victim = summon(&mut state, "Tufted Turtles", 1, 6, Region::Surface);
    let companion = summon(&mut state, "Bosk Troll", 1, 6, Region::Surface);
    let slot = state.unit_index(victim).unwrap();
    state.units[slot].ward = true;
    let push = wave(&mut state);
    commit(&mut state, 0, wall(), &registry);
    let mut trace = commit(&mut state, 0, push, &registry);
    assert_eq!(state.action_player(), 1);
    assert_eq!((state.units[slot].sq, state.units[slot].damage), (11, 0));
    assert!(state.unit_index(companion).is_some());
    assert_eq!(state.terrain_masks().water & bit(16), 0);
    assert!(!trace.iter().any(|hit| matches!(hit.hook_kind, HookKind::SiteMovement)));
    trace.extend(commit(
        &mut state,
        1,
        Action::ChooseDamagePrevention { unit_id: victim, effect: DamagePrevention::Ward },
        &registry,
    ));
    assert!(state.unit_index(companion).is_none());
    let turtle = &state.units[state.unit_index(victim).unwrap()];
    assert_eq!((turtle.sq, turtle.damage, turtle.ward), (16, 0, false));
    assert_ne!(state.terrain_masks().water & bit(16), 0);
    assert!(!state.has_pending_response());
    assert_eq!(trace.iter().filter(|hit| matches!(hit.hook_kind, HookKind::WallOfFire { .. })).count(), 1);
}

#[test]
fn wave_of_eviction_floods_the_arrival_then_waits_before_its_next_push() {
    let run = || {
        let mut state = realm();
        let survives = summon(&mut state, "Beast of Burden", 1, 6, Region::Surface);
        let first = summon(&mut state, "Field Laborers", 1, 6, Region::Surface);
        let second = summon(&mut state, "Foot Soldier", 1, 6, Region::Surface);
        let slot = state.unit_index(survives).unwrap();
        state.units[slot].power_mod = 4;
        let push = wave(&mut state);
        commit(&mut state, 0, wall(), &Interrupts);
        let mana = state.available_mana(0);
        let mut trace = commit(&mut state, 0, push, &Interrupts);
        assert!(state.has_pending_response());
        assert_ne!(state.terrain_masks().water & bit(11), 0);
        assert_eq!(state.terrain_masks().water & bit(16), 0);
        assert_eq!(state.available_mana(0), mana - 2);
        assert_eq!((state.units[slot].sq, state.units[slot].damage), (11, 3));
        assert!(
            !trace
                .iter()
                .any(|hit| matches!(hit.hook_kind, HookKind::SiteMovement))
        );

        trace.extend(commit(
            &mut state,
            1,
            Action::OrderDeathrite { unit_id: second },
            &Interrupts,
        ));
        assert!(!state.has_pending_response());
        assert!(state.unit_index(first).is_none() && state.unit_index(second).is_none());
        let survivor = &state.units[state.unit_index(survives).unwrap()];
        assert_eq!((survivor.sq, survivor.damage), (16, 3));
        assert_ne!(state.terrain_masks().water & bit(16), 0);
        assert_eq!(state.available_mana(0), mana - 1);
        assert_eq!(
            trace
                .iter()
                .filter(|hit| matches!(hit.hook_kind, HookKind::WallOfFire { .. }))
                .count(),
            1
        );
        trace
            .into_iter()
            .map(|hit| (hit.card, hit.controller, hit.hook_kind))
            .collect::<Vec<_>>()
    };
    let [first, replay] = [run(), run()];
    assert_eq!(first, replay);

}

#[test]
fn fatal_fire_stops_the_wave_after_applying_damage_to_its_whole_batch() {
    let mut state = realm();
    let avatar = state.unit_index(state.players[1].avatar_unit_id).unwrap();
    state.units[avatar].sq = 6;
    state.units[avatar].life = 0;
    state.units[avatar].deaths_door = true;
    state.units[avatar].door_turn = 2;
    let companion = summon(&mut state, "Beast of Burden", 1, 6, Region::Surface);
    let slot = state.unit_index(companion).unwrap();
    state.units[slot].power_mod = 4;
    let push = wave(&mut state);
    commit(&mut state, 0, wall(), &Interrupts);
    let trace = commit(&mut state, 0, push, &Interrupts);
    assert_eq!((state.phase, state.winner), (Phase::Over, Some(0)));
    assert_eq!((state.units[slot].sq, state.units[slot].damage), (11, 3));
    assert_ne!(state.terrain_masks().water & bit(11), 0);
    assert_eq!(state.terrain_masks().water & bit(16), 0);
    assert!(
        !trace
            .iter()
            .any(|hit| matches!(hit.hook_kind, HookKind::SiteMovement))
    );
}

#[test]
fn call_of_the_sea_submerges_only_after_fire_deathrites_and_arrival() {
    let run = || {
        let mut state = realm();
        for sq in [1, 5, 11] {
            state.sites[sq as usize] = Some(Site::played(card("Stream"), 0, sq));
        }
        let survives = summon(&mut state, "Coral-Reef Kelpie", 0, 6, Region::Surface);
        let first = summon(&mut state, "Field Laborers", 0, 6, Region::Surface);
        let second = summon(&mut state, "Foot Soldier", 0, 6, Region::Surface);
        let waits = summon(&mut state, "Coral-Reef Kelpie", 0, 11, Region::Surface);
        let slot = state.unit_index(survives).unwrap();
        state.units[slot].power_mod = 2;
        state.players[0].hand.push(card("Call of the Sea"));
        let caster_id = state.players[0].avatar_unit_id;
        commit(&mut state, 0, wall(), &Interrupts);
        let mana = state.available_mana(0);
        let mut trace = commit(
            &mut state,
            0,
            Action::CastMagic {
                hand_idx: 0,
                caster_id,
                target_sq: Some(11),
                target_unit: None,
            },
            &Interrupts,
        );
        assert!(state.has_pending_response());
        assert_eq!(state.available_mana(0), mana - 6);
        assert_eq!(state.units[slot].sq, 11);
        assert_eq!(state.units[slot].region, Region::Surface);
        assert_eq!(
            state.units[state.unit_index(waits).unwrap()].region,
            Region::Surface
        );
        assert_eq!(state.units[slot].damage, 3);
        assert!(!trace.iter().any(|hit| matches!(
            hit.hook_kind,
            HookKind::SiteMovement | HookKind::ForcedMove { .. }
        )));
        assert!(trace.iter().any(
            |hit| matches!(hit.hook_kind, HookKind::MovementStep { mover, .. } if mover == survives)
        ));

        trace.extend(commit(
            &mut state,
            0,
            Action::OrderDeathrite { unit_id: second },
            &Interrupts,
        ));
        assert!(!state.has_pending_response());
        assert_eq!(state.available_mana(0), mana - 5);
        assert!(state.unit_index(first).is_none() && state.unit_index(second).is_none());
        let survivor = &state.units[state.unit_index(survives).unwrap()];
        assert_eq!(
            (survivor.sq, survivor.region, survivor.damage),
            (11, Region::Underwater, 3)
        );
        assert_eq!(
            state.units[state.unit_index(waits).unwrap()].region,
            Region::Underwater
        );
        assert_eq!(
            trace
                .iter()
                .filter(|hit| matches!(hit.hook_kind, HookKind::WallOfFire { .. }))
                .count(),
            1
        );
        trace
            .into_iter()
            .map(|hit| (hit.card, hit.controller, hit.hook_kind))
            .collect::<Vec<_>>()
    };
    let [first, replay] = [run(), run()];
    assert_eq!(first, replay);

}

fn cast_two_crossing_walls(state: &mut GameState, registry: &impl ScriptRegistry) -> (u16, u16) {
    state.sites[9] = Some(Site::played(card("Valley"), 0, 9));
    state.players[0].hand.insert(1, card("Wall of Brambles"));
    commit(state, 0, wall(), registry);
    commit(state, 0, wall(), registry);
    (state.auras[0].id, state.auras[1].id)
}

fn wall_trace(trace: &[TraceHit]) -> Vec<CardId> {
    trace
        .iter()
        .filter_map(|hit| {
            matches!(
                hit.hook_kind,
                HookKind::WallOfFire { .. } | HookKind::WallOfBrambles { .. }
            )
            .then_some(hit.card)
        })
        .collect()
}

#[test]
fn stacked_walls_declare_before_damage_and_clones_can_reverse_the_order() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.active_player = 1;
    for (sq, name) in [(6, "Valley"), (4, "Arid Desert")] {
        state.sites[sq] = Some(Site::played(card(name), 1, sq as u8));
    }
    state.players[1]
        .hand
        .extend([card("Wall of Fire"), card("Wall of Brambles")]);
    state.gain_mana(1, 10);
    commit(&mut state, 1, wall(), &registry);
    commit(&mut state, 1, wall(), &registry);
    let (fire, brambles) = (state.auras[0].id, state.auras[1].id);
    state.active_player = 0;
    let walker = summon(&mut state, "Bosk Troll", 0, 6, Region::Surface);
    let slot = state.unit_index(walker).unwrap();
    state.units[slot].power_mod = 3;
    state.units[slot].ward = true;
    let trace = commit(
        &mut state,
        0,
        Action::MoveUnit {
            unit_id: walker,
            dest: surface(11),
        },
        &registry,
    );
    assert!(wall_trace(&trace).is_empty());
    assert_eq!((state.units[slot].sq, state.units[slot].damage), (11, 0));
    assert!(state.units[slot].ward);
    assert_eq!(state.action_player(), 1);
    assert!(expand_actions_with(&state, 0, &registry).is_empty());

    let mut branches = state.clone();
    let offers = [
        Action::OrderWallCrossing { aura_id: fire },
        Action::OrderWallCrossing { aura_id: brambles },
    ];
    assert_eq!(expand_actions_with(&branches, 1, &registry), offers);
    for (player, action) in [
        (0, offers[0]),
        (1, Action::OrderWallCrossing { aura_id: u16::MAX }),
    ] {
        assert!(
            apply_action_with::<false, _>(
                &mut state,
                player,
                action,
                &registry,
                &mut Vec::new()
            )
            .is_err()
        );
        assert_eq!(expand_actions_with(&state, 1, &registry), offers);
    }
    let first = commit(&mut state, 1, offers[0], &registry);
    let second = commit(&mut branches, 1, offers[1], &registry);
    assert_eq!(
        wall_trace(&first),
        [card("Wall of Fire"), card("Wall of Brambles")]
    );
    assert_eq!(
        wall_trace(&second),
        [card("Wall of Brambles"), card("Wall of Fire")]
    );
    assert_eq!(
        (state.units[slot].damage, branches.units[slot].damage),
        (2, 3)
    );
    for branch in [&mut state, &mut branches] {
        assert!(!branch.has_pending_response());
        assert!(!branch.units[slot].ward);
        assert!(
            apply_action_with::<false, _>(branch, 1, offers[0], &registry, &mut Vec::new())
                .is_err()
        );
    }
}

#[test]
fn declaring_stacked_fire_walls_does_not_settle_damage_from_lost_nearby_power() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.players[0].hand.push(card("Wall of Fire"));
    commit(&mut state, 0, wall(), &registry);
    commit(&mut state, 0, wall(), &registry);
    summon(&mut state, "Death Knight", 0, 0, Region::Surface);
    let walker = summon(&mut state, "Barrow Wight", 0, 6, Region::Surface);
    let slot = state.unit_index(walker).unwrap();
    assert_eq!(state.unit_defence(&state.units[slot]), 3);
    state.units[slot].damage = 2;
    let path = Action::MoveUnit {
        unit_id: walker,
        dest: surface(11),
    };
    let trace = commit(&mut state, 0, path, &registry);
    let index = state.unit_index(walker).unwrap();
    assert_eq!(state.unit_defence(&state.units[index]), 2);
    assert_eq!(state.units[index].damage, 2);
    assert!(wall_trace(&trace).is_empty());
    let first_id = state.auras[0].id;
    let trace = commit(
        &mut state,
        0,
        Action::OrderWallCrossing { aura_id: first_id },
        &registry,
    );
    assert_eq!(wall_trace(&trace), [card("Wall of Fire")]);
    assert!(state.unit_index(walker).is_none());
    assert!(!state.has_pending_response());
}

#[test]
fn dodge_roll_keeps_the_spell_while_an_opponent_declares_wall_order() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let attacker = summon(&mut state, "Field Laborers", 0, 6, Region::Surface);
    let dodger = summon(&mut state, "Bosk Troll", 1, 6, Region::Surface);
    state.players[1].hand.push(card("Dodge Roll"));
    for sq in [10, 12] {
        state.sites[sq as usize] = Some(Site::played(card("Stream"), 1, sq));
    }
    let caster_id = state.players[1].avatar_unit_id;
    let (fire, _) = cast_two_crossing_walls(&mut state, &registry);
    commit(
        &mut state,
        0,
        Action::AttackUnit {
            attacker_id: attacker,
            target_id: dodger,
        },
        &registry,
    );
    commit(
        &mut state,
        1,
        Action::CastResponse { source: CastSource::Hand(0), caster_id, target: ResponseTarget::AttackedAlly },
        &registry,
    );
    let trace = commit(
        &mut state,
        1,
        Action::Evade {
            dest: Some(surface(11)),
        },
        &registry,
    );
    assert!(wall_trace(&trace).is_empty());
    assert_eq!(state.action_player(), 0);
    assert!(state.players[1].hand.is_empty() && state.players[1].cemetery.is_empty());
    let trace = commit(
        &mut state,
        0,
        Action::OrderWallCrossing { aura_id: fire },
        &registry,
    );
    assert_eq!(wall_trace(&trace), [card("Wall of Fire")]);
    assert!(state.unit_index(dodger).is_none());
    assert_eq!(
        state.players[1].cemetery.as_slice(),
        &[card("Bosk Troll"), card("Dodge Roll")]
    );
    assert!(!state.has_pending_response());
}

#[test]
fn wave_resumes_after_stacked_wall_order_and_nested_prevention() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let turtle = summon(&mut state, "Tufted Turtles", 1, 6, Region::Surface);
    let slot = state.unit_index(turtle).unwrap();
    state.units[slot].ward = true;
    let push = wave(&mut state);
    let (fire, _) = cast_two_crossing_walls(&mut state, &registry);
    let trace = commit(&mut state, 0, push, &registry);
    assert!(wall_trace(&trace).is_empty());
    assert_eq!(state.action_player(), 0);
    assert_eq!((state.units[slot].sq, state.units[slot].damage), (11, 0));
    assert_eq!(state.terrain_masks().water & bit(16), 0);
    let mut trace = commit(
        &mut state,
        0,
        Action::OrderWallCrossing { aura_id: fire },
        &registry,
    );
    assert_eq!(wall_trace(&trace), [card("Wall of Fire")]);
    assert_eq!(state.action_player(), 1);
    trace.extend(commit(
        &mut state,
        1,
        Action::ChooseDamagePrevention {
            unit_id: turtle,
            effect: DamagePrevention::Ward,
        },
        &registry,
    ));
    assert_eq!(
        wall_trace(&trace),
        [card("Wall of Fire"), card("Wall of Brambles")]
    );
    let unit = &state.units[state.unit_index(turtle).unwrap()];
    assert_eq!((unit.sq, unit.damage, unit.ward), (16, 0, false));
    assert_ne!(state.terrain_masks().water & bit(16), 0);
    assert!(!state.has_pending_response());
}

fn competing_wall_crossings(
    registry: &impl ScriptRegistry,
) -> (GameState, u16, Action, Action) {
    let mut state = realm();
    state.players[0].hand.push(card("Wall of Fire"));
    commit(&mut state, 0, wall(), registry);
    commit(&mut state, 0, wall(), registry);
    let own = Action::OrderWallCrossing {
        aura_id: state.auras[1].id,
    };

    state.active_player = 1;
    state.sites[12] = Some(Site::played(card("Arid Desert"), 1, 12));
    state.sites[11] = Some(Site::played(card("Valley"), 1, 11));
    state.players[1]
        .hand
        .extend([card("Wall of Fire"), card("Wall of Brambles")]);
    state.gain_mana(1, 10);
    let opposite = Action::CastBorderAura {
        hand_idx: 0,
        border: Border {
            square: 11,
            direction: sorcery_engine::grid::CardinalDirection::South,
        },
    };
    commit(&mut state, 1, opposite, registry);
    commit(&mut state, 1, opposite, registry);
    let other = Action::OrderWallCrossing {
        aura_id: state.auras[3].id,
    };

    state.active_player = 0;
    let walker = summon(&mut state, "Bosk Troll", 0, 6, Region::Surface);
    let slot = state.unit_index(walker).unwrap();
    state.units[slot].power_mod = 10;
    state.units[slot].ward = true;
    (state, walker, own, other)
}

#[test]
fn both_wall_controllers_declare_before_nonactive_walls_resolve_first() {
    let registry = StaticScriptRegistry::build();
    let (mut state, walker, own, other) = competing_wall_crossings(&registry);
    let slot = state.unit_index(walker).unwrap();
    let trace = commit(
        &mut state,
        0,
        Action::MoveUnit {
            unit_id: walker,
            dest: surface(11),
        },
        &registry,
    );
    assert!(wall_trace(&trace).is_empty());
    assert_eq!(state.action_player(), 1);
    let trace = commit(&mut state, 1, other, &registry);
    assert!(wall_trace(&trace).is_empty());
    assert!(state.units[slot].ward);
    assert_eq!(state.action_player(), 0);
    let trace = commit(&mut state, 0, own, &registry);
    let walls: Vec<_> = trace
        .iter()
        .filter(|hit| {
            matches!(
                hit.hook_kind,
                HookKind::WallOfFire { .. } | HookKind::WallOfBrambles { .. }
            )
        })
        .map(|hit| (hit.controller, hit.card))
        .collect();
    assert_eq!(
        walls,
        [
            (1, card("Wall of Brambles")),
            (1, card("Wall of Fire")),
            (0, card("Wall of Fire")),
            (0, card("Wall of Fire")),
        ]
    );
    assert_eq!(state.units[slot].damage, 9);
    commit(
        &mut state,
        0,
        Action::ChooseMoveAttack {
            attacker_id: walker,
            target: None,
        },
        &registry,
    );
    assert!(!state.has_pending_response());
}

#[cfg(feature = "ecs-replay")]
#[test]
fn wall_crossing_replay_matches_both_controller_decision_windows() {
    use sorcery_engine::ecs::snapshot::{attempt_for_parity, first_difference};

    let registry = StaticScriptRegistry::build();
    let [first, replay] = [(); 2].map(|()| {
        let (mut state, walker, own, other) = competing_wall_crossings(&registry);
        let move_to = Action::MoveUnit {
            unit_id: walker,
            dest: surface(11),
        };
        let pass_attack = Action::ChooseMoveAttack {
            attacker_id: walker,
            target: None,
        };
        let steps = [(0, move_to), (1, other), (0, own), (0, pass_attack)];
        let attempts = steps
            .into_iter()
            .enumerate()
            .map(|(step, (player, action))| {
                let attempt = attempt_for_parity(&mut state, step, player, action, &registry);
                assert_eq!(attempt["result"]["variant"], "Advanced");
                attempt
            })
            .collect::<Vec<_>>();
        for (step, chooser) in [(0, 1usize), (1, 0)] {
            let attempt = &attempts[step];
            assert_eq!(attempt["boundary"], "waiting");
            assert_eq!(attempt["action_player"], chooser);
            assert_eq!(attempt["offers"][chooser].as_array().unwrap().len(), 2);
            assert!(attempt["offers"][1 - chooser].as_array().unwrap().is_empty());
            let prompt = &attempt["snapshot"]["wall_crossing_order"]["prompt"];
            assert_eq!(prompt["chooser"], chooser);
            assert_eq!(prompt["choices"], attempt["offers"][chooser]);
        }
        assert!(attempts[2]["snapshot"]["wall_crossing_order"].is_null());
        assert_eq!(attempts[3]["boundary"], "action");
        attempts
    });
    for (step, (first, replay)) in first.iter().zip(&replay).enumerate() {
        assert_eq!(first_difference(first, replay), None, "wall crossing at step {step}");
    }
}
