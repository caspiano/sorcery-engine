use sorcery_engine::engine::PreventionKind;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::observation::observe_for_policy;
use sorcery_engine::effects::{NoopRegistry, summon_token_at};
use sorcery_engine::engine::{
    Action, CardinalDirection, CastSource, CastTarget, DamagePrevention, DeckSpec, apply_action_without_hooks,
    create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm(target: &str) -> (GameState, u16) {
    let deck = || DeckSpec {
        avatar: card("Avatar of Air"),
        spellbook: vec![],
        atlas: vec![],
        collection: vec![],
    };
    let mut state = create_game_in_format(
        [deck(), deck()],
        1,
        0,
        GameFormat::Constructed,
    );
    state.phase = Phase::Main;
    state.turn = 5;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Bonfire"), 0, sq as u8));
    }
    let victim = summon_token_at(&mut state, target, 1, 7, Region::Surface).unwrap();
    let slot = state.unit_index(victim).unwrap();
    state.units[slot].ward = true;
    state.players[0]
        .hand
        .extend([card("Ghostfire"), card("Ghostfire")]);
    (state, victim)
}

fn shoot(state: &mut GameState) {
    let caster_id = state.players[0].avatar_unit_id;
    apply_action_without_hooks(
        state,
        0,
        Action::CastSpell {
            source: CastSource::Hand(0),
            caster_id,
            target: CastTarget::Magic {
                target_sq: None,
                target_unit: None,
            },
        },
    )
    .unwrap();
    apply_action_without_hooks(
        state,
        0,
        Action::ChooseDirection {
            direction: CardinalDirection::North,
        },
    )
    .unwrap();
}

fn prevent(unit_id: u16, effect: DamagePrevention) -> Action {
    Action::ChooseDamagePrevention { unit_id, effect }
}

#[test]
fn the_receivers_controller_chooses_ward_or_turtles_and_the_other_shield_remains() {
    use DamagePrevention::{Spend, Ward};
    let (mut state, victim) = realm("Tufted Turtles");
    shoot(&mut state);
    assert_eq!(state.action_player(), 1);
    let expected = [Spend(PreventionKind::Printed), Ward].map(|effect| prevent(victim, effect));
    assert_eq!(expand_actions_with(&state, 1, &NoopRegistry), expected);
    assert!(expand_actions_with(&state, 0, &NoopRegistry).is_empty());
    assert!(apply_action_without_hooks(&mut state, 0, expected[1]).is_err());
    assert!(apply_action_without_hooks(&mut state, 1, prevent(victim, Spend(PreventionKind::Bearer))).is_err());
    assert!(state.players[0].cemetery.is_empty());
    let observation = observe_for_policy(&state, 1u8.try_into().unwrap(), &NoopRegistry);
    assert_eq!(observation.visible_choices, expected);
    assert_eq!(observation.projectile.unwrap().damage_target, Some(victim));
    let index = state.unit_index(victim).unwrap();
    for (choice, keeps_ward) in [(expected[0], true), (expected[1], false)] {
        let mut branch = state.clone();
        apply_action_without_hooks(&mut branch, 1, choice).unwrap();
        assert_eq!(branch.units[index].ward, keeps_ward);
        assert_eq!(branch.units[index].damage, 0);
        assert_eq!(branch.players[0].cemetery.as_slice(), &[card("Ghostfire")]);
        assert!(apply_action_without_hooks(&mut branch, 1, choice).is_err());
        shoot(&mut branch);
        assert!(!branch.has_pending_response());
        assert!(!branch.units[index].ward);
        assert_eq!(branch.units[index].damage, 0);
        assert_eq!(
            branch.players[0].cemetery.as_slice(),
            &[card("Ghostfire"); 2]
        );
    }
}

