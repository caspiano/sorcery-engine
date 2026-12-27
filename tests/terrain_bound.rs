use sorcery_engine::actions::expand_actions_without_hooks;
use sorcery_engine::cards::card_by_name;
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{Action, DeckSpec, check_state_based, create_game_with_first};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{Artifact, Aura};
use sorcery_engine::state::{GameState, Phase, Site};

fn realm() -> GameState {
    let deck = || DeckSpec {
        collection: Vec::new(),
        avatar: card_by_name("Avatar of Fire").unwrap(),
        spellbook: Vec::new(),
        atlas: Vec::new(),
    };
    let mut state = create_game_with_first([deck(), deck()], 17, 0);
    state.phase = Phase::Main;
    state.turn = 4;
    for sq in 0..20 {
        let name = if sq == 3 { "Stream" } else { "Valley" };
        state.sites[sq] = Some(Site::played(card_by_name(name).unwrap(), 0, sq as u8));
    }
    state
}

#[test]
fn waterbound_minion_on_land_is_disabled_before_it_can_act() {
    let mut state = realm();
    let shark = summon_token_at(&mut state, "Giant Shark", 0, 2, Region::Surface).unwrap();
    let unit = &state.units[state.unit_index(shark).unwrap()];
    assert!(unit.is_disabled());
    assert!(
        !expand_actions_without_hooks(&state, 0).iter().any(|action| {
            matches!(action, Action::MoveUnit { unit_id, .. } if *unit_id == shark)
        })
    );
}

#[test]
fn flooding_updates_waterbound_and_landbound_and_removes_marks() {
    let mut state = realm();
    let shark = summon_token_at(&mut state, "Giant Shark", 0, 2, Region::Surface).unwrap();
    let worm = summon_token_at(&mut state, "Sand Worm", 0, 2, Region::Surface).unwrap();
    let wi = state.unit_index(worm).unwrap();
    state.units[wi].ward = true;
    state.units[wi].stealth = true;
    state.flood_site(2, 0);
    check_state_based(&mut state);
    let shark_unit = &state.units[state.unit_index(shark).unwrap()];
    let worm_unit = &state.units[state.unit_index(worm).unwrap()];
    assert!(!shark_unit.is_disabled());
    assert!(worm_unit.is_disabled());
    assert!(!worm_unit.ward);
    assert!(!worm_unit.stealth);
}

#[test]
fn waterbound_minion_stops_being_disabled_when_its_site_is_flooded() {
    let mut state = realm();
    let shark = summon_token_at(&mut state, "Giant Shark", 0, 2, Region::Surface).unwrap();
    state.turn += 1;
    assert!(state.units[state.unit_index(shark).unwrap()].is_disabled());
    state.flood_site(2, 0);
    let unit = &state.units[state.unit_index(shark).unwrap()];
    assert!(!unit.is_disabled());
    assert!(
        expand_actions_without_hooks(&state, 0).iter().any(|action| {
            matches!(action, Action::MoveUnit { unit_id, .. } if *unit_id == shark)
        })
    );
}

#[test]
fn landbound_minion_reactivates_when_flooding_ends() {
    let mut state = realm();
    let worm = summon_token_at(&mut state, "Sand Worm", 0, 2, Region::Surface).unwrap();
    state.flood_site(2, 0);
    assert!(state.units[state.unit_index(worm).unwrap()].is_disabled());
    state.sites[2].as_mut().unwrap().flooded_at = None;
    check_state_based(&mut state);
    assert!(!state.units[state.unit_index(worm).unwrap()].is_disabled());
}

#[test]
fn silence_removes_the_waterbound_ability() {
    let mut state = realm();
    let shark = summon_token_at(&mut state, "Giant Shark", 0, 2, Region::Surface).unwrap();
    assert!(state.units[state.unit_index(shark).unwrap()].is_disabled());
    let index = state.unit_index(shark).unwrap();
    state.units[index].silenced = true;
    check_state_based(&mut state);
    assert!(!state.units[state.unit_index(shark).unwrap()].is_disabled());
}

#[test]
fn waterbound_minion_becomes_disabled_when_it_moves_onto_land() {
    use sorcery_engine::engine::apply_action_without_hooks;
    use sorcery_engine::grid::Loc;

    let mut state = realm();
    let shark = summon_token_at(&mut state, "Giant Shark", 0, 3, Region::Surface).unwrap();
    state.turn += 1;
    assert!(!state.units[state.unit_index(shark).unwrap()].is_disabled());
    let dest = Loc {
        sq: 4,
        region: Region::Surface,
    };
    let action = Action::MoveUnit {
        unit_id: shark,
        dest,
    };
    assert!(expand_actions_without_hooks(&state, 0).contains(&action));
    apply_action_without_hooks(&mut state, 0, action).unwrap();
    let unit = &state.units[state.unit_index(shark).unwrap()];
    assert_eq!(unit.sq, 4);
    assert!(unit.is_disabled());
}

#[test]
fn burrowed_root_spider_disables_only_minions_directly_above_it() {
    let mut state = realm();
    let ally = summon_token_at(&mut state, "Field Laborers", 0, 2, Region::Surface).unwrap();
    let enemy = summon_token_at(&mut state, "Field Laborers", 1, 2, Region::Surface).unwrap();
    let nearby = summon_token_at(&mut state, "Field Laborers", 0, 1, Region::Surface).unwrap();
    let monks = summon_token_at(&mut state, "Monks of Kobalsa", 0, 2, Region::Surface).unwrap();
    let underground = summon_token_at(&mut state, "Bosk Troll", 0, 2, Region::Underground).unwrap();
    let index = state.unit_index(ally).unwrap();
    state.units[index].ward = true;
    state.units[index].stealth = true;

    let spider = summon_token_at(&mut state, "Root Spider", 0, 2, Region::Underground).unwrap();

    for id in [ally, enemy] {
        assert!(state.units[state.unit_index(id).unwrap()].is_disabled());
    }
    for id in [
        nearby,
        underground,
        spider,
        monks,
        state.players[0].avatar_unit_id,
    ] {
        assert!(!state.units[state.unit_index(id).unwrap()].is_disabled());
    }
    let unit = &state.units[state.unit_index(ally).unwrap()];
    assert!(!unit.stealth && !unit.ward);
    state.turn += 1;
    assert!(
        !expand_actions_without_hooks(&state, 0).iter().any(|action| {
            matches!(action, Action::MoveUnit { unit_id, .. } if *unit_id == ally)
        })
    );
}

