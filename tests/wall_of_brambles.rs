use sorcery_engine::engine::{CastSource, CastTarget, MovementTarget};
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, Keywords, card_by_name};
use sorcery_engine::effects::{
    EffectCtx, HookFn, HookKind, NoopRegistry, ScriptRegistry, TraceHit, summon_token_at,
};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{Border, CardinalDirection, Loc, Region, bit};
use sorcery_engine::state::{GameFormat, GameState, Phase, PlayerId, Site};

const LOWER: u8 = 6;
const UPPER: u8 = 11;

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
        *site = Some(Site::played(card("Valley"), 0, sq as u8));
    }
    state.sites[3] = Some(Site::played(card("Spire"), 1, 3));
    state.sites[4] = Some(Site::played(card("Arid Desert"), 0, 4));
    state.sites[12] = Some(Site::played(card("Valley"), 1, 12));
    state.gain_mana(0, 10);
    state.gain_mana(1, 10);
    state
}

fn lower_border() -> Border {
    Border {
        square: LOWER,
        direction: CardinalDirection::North,
    }
}

fn cast_wall(border: Border) -> Action {
    Action::CastBorderAura {
        hand_idx: 0,
        border,
    }
}

fn unit(state: &mut GameState, name: &str, player: PlayerId, sq: u8, region: Region) -> u16 {
    let id = summon_token_at(state, name, player, sq, region).unwrap();
    let slot = state.unit_index(id).unwrap();
    state.units[slot].entered_turn = 1;
    id
}

fn move_to(unit_id: u16, sq: u8, region: Region) -> Action {
    Action::MoveUnit {
        unit_id,
        dest: Loc { sq, region },
    }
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
    let mut trace = vec![];
    apply_action_with::<true, _>(state, player, action, registry, &mut trace).unwrap();
    trace
}

#[test]
fn brambles_damage_only_enemy_ground_steps_through_the_border() {
    let mut state = realm();
    state.players[0].hand.push(card("Wall of Brambles"));
    let wrong = cast_wall(Border {
        square: 12,
        direction: CardinalDirection::South,
    });
    assert!(!expand_actions_with(&state, 0, &NoopRegistry).contains(&wrong));
    assert!(
        apply_action_with::<false, _>(&mut state.clone(), 0, wrong, &NoopRegistry, &mut vec![])
            .is_err()
    );
    commit(&mut state, 0, cast_wall(lower_border()), &NoopRegistry);
    assert_eq!(state.auras[0].sq_mask, bit(LOWER) | bit(UPPER));

    let ally = unit(&mut state, "Beast of Burden", 0, LOWER, Region::Surface);
    commit(
        &mut state,
        0,
        move_to(ally, UPPER, Region::Surface),
        &NoopRegistry,
    );
    assert_eq!(state.units[state.unit_index(ally).unwrap()].damage, 0);

    state.active_player = 1;
    for (name, from, to, region, airborne, damage) in [
        ("Albespine Pikemen", LOWER, UPPER, Region::Surface, false, 2),
        ("Albespine Pikemen", UPPER, LOWER, Region::Surface, false, 2),
        ("Albespine Pikemen", LOWER, UPPER, Region::Surface, true, 0),
        ("Cave Trolls", LOWER, UPPER, Region::Underground, false, 0),
    ] {
        let mut branch = state.clone();
        let id = unit(&mut branch, name, 1, from, region);
        let index = branch.unit_index(id).unwrap();
        if airborne {
            branch.units[index].temp_keywords.0 |= Keywords::AIRBORNE;
        }
        let trace = commit(&mut branch, 1, move_to(id, to, region), &NoopRegistry);
        assert_eq!(branch.units[index].damage, damage);
        assert_eq!(
            trace
                .iter()
                .any(|event| matches!(event.hook_kind, HookKind::WallOfBrambles { .. })),
            damage != 0
        );
    }

    let walker = unit(&mut state, "Albespine Pikemen", 1, LOWER, Region::Surface);
    state.players[1].hand.push(card("Blink"));
    let caster_id = state.players[1].avatar_unit_id;
    commit(
        &mut state,
        1,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: None,
            target_unit: None,
        },
        &NoopRegistry,
    );
    let trace = commit(
        &mut state,
        1,
        Action::Teleport {
            unit_id: walker,
            dest: Loc {
                sq: UPPER,
                region: Region::Surface,
            },
        },
        &NoopRegistry,
    );
    assert_eq!(state.units[state.unit_index(walker).unwrap()].damage, 0);
    assert!(
        !trace
            .iter()
            .any(|hit| matches!(hit.hook_kind, HookKind::WallOfBrambles { .. }))
    );
}