#[test]
fn single_projectile_damage_offers_plate_or_ward_to_the_bearers_controller() {
    use DamagePrevention::{Spend, Ward};
    let (mut state, victim) = realm("Paladins of Bazia");
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card("Plate of the Whale"),
        sq: 7,
        region: Region::Surface,
        owner: 0,
        controller: 0,
        carried_by: Some(victim),
        tapped: false,
        facing: 0,
    });
    let mut equal = state.clone();
    let slot = equal.unit_index(victim).unwrap();
    let delta = 3 - equal.unit_power(&equal.units[slot]);
    equal.units[slot].power_mod += i8::try_from(delta).unwrap();
    assert_eq!(equal.unit_power(&equal.units[slot]), 3);
    shoot(&mut equal);
    assert!(!equal.units[slot].ward);
    equal.units[slot].power_mod += 1;
    shoot(&mut equal);
    assert_eq!(equal.units[slot].damage, 0);

    shoot(&mut state);
    assert_eq!(state.action_player(), 1);
    let expected = [Spend(PreventionKind::Bearer), Ward].map(|effect| prevent(victim, effect));
    assert_eq!(expand_actions_with(&state, 1, &NoopRegistry), expected);
    let index = state.unit_index(victim).unwrap();
    apply_action_without_hooks(&mut state, 1, expected[1]).unwrap();
    assert!(!state.units[index].ward);
    shoot(&mut state);
    assert_eq!(state.units[index].damage, 0);
}

#[test]
fn heat_ray_orders_both_players_prevention_then_applies_both_death_blows_together() {
    use DamagePrevention::{Spend, Ward};
    let (mut state, ally) = realm("Tufted Turtles");
    let ally_slot = state.unit_index(ally).unwrap();
    state.units[ally_slot].controller = 0;
    let enemy = summon_token_at(&mut state, "Tufted Turtles", 1, 6, Region::Surface).unwrap();
    let enemy_slot = state.unit_index(enemy).unwrap();
    state.units[enemy_slot].ward = true;

    state.sites[5] = Some(Site::played(card("River of Flame"), 0, 5));
    state.players[0].hand.clear();
    state.players[0].hand.push(card("Heat Ray"));
    for player in [0, 1] {
        let avatar = state.players[player].avatar_unit_id;
        let index = state.unit_index(avatar).unwrap();
        state.units[index].sq = 8 + player as u8;
        state.units[index].deaths_door = true;
        state.units[index].door_turn = state.turn - 1;
        state.units[index].life = 0;
    }

    apply_action_without_hooks(
        &mut state,
        0,
        Action::CastSiteMagic {
            hand_idx: 0,
            sq: 5,
            region: Region::Surface,
            target_sq: None,
        },
    )
    .unwrap();
    apply_action_without_hooks(
        &mut state,
        0,
        Action::ChooseDirection {
            direction: CardinalDirection::East,
        },
    )
    .unwrap();

    let ally_choices = [Spend(PreventionKind::Printed), Ward].map(|effect| prevent(ally, effect));
    let enemy_choices = [Spend(PreventionKind::Printed), Ward].map(|effect| prevent(enemy, effect));
    assert_eq!(state.action_player(), 0);
    assert_eq!(expand_actions_with(&state, 0, &NoopRegistry), ally_choices);
    assert!(expand_actions_with(&state, 1, &NoopRegistry).is_empty());
    assert!(apply_action_without_hooks(&mut state, 1, enemy_choices[0]).is_err());
    assert_eq!(state.phase, Phase::Main);
    assert!(state.players[0].cemetery.is_empty());

    apply_action_without_hooks(&mut state, 0, ally_choices[1]).unwrap();
    assert!(!state.units[ally_slot].ward);
    assert!(state.units[enemy_slot].ward);
    assert_eq!(state.action_player(), 1);
    assert_eq!(expand_actions_with(&state, 1, &NoopRegistry), enemy_choices);
    assert_eq!(state.phase, Phase::Main);
    assert!(state.players[0].cemetery.is_empty());

    apply_action_without_hooks(&mut state, 1, enemy_choices[0]).unwrap();
    assert_eq!(state.phase, Phase::Over);
    assert_eq!(state.winner, None);
    assert!(state.units[enemy_slot].ward);
    assert_eq!(state.units[enemy_slot].damage, 0);
    assert_eq!(state.units[ally_slot].damage, 0);
    assert_eq!(state.players[0].cemetery.as_slice(), &[card("Heat Ray")]);
    assert!(!state.has_pending_response());
}