#[test]
fn root_spider_disable_moves_with_the_spider_and_clears_on_its_death() {
    use sorcery_engine::effects::deal_damage_to_unit_id;
    use sorcery_engine::engine::apply_action_without_hooks;
    use sorcery_engine::grid::Loc;

    let mut state = realm();
    let first = summon_token_at(&mut state, "Field Laborers", 0, 1, Region::Surface).unwrap();
    let second = summon_token_at(&mut state, "Field Laborers", 0, 2, Region::Surface).unwrap();
    let spider = summon_token_at(&mut state, "Root Spider", 0, 1, Region::Underground).unwrap();
    state.turn += 1;
    apply_action_without_hooks(
        &mut state,
        0,
        Action::MoveUnit {
            unit_id: spider,
            dest: Loc {
                sq: 2,
                region: Region::Underground,
            },
        },
    )
    .unwrap();
    assert!(!state.units[state.unit_index(first).unwrap()].is_disabled());
    assert!(state.units[state.unit_index(second).unwrap()].is_disabled());

    deal_damage_to_unit_id(&mut state, spider, 2);
    check_state_based(&mut state);
    assert!(state.unit_index(spider).is_none());
    assert!(!state.units[state.unit_index(second).unwrap()].is_disabled());
}

#[test]
fn disabling_one_root_spider_keeps_the_other_spiders_effect() {
    let mut state = realm();
    let minion = summon_token_at(&mut state, "Field Laborers", 0, 2, Region::Surface).unwrap();
    let spiders = [0, 1].map(|owner| {
        summon_token_at(&mut state, "Root Spider", owner, 2, Region::Underground).unwrap()
    });
    for (step, spider) in spiders.into_iter().enumerate() {
        let slot = state.unit_index(spider).unwrap();
        state.units[slot].disabled = true;
        check_state_based(&mut state);
        assert_eq!(
            state.units[state.unit_index(minion).unwrap()].is_disabled(),
            step == 0
        );
    }
}

#[test]
fn bearer_power_bonuses_stack_and_follow_the_carrier() {
    let mut state = realm();
    let bearer = summon_token_at(&mut state, "Field Laborers", 0, 2, Region::Surface).unwrap();
    let monks = summon_token_at(&mut state, "Monks of Kobalsa", 0, 2, Region::Surface).unwrap();
    let index = state.unit_index(bearer).unwrap();
    let base = state.unit_attack(&state.units[index]);
    for name in [
        "Sword and Shield",
        "Flaming Sword",
        "Sensu of the Fang",
        "Torshammar Trinket",
    ] {
        let id = state.alloc_id();
        state.artifacts.push(Artifact {
            id,
            card: card_by_name(name).unwrap(),
            owner: 0,
            controller: 0,
            sq: 2,
            region: Region::Surface,
            carried_by: Some(bearer),
            tapped: false,
            facing: 0,
        });
    }
    let power = |state: &GameState| {
        (
            state.unit_attack(&state.units[index]),
            state.unit_defence(&state.units[index]),
        )
    };
    assert_eq!(power(&state), (base + 5, base + 5));
    let aura_id = state.alloc_id();
    state.realm.auras.push(Aura {
        mesmerism: None,
        animation: None,
        copied_from: None,
        id: aura_id,
        card: card_by_name("Acid Rain").unwrap(),
        owner: 1,
        controller: 1,
        sq_mask: 1 << 2,
        entered_turn: state.turn,
        entered_at: 1,
        border: None,
    });
    assert_eq!(power(&state), (base, base));
    state.auras.clear();
    state.artifacts[0].carried_by = Some(monks);
    assert_eq!(power(&state), (base + 3, base + 3));
    assert_eq!(
        state.unit_attack(&state.units[state.unit_index(monks).unwrap()]),
        4
    );
}

#[test]
fn dropping_sword_and_shield_checks_immediately_for_lethal_damage() {
    use sorcery_engine::effects::deal_damage_to_unit_id;
    use sorcery_engine::engine::apply_action_without_hooks;

    let mut state = realm();
    let bearer = summon_token_at(&mut state, "Field Laborers", 0, 2, Region::Surface).unwrap();
    let sword = state.alloc_id();
    state.artifacts.push(Artifact {
        id: sword,
        card: card_by_name("Sword and Shield").unwrap(),
        owner: 0,
        controller: 0,
        sq: 2,
        region: Region::Surface,
        carried_by: Some(bearer),
        tapped: false,
        facing: 0,
    });
    deal_damage_to_unit_id(&mut state, bearer, 2);
    check_state_based(&mut state);
    assert!(state.unit_index(bearer).is_some());

    apply_action_without_hooks(
        &mut state,
        0,
        Action::Drop {
            unit_id: bearer,
            artifact_id: sword,
        },
    )
    .unwrap();

    assert!(state.unit_index(bearer).is_none());
    assert_eq!(state.artifacts[0].carried_by, None);
    assert_eq!(state.players[0].cemetery.len(), 1);
}