struct Deathrites;

impl ScriptRegistry for Deathrites {
    fn deathrite(&self, source: CardId) -> Option<HookFn> {
        fn death(_: &mut GameState, _: &EffectCtx) {}
        matches!(source.def().name, "Field Laborers" | "Foot Soldier").then_some(death)
    }
}

#[test]
fn brambles_settle_forced_crossing_deaths_before_the_next_wave_push() {
    let [first, replay] = [(); 2].map(|()| {
        let mut state = realm();
        state.sites[LOWER as usize] = Some(Site::played(card("Stream"), 0, LOWER));
        state.players[0]
            .hand
            .extend([card("Wall of Brambles"), card("Wave of Eviction")]);
        commit(&mut state, 0, cast_wall(lower_border()), &Deathrites);
        let first = unit(&mut state, "Field Laborers", 1, LOWER, Region::Surface);
        let second = unit(&mut state, "Foot Soldier", 1, LOWER, Region::Surface);
        let survivor = unit(&mut state, "Albespine Pikemen", 1, LOWER, Region::Surface);
        let flier = unit(&mut state, "Plumed Pegasus", 1, LOWER, Region::Surface);
        let caster_id = state.players[0].avatar_unit_id;
        let mut trace = commit(
            &mut state,
            0,
            Action::CastSpell {
                source: CastSource::Hand(0),
                caster_id,
                target: CastTarget::Movement(MovementTarget::Line { origin: LOWER, direction: CardinalDirection::North }),
            },
            &Deathrites,
        );
        assert!(state.has_pending_response());
        assert_eq!(state.units[state.unit_index(survivor).unwrap()].sq, UPPER);
        assert_eq!(state.units[state.unit_index(flier).unwrap()].damage, 0);
        assert_eq!(state.terrain_masks().water & bit(16), 0);
        trace.extend(commit(
            &mut state,
            1,
            Action::OrderDeathrite { unit_id: second },
            &Deathrites,
        ));
        assert!(!state.has_pending_response());
        assert!(state.unit_index(first).is_none() && state.unit_index(second).is_none());
        let survivor = &state.units[state.unit_index(survivor).unwrap()];
        assert_eq!((survivor.sq, survivor.damage), (16, 2));
        let flier = &state.units[state.unit_index(flier).unwrap()];
        assert_eq!((flier.sq, flier.damage), (16, 0));
        assert_eq!(
            trace
                .iter()
                .filter(|event| matches!(event.hook_kind, HookKind::WallOfBrambles { .. }))
                .count(),
            1
        );
        trace
            .into_iter()
            .map(|hit| (hit.card, hit.controller, hit.hook_kind))
            .collect::<Vec<_>>()
    });
    assert_eq!(first, replay);

}

#[test]
fn opposing_wall_triggers_resolve_before_the_active_players_wall() {
    let mut state = realm();
    state.sites[UPPER as usize] = Some(Site::played(card("Valley"), 1, UPPER));
    state.players[0].hand.push(card("Wall of Fire"));
    commit(&mut state, 0, cast_wall(lower_border()), &NoopRegistry);
    state.players[1].hand.push(card("Wall of Brambles"));
    state.active_player = 1;
    let upper_border = Border {
        square: UPPER,
        direction: CardinalDirection::South,
    };
    commit(&mut state, 1, cast_wall(upper_border), &NoopRegistry);

    state.active_player = 0;
    let walker = unit(&mut state, "Albespine Pikemen", 0, LOWER, Region::Surface);
    let index = state.unit_index(walker).unwrap();
    state.units[index].power_mod = 3;
    state.units[index].ward = true;
    let trace = commit(
        &mut state,
        0,
        move_to(walker, UPPER, Region::Surface),
        &NoopRegistry,
    );
    assert!(!state.units[index].ward);
    assert_eq!(state.units[index].damage, 3);
    let walls = trace
        .iter()
        .filter(|hit| {
            matches!(
                hit.hook_kind,
                HookKind::WallOfBrambles { .. } | HookKind::WallOfFire { .. }
            )
        })
        .map(|hit| hit.card)
        .collect::<Vec<_>>();
    assert_eq!(walls, [card("Wall of Brambles"), card("Wall of Fire")]);
}