#[test]
fn ranged_prevention_retains_lethal_and_spends_the_lance_after_the_receivers_choice() {
    use DamagePrevention::{Spend, Ward};
    use sorcery_engine::state::Mutation;

    let (mut state, victim) = realm("Tufted Turtles");
    let shooter = summon_token_at(&mut state, "Blue Knight", 0, 2, Region::Surface).unwrap();
    let shooter_slot = state.unit_index(shooter).unwrap();
    state.units[shooter_slot].mutation = Some(Mutation::Lethal);
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card("Truesight Crossbow"),
        sq: 2,
        region: Region::Surface,
        owner: 0,
        controller: 0,
        carried_by: Some(shooter),
        tapped: false,
        facing: 0,
    });
    let lance = card("Lance");
    let strike = Action::ShootRanged {
        unit_id: shooter,
        direction: CardinalDirection::North,
    };
    state.turn += 1;
    let index = state.unit_index(victim).unwrap();
    let attack = state.unit_attack(&state.units[shooter_slot]);
    let mut unshielded = state.clone();
    let stronger =
        summon_token_at(&mut unshielded, "Atlas Wanderers", 1, 2, Region::Surface).unwrap();
    let stronger_slot = unshielded.unit_index(stronger).unwrap();
    assert!(unshielded.unit_defence(&unshielded.units[stronger_slot]) > attack + 1);
    apply_action_without_hooks(&mut unshielded, 0, strike).unwrap();
    assert!(unshielded.unit_index(stronger).is_none());

    apply_action_without_hooks(&mut state, 0, strike).unwrap();
    assert_eq!(state.action_player(), 1);
    let expected = [Spend(PreventionKind::Printed), Ward].map(|effect| prevent(victim, effect));
    assert_eq!(expand_actions_with(&state, 1, &NoopRegistry), expected);
    assert!(expand_actions_with(&state, 0, &NoopRegistry).is_empty());
    assert!(
        state
            .artifacts
            .iter()
            .any(|artifact| artifact.card == lance)
    );
    assert_eq!(state.units[shooter_slot].damage, 0);
    assert_eq!(state.units[index].damage, 0);
    for (choice, retains_ward) in [(expected[0], true), (expected[1], false)] {
        let mut branch = state.clone();
        apply_action_without_hooks(&mut branch, 1, choice).unwrap();
        assert_eq!(branch.units[index].ward, retains_ward);
        assert_eq!(branch.units[index].damage, 0);
        assert!(
            !branch
                .artifacts
                .iter()
                .any(|artifact| artifact.card == lance)
        );
        assert!(branch.units[shooter_slot].tapped);
        assert_eq!(branch.units[shooter_slot].damage, 0);
        assert!(!branch.has_pending_response());
    }
}

#[test]
fn kite_archer_returns_to_the_shooters_step_only_after_ranged_prevention() {
    let (mut state, victim) = realm("Tufted Turtles");
    let shooter = summon_token_at(&mut state, "Kite Archer", 0, 2, Region::Surface).unwrap();
    state.turn += 1;
    let decline = Action::ChooseStep { dest: None };
    apply_action_without_hooks(
        &mut state,
        0,
        Action::ShootRanged {
            unit_id: shooter,
            direction: CardinalDirection::North,
        },
    )
    .unwrap();
    assert_eq!(state.action_player(), 1);
    assert!(apply_action_without_hooks(&mut state, 0, decline).is_err());
    apply_action_without_hooks(
        &mut state,
        1,
        prevent(victim, DamagePrevention::Spend(PreventionKind::Printed)),
    )
    .unwrap();
    assert_eq!(state.action_player(), 0);
    assert!(expand_actions_with(&state, 0, &NoopRegistry).contains(&decline));
    assert!(state.units[state.unit_index(victim).unwrap()].ward);
    apply_action_without_hooks(
        &mut state,
        0,
        Action::ChooseStep {
            dest: Some(Loc {
                sq: 3,
                region: Region::Surface,
            }),
        },
    )
    .unwrap();
    assert_eq!(state.units[state.unit_index(shooter).unwrap()].sq, 3);
    assert!(!state.has_pending_response());
}

