use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{NoopRegistry, summon_token_at};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{CardinalDirection, Region};
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let deck = || DeckSpec {
        avatar: card("Avatar of Earth"),
        atlas: Vec::new(),
        spellbook: Vec::new(),
        collection: Vec::new(),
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
    state
}

fn equip(state: &mut GameState, name: &str, bearer: u16) {
    let unit = state.units[state.unit_index(bearer).unwrap()];
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card(name),
        owner: unit.owner,
        controller: unit.controller,
        sq: unit.sq,
        region: unit.region,
        carried_by: Some(bearer),
        tapped: false,
        facing: 0,
    });
}

fn shoot(unit_id: u16) -> Action {
    Action::ShootRanged {
        unit_id,
        direction: CardinalDirection::East,
    }
}

fn act(state: &mut GameState, player: u8, action: Action) -> Result<(), &'static str> {
    apply_action_with::<false, _>(state, player, action, &NoopRegistry, &mut Vec::new())
}

#[test]
fn fail_not_bow_grants_three_steps_without_a_printed_ranged_ability() {
    for (target_sq, hit) in [(8, true), (9, false)] {
        let mut state = realm();
        let bearer = summon_token_at(&mut state, "Bosk Troll", 0, 5, Region::Surface).unwrap();
        let target =
            summon_token_at(&mut state, "Bosk Troll", 1, target_sq, Region::Surface).unwrap();
        let slot = state.unit_index(target).unwrap();
        state.units[slot].power_mod = 12;
        state.turn += 1;
        let shot = shoot(bearer);
        assert!(!expand_actions_with(&state, 0, &NoopRegistry).contains(&shot));
        assert!(act(&mut state, 0, shot).is_err());
        let id = bearer.try_into().unwrap();
        assert_eq!(sorcery_engine::ecs::query::View::new(&state).ranged_range(id), Some(0));
        equip(&mut state, "Fail-not Bow", bearer);
        assert_eq!(sorcery_engine::ecs::query::View::new(&state).ranged_range(id), Some(3));
        assert!(expand_actions_with(&state, 0, &NoopRegistry).contains(&shot));
        act(&mut state, 0, shot).unwrap();
        let attack = state.unit_attack(&state.units[state.unit_index(bearer).unwrap()]);
        assert_eq!(
            state.units[state.unit_index(target).unwrap()].damage,
            if hit { attack } else { 0 }
        );
    }
}

#[test]
fn vantage_hills_extends_ranged_atop_the_site_and_grants_no_shot_itself() {
    for (region, hit) in [(Region::Surface, true), (Region::Underground, false)] {
        let mut state = realm();
        let bearer = summon_token_at(&mut state, "Cave Trolls", 0, 5, region).unwrap();
        let target = summon_token_at(&mut state, "Cave Trolls", 1, 9, region).unwrap();
        let slot = state.unit_index(target).unwrap();
        state.units[slot].power_mod = 12;
        state.turn += 1;
        state.sites[5] = Some(Site::played(card("Vantage Hills"), 1, 5));
        let shot = shoot(bearer);
        assert!(!expand_actions_with(&state, 0, &NoopRegistry).contains(&shot));
        equip(&mut state, "Fail-not Bow", bearer);
        act(&mut state, 0, shot).unwrap();
        let attack = state.unit_attack(&state.units[state.unit_index(bearer).unwrap()]);
        assert_eq!(
            state.units[state.unit_index(target).unwrap()].damage,
            if hit { attack } else { 0 }
        );
    }
}

#[test]
fn each_occupied_vantage_hills_extends_an_oversized_archers_range() {
    for (hills, target_sq, hit) in [(0, 8, false), (1, 8, true), (1, 9, false), (2, 9, true)] {
        let mut state = realm();
        let giant = summon_token_at(&mut state, "Mountain Giant", 0, 5, Region::Surface).unwrap();
        let victim = summon_token_at(&mut state, "Bosk Troll", 1, target_sq, Region::Surface).unwrap();
        let slot = state.unit_index(victim).unwrap();
        state.units[slot].power_mod = 12;
        state.turn += 1;
        equip(&mut state, "Peacemaker Arbalest", giant);
        // The Giant occupies 5, 6, 10, 11. Neither hill is its anchor or shooting origin.
        for sq in [10, 11].into_iter().take(hills) {
            state.sites[sq as usize] = Some(Site::played(card("Vantage Hills"), 1, sq));
        }
        act(&mut state, 0, shoot(giant)).unwrap();
        act(&mut state, 0, Action::ChooseProjectileOrigin { sq: 6 }).unwrap();
        let damage = state.units[state.unit_index(victim).unwrap()].damage;
        assert_eq!(damage, if hit { 8 } else { 0 }, "hills={hills}, target={target_sq}");
    }
}