fn join_fight(state: &mut GameState, attacker: u16, target: u16, defender: u16) {
    state.turn += 1;
    apply_action_without_hooks(
        state,
        0,
        Action::AttackUnit {
            attacker_id: attacker,
            target_id: target,
        },
    )
    .unwrap();
    let units = 1 << state.unit_index(defender).unwrap();
    apply_action_without_hooks(state, 1, Action::Defend { units }).unwrap();
    apply_action_without_hooks(state, 1, Action::StayInFight { stay: true }).unwrap();
}

#[test]
fn allocated_fight_damage_waits_for_both_players_prevention_before_settlement() {
    use DamagePrevention::{Spend, Ward};
    let (mut state, target) = realm("Tufted Turtles");
    let attacker =
        summon_token_at(&mut state, "Tufted Turtles", 0, 7, Region::Surface).unwrap();
    let attacker_slot = state.unit_index(attacker).unwrap();
    state.units[attacker_slot].ward = true;
    let defender = summon_token_at(&mut state, "Foot Soldier", 1, 7, Region::Surface).unwrap();
    join_fight(&mut state, attacker, target, defender);

    let assign = Action::AllocateDamage {
        target_id: defender,
        amount: 1,
    };
    assert!(expand_actions_with(&state, 0, &NoopRegistry).contains(&assign));
    apply_action_without_hooks(&mut state, 0, assign).unwrap();
    let active_choices = [Spend(PreventionKind::Printed), Ward].map(|effect| prevent(attacker, effect));
    let opposing_choices = [Spend(PreventionKind::Printed), Ward].map(|effect| prevent(target, effect));
    assert_eq!(
        expand_actions_with(&state, 0, &NoopRegistry),
        active_choices
    );
    assert!(expand_actions_with(&state, 1, &NoopRegistry).is_empty());
    assert!(apply_action_without_hooks(&mut state, 1, opposing_choices[0]).is_err());
    assert!(state.unit_index(defender).is_some());

    apply_action_without_hooks(&mut state, 0, active_choices[1]).unwrap();
    assert!(!state.units[attacker_slot].ward);
    assert_eq!(state.units[attacker_slot].damage, 0);
    assert_eq!(
        expand_actions_with(&state, 1, &NoopRegistry),
        opposing_choices
    );
    let pending = observe_for_policy(&state, 1u8.try_into().unwrap(), &NoopRegistry);
    assert_eq!(pending.visible_choices, opposing_choices);
    assert!(state.unit_index(defender).is_some());
    assert!(!pending.units.iter().any(|unit| unit.damage != 0));
    apply_action_without_hooks(&mut state, 1, opposing_choices[0]).unwrap();
    assert!(state.unit_index(defender).is_none());
    assert!(state.units[state.unit_index(target).unwrap()].ward);
    assert_eq!(state.units[state.unit_index(target).unwrap()].damage, 0);
    assert_eq!(state.units[state.unit_index(attacker).unwrap()].damage, 0);
    assert!(!state.has_pending_response());
}

#[test]
fn first_strike_prevention_finishes_lance_then_returns_to_normal_lethal_allocation() {
    use DamagePrevention::{Spend, Ward};
    use sorcery_engine::state::Mutation;

    let (mut state, target) = realm("Blue Knight");
    let target_slot = state.unit_index(target).unwrap();
    state.units[target_slot].ward = false;
    let defender = summon_token_at(&mut state, "Foot Soldier", 1, 7, Region::Surface).unwrap();
    let attacker =
        summon_token_at(&mut state, "Tufted Turtles", 0, 7, Region::Surface).unwrap();
    let attacker_slot = state.unit_index(attacker).unwrap();
    state.units[attacker_slot].ward = true;
    state.units[attacker_slot].mutation = Some(Mutation::Lethal);
    join_fight(&mut state, attacker, target, defender);

    let first_choices = [Spend(PreventionKind::Printed), Ward].map(|effect| prevent(attacker, effect));
    assert_eq!(expand_actions_with(&state, 0, &NoopRegistry), first_choices);
    assert!(
        state
            .artifacts
            .iter()
            .any(|artifact| artifact.card == card("Lance"))
    );
    let assign = Action::AllocateDamage {
        target_id: target,
        amount: 1,
    };
    assert!(apply_action_without_hooks(&mut state, 0, assign).is_err());
    apply_action_without_hooks(&mut state, 0, first_choices[1]).unwrap();
    assert!(
        !state
            .artifacts
            .iter()
            .any(|artifact| artifact.card == card("Lance"))
    );
    assert!(expand_actions_with(&state, 0, &NoopRegistry).contains(&assign));
    apply_action_without_hooks(&mut state, 0, assign).unwrap();
    assert!(state.unit_index(target).is_none());
    assert!(state.unit_index(defender).is_none());
    let survivor = &state.units[state.unit_index(attacker).unwrap()];
    assert_eq!(survivor.damage, 0);
    assert!(!survivor.ward);
    assert!(!state.has_pending_response());
}

fn arc_lightning(state: &GameState, target: u16) -> Action {
    Action::CastMagic {
        hand_idx: 0,
        caster_id: state.players[0].avatar_unit_id,
        target_sq: Some(state.units[state.unit_index(target).unwrap()].sq),
        target_unit: Some(target),
    }
}

fn arc_realm() -> (GameState, u16) {
    let (mut state, target) = realm("Tufted Turtles");
    for site in state.sites.iter_mut().flatten() {
        site.card = card("Spire");
    }
    state.players[0].hand.clear();
    state.players[0].hand.push(card("Arc Lightning"));
    (state, target)
}

#[test]
fn stale_spell_prevention_preserves_the_held_spell_and_surviving_reply() {
    let (mut state, target) = arc_realm();
    let slot = state.unit_index(target).unwrap();
    state.units[slot].controller = 0;
    let cast = arc_lightning(&state, target);
    apply_action_without_hooks(&mut state, 0, cast).unwrap();
    let ward = prevent(target, DamagePrevention::Ward);
    let shell = prevent(target, DamagePrevention::Spend(PreventionKind::Printed));
    assert_eq!(expand_actions_with(&state, 0, &NoopRegistry), [shell, ward]);
    state.units[slot].ward = false;
    let before = format!("{state:?}");
    assert_eq!(expand_actions_with(&state, 0, &NoopRegistry), [shell]);
    assert!(apply_action_without_hooks(&mut state, 0, ward).is_err());
    assert_eq!(format!("{state:?}"), before);
    apply_action_without_hooks(&mut state, 0, shell).unwrap();
    assert_eq!(state.players[0].cemetery.as_slice(), &[card("Arc Lightning")]);
    assert_eq!(state.units[slot].damage, 0);
}

#[test]
fn arc_lightning_holds_its_spell_for_allied_prevention_but_enemy_ward_stops_targeting() {
    use DamagePrevention::{Spend, Ward};
    let (mut enemy, target) = arc_realm();
    let spell = card("Arc Lightning");
    let target_slot = enemy.unit_index(target).unwrap();
    let cast = arc_lightning(&enemy, target);
    let mut friendly = enemy.clone();
    friendly.units[target_slot].controller = 0;
    apply_action_without_hooks(&mut friendly, 0, cast).unwrap();

    let offered = [Spend(PreventionKind::Printed), Ward].map(|effect| prevent(target, effect));
    assert!(friendly.players[0].hand.is_empty());
    assert!(!friendly.players[0].cemetery.contains(&spell));
    assert_eq!(friendly.pending_spell_damage_source(), Some(spell));
    assert_eq!(expand_actions_with(&friendly, 0, &NoopRegistry), offered);
    assert!(expand_actions_with(&friendly, 1, &NoopRegistry).is_empty());
    assert!(apply_action_without_hooks(&mut friendly, 1, offered[0]).is_err());
    assert_eq!(friendly.units[target_slot].damage, 0);
    for (choice, retains_ward) in [(offered[0], true), (offered[1], false)] {
        let mut branch = friendly.clone();
        apply_action_without_hooks(&mut branch, 0, choice).unwrap();
        assert_eq!(branch.units[target_slot].ward, retains_ward);
        assert_eq!(branch.units[target_slot].damage, 0);
        assert_eq!(branch.players[0].cemetery.as_slice(), &[spell]);
        assert!(apply_action_without_hooks(&mut branch, 0, choice).is_err());
        assert!(!branch.has_pending_response());
    }

    apply_action_without_hooks(&mut enemy, 0, cast).unwrap();
    assert!(!enemy.has_pending_response());
    assert!(!enemy.units[target_slot].ward);
    assert_eq!(enemy.units[target_slot].damage, 0);
    assert_eq!(enemy.players[0].cemetery.as_slice(), &[spell]);
    enemy.players[0].hand.push(spell);
    apply_action_without_hooks(&mut enemy, 0, cast).unwrap();
    assert_eq!(
        enemy.units[target_slot].damage, 0,
        "Turtles was still available"
    );
    enemy.players[0].hand.push(spell);
    apply_action_without_hooks(&mut enemy, 0, cast).unwrap();
    assert!(enemy.unit_index(target).is_none());
}