#[test]
fn peacemaker_grants_a_shot_to_its_bearer_and_not_to_another_unit() {
    let mut state = realm();
    let bearer = summon_token_at(&mut state, "Bosk Troll", 0, 5, Region::Surface).unwrap();
    let other = summon_token_at(&mut state, "Bosk Troll", 0, 5, Region::Surface).unwrap();
    let target = summon_token_at(&mut state, "Atlas Wanderers", 1, 6, Region::Surface).unwrap();
    let slot = state.unit_index(target).unwrap();
    state.units[slot].power_mod = 12;
    state.turn += 1;
    equip(&mut state, "Peacemaker Arbalest", bearer);
    let actions = expand_actions_with(&state, 0, &NoopRegistry);
    assert!(actions.contains(&shoot(bearer)));
    assert!(!actions.contains(&shoot(other)));
    act(&mut state, 0, shoot(bearer)).unwrap();
    let attack = state.unit_attack(&state.units[state.unit_index(bearer).unwrap()]);
    assert_eq!(
        state.units[state.unit_index(target).unwrap()].damage,
        attack
    );
}

#[test]
fn truesight_crossbow_permits_the_bearer_to_attack_a_stealthed_enemy() {
    let mut state = realm();
    let bearer = summon_token_at(&mut state, "Bosk Troll", 0, 5, Region::Surface).unwrap();
    let target = summon_token_at(&mut state, "Atlas Wanderers", 1, 5, Region::Surface).unwrap();
    let slot = state.unit_index(target).unwrap();
    state.units[slot].stealth = true;
    state.turn += 1;
    let attack = Action::AttackUnit {
        attacker_id: bearer,
        target_id: target,
    };
    assert!(!expand_actions_with(&state, 0, &NoopRegistry).contains(&attack));
    assert!(act(&mut state, 0, attack).is_err());
    equip(&mut state, "Truesight Crossbow", bearer);
    assert!(expand_actions_with(&state, 0, &NoopRegistry).contains(&attack));
    act(&mut state, 0, attack).unwrap();
}

#[test]
fn kite_archer_offers_only_a_legal_step_or_decline_after_its_strike() {
    use sorcery_engine::ecs::observation::observe_for_policy;
    use sorcery_engine::grid::Loc;
    let mut state = realm();
    let archer = summon_token_at(&mut state, "Kite Archer", 0, 5, Region::Surface).unwrap();
    let target = summon_token_at(&mut state, "Atlas Wanderers", 1, 6, Region::Surface).unwrap();
    let target_slot = state.unit_index(target).unwrap();
    state.units[target_slot].ward = true;
    state.turn += 1;
    let decline = Action::ChooseStep { dest: None };
    let step = |sq| Action::ChooseStep {
        dest: Some(Loc {
            sq,
            region: Region::Surface,
        }),
    };
    assert!(act(&mut state, 0, decline).is_err());
    act(&mut state, 0, shoot(archer)).unwrap();
    assert!(!state.units[target_slot].ward);
    assert_eq!(state.units[target_slot].damage, 0);
    let offers = [decline, step(0), step(6), step(10)];
    assert_eq!(expand_actions_with(&state, 0, &NoopRegistry), offers);
    assert!(expand_actions_with(&state, 1, &NoopRegistry).is_empty());
    assert_eq!(
        observe_for_policy(&state, 0u8.try_into().unwrap(), &NoopRegistry).visible_choices,
        offers,
    );
    #[cfg(feature = "ecs-replay")]
    let before = sorcery_engine::ecs::snapshot::capture(&state);
    assert!(act(&mut state, 1, decline).is_err());
    assert!(act(&mut state, 0, step(7)).is_err());
    #[cfg(feature = "ecs-replay")]
    assert_eq!(sorcery_engine::ecs::snapshot::capture(&state), before);

    let mut stay = state.clone();
    act(&mut stay, 0, decline).unwrap();
    assert_eq!(stay.units[stay.unit_index(archer).unwrap()].sq, 5);
    assert!(!stay.has_pending_response());

    act(&mut state, 0, step(10)).unwrap();
    let archer = &state.units[state.unit_index(archer).unwrap()];
    assert_eq!(archer.sq, 10);
    assert!(archer.tapped);
    assert!(!state.has_pending_response());
    assert!(act(&mut state, 0, step(0)).is_err());
}