#[test]
fn arc_lightnings_program_finalizes_after_nested_deathrites_even_on_deckout() {
    use sorcery_engine::effects::{EffectCtx, HookFn, ScriptRegistry, deal_damage_to_unit_id};
    use sorcery_engine::engine::{apply_action_with, draw_spellbook};

    struct Deathrites;
    impl ScriptRegistry for Deathrites {
        fn deathrite(&self, source: CardId) -> Option<HookFn> {
            fn mark(state: &mut GameState, ctx: &EffectCtx) {
                assert!(!state.players[0].cemetery.contains(&card("Arc Lightning")));
                let victims: Vec<_> = state
                    .units
                    .iter()
                    .filter(|unit| {
                        unit.controller == ctx.controller && unit.card == card("Apprentice Wizard")
                    })
                    .map(|unit| unit.id)
                    .collect();
                for id in victims {
                    deal_damage_to_unit_id(state, id, 1);
                }
            }
            fn draw(state: &mut GameState, ctx: &EffectCtx) {
                assert!(!state.players[0].cemetery.contains(&card("Arc Lightning")));
                draw_spellbook(state, ctx.controller, 1);
            }
            match source.def().name {
                "Field Laborers" => Some(mark),
                "Apprentice Wizard" => Some(draw),
                _ => None,
            }
        }
    }

    let (mut state, _) = arc_realm();
    let victim = summon_token_at(&mut state, "Field Laborers", 1, 2, Region::Surface).unwrap();
    let apprentices = [8, 9].map(|sq| {
        summon_token_at(&mut state, "Apprentice Wizard", 1, sq, Region::Surface).unwrap()
    });
    let cast = arc_lightning(&state, victim);
    apply_action_with::<true, _>(&mut state, 0, cast, &Deathrites, &mut vec![]).unwrap();
    assert!(state.players[0].cemetery.is_empty());
    let choices = apprentices.map(|unit_id| Action::OrderDeathrite { unit_id });
    assert_eq!(expand_actions_with(&state, 1, &Deathrites), choices);
    apply_action_with::<true, _>(&mut state, 1, choices[0], &Deathrites, &mut vec![]).unwrap();
    assert_eq!(state.phase, Phase::Over);
    assert_eq!(state.winner, Some(0));
    assert_eq!(
        state.players[0].cemetery.as_slice(),
        &[card("Arc Lightning")]
    );
    assert!(!state.has_pending_response());
}

#[test]
fn poison_nova_waits_for_both_seats_before_applying_any_damage() {
    use DamagePrevention::{Spend, Ward};
    use sorcery_engine::engine::apply_action_with;
    use sorcery_engine::StaticScriptRegistry;

    let registry = StaticScriptRegistry::build();
    let (mut state, enemy) = realm("Tufted Turtles");
    state.sites[2] = Some(Site::played(card("Active Volcano"), 0, 2));
    let spell = card("Poison Nova");
    state.players[0].hand[0] = spell;
    let ally = summon_token_at(&mut state, "Tufted Turtles", 0, 8, Region::Surface).unwrap();
    let exposed = summon_token_at(&mut state, "Bosk Troll", 1, 6, Region::Surface).unwrap();
    let ally_index = state.unit_index(ally).unwrap();
    state.units[ally_index].ward = true;
    let cast = Action::CastMagic {
        hand_idx: 0,
        caster_id: state.players[0].avatar_unit_id,
        target_sq: None,
        target_unit: None,
    };
    assert!(expand_actions_with(&state, 0, &registry).contains(&cast));
    let apply = |state: &mut GameState, seat, action| {
        apply_action_with::<false, _>(state, seat, action, &registry, &mut Vec::new())
    };
    apply(&mut state, 0, cast).unwrap();
    assert_eq!(state.action_player(), 0);
    assert_eq!(
        expand_actions_with(&state, 0, &registry),
        [prevent(ally, Spend(PreventionKind::Printed)), prevent(ally, Ward)]
    );
    assert!(expand_actions_with(&state, 1, &registry).is_empty());
    assert!(apply(&mut state, 1, prevent(enemy, Ward)).is_err());
    assert!(state.players[0].cemetery.is_empty());
    assert_eq!(state.units[state.unit_index(exposed).unwrap()].damage, 0);

    apply(&mut state, 0, prevent(ally, Spend(PreventionKind::Printed))).unwrap();
    assert_eq!(state.action_player(), 1);
    assert_eq!(
        expand_actions_with(&state, 1, &registry),
        [prevent(enemy, Spend(PreventionKind::Printed)), prevent(enemy, Ward)]
    );
    assert!(state.players[0].cemetery.is_empty());
    assert_eq!(state.units[state.unit_index(exposed).unwrap()].damage, 0);
    apply(&mut state, 1, prevent(enemy, Ward)).unwrap();

    assert!(state.unit_index(exposed).is_none());
    let ally = state.units[state.unit_index(ally).unwrap()];
    let enemy = state.units[state.unit_index(enemy).unwrap()];
    assert_eq!((ally.damage, enemy.damage), (0, 0));
    assert!(ally.ward);
    assert!(!enemy.ward);
    assert_eq!(state.players[0].cemetery.as_slice(), &[spell]);
    assert!(!state.has_pending_response());
}

#[test]
fn minor_explosion_damage_uses_receiver_prevention_without_targeting_units() {
    use DamagePrevention::{Spend, Ward};
    use sorcery_engine::engine::apply_action_with;
    use sorcery_engine::StaticScriptRegistry;

    let registry = StaticScriptRegistry::build();
    let (mut state, target) = realm("Tufted Turtles");
    state.sites[2] = Some(Site::played(card("Active Volcano"), 0, 2));
    state.sites[3] = Some(Site::played(card("Active Volcano"), 0, 3));
    let spell = card("Minor Explosion");
    state.players[0].hand[0] = spell;
    let exposed = summon_token_at(&mut state, "Bosk Troll", 1, 7, Region::Surface).unwrap();
    let cast = Action::CastMagic {
        hand_idx: 0,
        caster_id: state.players[0].avatar_unit_id,
        target_sq: Some(7),
        target_unit: None,
    };
    assert!(expand_actions_with(&state, 0, &registry).contains(&cast));
    apply_action_with::<false, _>(&mut state, 0, cast, &registry, &mut vec![]).unwrap();
    assert_eq!(state.action_player(), 1);
    assert!(state.players[0].cemetery.is_empty());
    assert_eq!(state.units[state.unit_index(exposed).unwrap()].damage, 0);
    let expected = [prevent(target, Spend(PreventionKind::Printed)), prevent(target, Ward)];
    assert_eq!(expand_actions_with(&state, 1, &registry), expected);
    apply_action_with::<false, _>(&mut state, 1, expected[0], &registry, &mut vec![]).unwrap();
    assert!(state.unit_index(exposed).is_none());
    assert!(state.units[state.unit_index(target).unwrap()].ward);
    assert_eq!(state.players[0].cemetery.as_slice(), &[spell]);
}