#[test]
fn kite_archer_skips_the_step_on_a_miss_or_when_it_lacks_the_ability() {
    let mut miss = realm();
    let archer = summon_token_at(&mut miss, "Kite Archer", 0, 5, Region::Surface).unwrap();
    summon_token_at(&mut miss, "Atlas Wanderers", 1, 7, Region::Surface).unwrap();
    miss.turn += 1;
    act(&mut miss, 0, shoot(archer)).unwrap();
    assert!(!miss.has_pending_response());

    let mut hit = realm();
    let archer = summon_token_at(&mut hit, "Kite Archer", 0, 5, Region::Surface).unwrap();
    let target = summon_token_at(&mut hit, "Atlas Wanderers", 1, 6, Region::Surface).unwrap();
    let shooter_slot = hit.unit_index(archer).unwrap();
    hit.units[shooter_slot].silenced = true;
    equip(&mut hit, "Fail-not Bow", archer);
    hit.turn += 1;
    act(&mut hit, 0, shoot(archer)).unwrap();
    assert!(hit.units[hit.unit_index(target).unwrap()].damage > 0);
    assert!(!hit.has_pending_response());

    let mut no_step = realm();
    no_step.sites.fill(None);
    no_step.sites[5] = Some(Site::played(card("Valley"), 0, 5));
    let archer = summon_token_at(&mut no_step, "Kite Archer", 0, 5, Region::Surface).unwrap();
    let target =
        summon_token_at(&mut no_step, "Atlas Wanderers", 1, 5, Region::Surface).unwrap();
    no_step.turn += 1;
    act(&mut no_step, 0, shoot(archer)).unwrap();
    assert!(no_step.units[no_step.unit_index(target).unwrap()].damage > 0);
    assert!(!no_step.has_pending_response());
}

#[test]
fn kite_archer_waits_for_nested_deathrites_before_its_one_step() {
    use sorcery_engine::effects::{EffectCtx, HookFn, ScriptRegistry, deal_damage_simultaneously};
    use sorcery_engine::grid::Loc;
    struct NestedDeaths;
    impl ScriptRegistry for NestedDeaths {
        fn deathrite(&self, source: CardId) -> Option<HookFn> {
            fn kill_wizards(state: &mut GameState, _: &EffectCtx) {
                let ids: Vec<_> = state
                    .units
                    .iter()
                    .filter(|unit| unit.card == card("Apprentice Wizard"))
                    .map(|unit| unit.id)
                    .collect();
                deal_damage_simultaneously(state, &ids, 3);
            }
            fn noop(_: &mut GameState, _: &EffectCtx) {}
            match source.def().name {
                "Field Laborers" => Some(kill_wizards),
                "Apprentice Wizard" => Some(noop),
                _ => None,
            }
        }
    }

    let mut state = realm();
    let archer = summon_token_at(&mut state, "Kite Archer", 0, 5, Region::Surface).unwrap();
    let target = summon_token_at(&mut state, "Field Laborers", 1, 6, Region::Surface).unwrap();
    let wizards = [7, 8].map(|sq| {
        summon_token_at(&mut state, "Apprentice Wizard", 1, sq, Region::Surface).unwrap()
    });
    state.turn += 1;
    let at = |state: &GameState| state.units[state.unit_index(archer).unwrap()].sq;
    let attempt = |state: &mut GameState, player, action| {
        apply_action_with::<true, _>(state, player, action, &NestedDeaths, &mut Vec::new())
    };
    attempt(&mut state, 0, shoot(archer)).unwrap();
    assert_eq!(at(&state), 5);
    let order = |unit_id| Action::OrderDeathrite { unit_id };
    let step = Action::ChooseStep {
        dest: Some(Loc {
            sq: 10,
            region: Region::Surface,
        }),
    };
    assert_eq!(
        expand_actions_with(&state, 1, &NestedDeaths),
        wizards.map(order)
    );
    assert!(attempt(&mut state, 0, step).is_err());
    attempt(&mut state, 1, order(wizards[0])).unwrap();
    assert!(state.unit_index(target).is_none());
    assert!(wizards.into_iter().all(|id| state.unit_index(id).is_none()));
    assert_eq!(at(&state), 5);
    assert!(expand_actions_with(&state, 0, &NestedDeaths).contains(&step));
    attempt(&mut state, 0, step).unwrap();
    assert_eq!(at(&state), 10);
    assert!(!state.has_pending_response());
}