#[test]
fn a_shield_maidens_reduction_can_resolve_before_or_after_projectile_ward() {
    use DamagePrevention::{Reduction, Ward};

    let (mut state, victim) = realm("Bosk Troll");
    let target = state.unit_index(victim).unwrap();
    let maidens = summon_token_at(&mut state, "Shield Maidens", 1, 8, Region::Surface).unwrap();
    shoot(&mut state);
    let choices = [Ward, Reduction].map(|effect| prevent(victim, effect));
    assert_eq!(expand_actions_with(&state, 1, &NoopRegistry), choices);
    assert!(state.players[0].cemetery.is_empty());
    assert!(apply_action_without_hooks(&mut state, 0, choices[1]).is_err());
    assert!(apply_action_without_hooks(&mut state, 1, prevent(maidens, Reduction)).is_err());

    for (choice, preserves_ward) in [(choices[0], false), (choices[1], true)] {
        let mut branch = state.clone();
        apply_action_without_hooks(&mut branch, 1, choice).unwrap();
        assert_eq!(branch.units[target].ward, preserves_ward);
        assert_eq!(branch.units[target].damage, 0);
        assert_eq!(branch.players[0].cemetery.as_slice(), &[card("Ghostfire")]);
        assert!(!branch.has_pending_response());
    }
}

#[test]
fn strike_prevention_can_return_a_chosen_helmet_to_its_owners_hand() {
    use DamagePrevention::{ReturnArtifact, Ward};

    let registry = sorcery_engine::StaticScriptRegistry::build();
    let (mut state, victim) = realm("Bosk Troll");
    let shooter = summon_token_at(&mut state, "Belmotte Longbowmen", 0, 2, Region::Surface).unwrap();
    let target = state.unit_index(victim).unwrap();
    let card = card("Goswhit Helmet");
    let helmets = [0, 1].map(|owner| {
        let id = state.alloc_id();
        state.artifacts.push(Artifact {
            id,
            card,
            sq: 7,
            region: Region::Surface,
            owner,
            controller: 1,
            carried_by: Some(victim),
            tapped: false,
            facing: 0,
        });
        id
    });
    state.turn += 1;
    let ranged = Action::ShootRanged { unit_id: shooter, direction: CardinalDirection::North };
    apply_action_without_hooks(&mut state, 0, ranged).unwrap();
    let choices = [
        prevent(victim, Ward),
        prevent(victim, ReturnArtifact { artifact_id: helmets[0] }),
        prevent(victim, ReturnArtifact { artifact_id: helmets[1] }),
    ];
    assert_eq!(expand_actions_with(&state, 1, &registry), choices);
    assert!(apply_action_without_hooks(&mut state, 1, prevent(victim, ReturnArtifact { artifact_id: shooter })).is_err());

    let mut spent_ward = state.clone();
    apply_action_without_hooks(&mut spent_ward, 1, choices[0]).unwrap();
    assert!(!spent_ward.units[target].ward);
    assert_eq!(spent_ward.artifacts.len(), 2);
    for owner in 0..2 {
        let mut branch = state.clone();
        let hand = branch.players[owner].hand.len();
        apply_action_without_hooks(&mut branch, 1, choices[owner + 1]).unwrap();
        assert_eq!(branch.players[owner].hand.len(), hand + 1);
        assert_eq!(branch.players[owner].hand.last(), Some(&card));
        assert!(!branch.artifacts.iter().any(|artifact| artifact.id == helmets[owner]));
        assert!(branch.units[target].ward);
        assert_eq!(branch.units[target].damage, 0);
    }
}

#[test]
fn a_helmet_prevents_strikes_but_does_not_prevent_spell_damage() {
    let (mut state, victim) = realm("Bosk Troll");
    let target = state.unit_index(victim).unwrap();
    state.units[target].ward = false;
    let helmet = card("Goswhit Helmet");
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: helmet,
        sq: 7,
        region: Region::Surface,
        owner: 1,
        controller: 1,
        carried_by: Some(victim),
        tapped: false,
        facing: 0,
    });
    shoot(&mut state);
    assert_eq!(state.units[target].damage, 1);
    assert_eq!(state.artifacts.len(), 1);
    let attacker = summon_token_at(&mut state, "Field Laborers", 0, 7, Region::Surface).unwrap();
    state.turn += 1;
    apply_action_without_hooks(&mut state, 0, Action::AttackUnit { attacker_id: attacker, target_id: victim }).unwrap();
    assert!(state.unit_index(victim).is_some());
    assert_eq!(state.units[state.unit_index(victim).unwrap()].damage, 1);
    assert!(state.artifacts.is_empty());
    assert_eq!(state.players[1].hand.as_slice(), &[helmet]);
}
