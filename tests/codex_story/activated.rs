use sorcery_engine::session::Player;
use super::*;
use sorcery_engine::effects::conjure_artifact_for;
use sorcery_engine::engine::{Activation, DamagePrevention};

fn equip(state: &mut GameState, name: &str, bearer: u16) -> u16 {
    let actor = *unit(state, bearer);
    conjure_artifact_for(
        state,
        name,
        actor.controller,
        actor.sq,
        actor.region,
        Some(bearer),
    );
    state.artifacts.last().unwrap().id
}

fn weapon(state: &mut GameState, bearer: u16, helper: Option<u16>, target: u16) -> Action {
    let (name, ability) = match helper {
        Some(unit_id) => (
            "Siege Ballista",
            Activation::WithUnit {
                unit_id,
                target_id: target,
            },
        ),
        None => (
            "Bull Whip",
            Activation::Printed {
                slot: 0,
                target_sq: None,
                target_unit: Some(target),
            },
        ),
    };
    Action::activate(equip(state, name, bearer), ability)
}

// Codex, Kill Credit, Stealth and Lethal. Both Ballista activators
// earn a kill, but a Lethal bearer cannot give the artifact Lethal.
// The Bull Whip expressly makes the bearer deal its damage.
#[test]
fn a_ballista_shares_credit_between_its_crew_while_the_whip_uses_the_bearers_lethal() {
    for assisted in [false, true] {
        for enemy in ["Foot Soldier", "Amazon Warriors"] {
            let mut state = realm();
            let bearer = veteran(&mut state, "Pit Vipers", 0, 6);
            let helper = veteran(&mut state, "Foot Soldier", 0, 6);
            let victim = veteran(&mut state, enemy, 1, 7);
            let fire = weapon(&mut state, bearer, assisted.then_some(helper), victim);
            play(&mut state, fire);
            let dies = !assisted || enemy == "Foot Soldier";
            assert_eq!(
                state.unit_index(victim).is_none(),
                dies,
                "{assisted} {enemy}"
            );
            for id in [bearer, helper] {
                assert_eq!(unit(&state, id).tapped, assisted);
                let mut probe = state.clone();
                let before = state.unit_attack(unit(&state, id));
                equip(&mut probe, "Crown of the Victor", id);
                let earned = dies && (assisted || id == bearer);
                assert_eq!(
                    probe.unit_attack(unit(&probe, id)) - before,
                    if earned { 3 } else { 0 },
                    "{assisted} {enemy} {id}"
                );
            }
        }
    }
}

// A friendly Ward survives the target check. It then competes with
// prevention. The minions activating the ability still have Stealth.
#[test]
fn a_whip_a_ballista_and_ignis_rex_wait_until_the_target_finishes_prevention() {
    for name in ["Bull Whip", "Siege Ballista", "Ignis Rex"] {
        let mut state = realm();
        let actor = if name == "Ignis Rex" {
            name
        } else {
            "Foot Soldier"
        };
        let bearer = veteran(&mut state, actor, 0, 6);
        let helper = veteran(&mut state, "Foot Soldier", 0, 6);
        let target = veteran(&mut state, "Tufted Turtles", 0, 7);
        unit_mut(&mut state, target).ward = true;
        for id in [bearer, helper] {
            unit_mut(&mut state, id).stealth = true;
        }
        let assisted = name == "Siege Ballista";
        let action = if name == "Ignis Rex" {
            state.players[0].hand.push(card("Flame Strike"));
            Action::activate(bearer, Activation::DiscardAt { hand_idx: 0, sq: 7 })
        } else {
            weapon(&mut state, bearer, assisted.then_some(helper), target)
        };
        play(&mut state, action);
        assert!(state.has_pending_response(), "{name}");
        for id in [bearer, helper] {
            assert!(unit(&state, id).stealth, "{name} {id}");
        }
        play(
            &mut state,
            Action::ChooseDamagePrevention {
                unit_id: target,
                effect: DamagePrevention::Ward,
            },
        );
        assert!(!unit(&state, target).ward);
        assert_eq!(unit(&state, target).damage, 0);
        assert!(!unit(&state, bearer).stealth);
        assert_eq!(unit(&state, helper).stealth, !assisted);
        assert!(!state.has_pending_response());
    }
}

// Codex, Storyline. The top spell is revealed to both seats and drawn.
// The resulting Chains trigger interrupts before the bearer takes damage.
#[test]
fn manuscript_damage_waits_until_the_revealed_draw_trigger_has_resolved() {
    for chains in [false, true] {
        let mut state = realm();
        let bearer = veteran(&mut state, "Amazon Warriors", 0, 6);
        unit_mut(&mut state, bearer).stealth = true;
        let id = equip(&mut state, "Pnakotic Manuscript", bearer);
        let ally = veteran(&mut state, "Ten-tonne Slug", 0, 7);
        let tied = veteran(&mut state, "Ten-tonne Slug", 0, 8);
        if chains {
            conjure_artifact_for(
                &mut state,
                "Chains of Prometheus",
                0,
                2,
                Region::Surface,
                None,
            );
        }
        let spell = card("Firebolts");
        state.players[0].spellbook = vec![spell].into();
        let activate = Action::activate(
            id,
            Activation::Printed {
                slot: 0,
                target_sq: None,
                target_unit: None,
            },
        );
        play(&mut state, activate);
        assert_eq!(state.players[0].hand, vec![spell]);
        if chains {
            assert_eq!(unit(&state, bearer).damage, 0);
            assert!(unit(&state, bearer).stealth);
            let choices = state.actions(Player::P0);
            assert!(choices.contains(&Action::ChooseUnit { unit_id: tied }));
            assert!(!choices.contains(&Action::ChooseUnit { unit_id: bearer }));
            play(&mut state, Action::ChooseUnit { unit_id: ally });
            assert!(unit(&state, ally).tapped);
            assert!(!unit(&state, tied).tapped);
        }
        assert_eq!(unit(&state, bearer).damage, 2);
        assert!(!unit(&state, bearer).stealth);
        assert_eq!(
            super::zones::see(&state, 1).players[0].revealed_hand,
            [spell]
        );
    }
}

fn charged_sparkmage() -> (GameState, Action) {
    let mut state = realm_with_avatar("Sparkmage");
    let caster = state.players[0].avatar_unit_id;
    unit_mut(&mut state, caster).sq = 6;
    let target = veteran(&mut state, "Ten-tonne Slug", 1, 11);
    cast(&mut state, "Arc Lightning", Some(11), Some(target));
    assert_eq!(state.air_thresholds_cast(0), 2);
    let action = Action::activate(
        caster,
        Activation::Printed {
            slot: 0,
            target_sq: Some(7),
            target_unit: None,
        },
    );
    (state, action)
}

// The target is the location. A Ward protects it, a Stealth mark on
// the sole random recipient does not. A Void is outside the region.
#[test]
fn sparkmage_targets_a_location_and_can_roll_a_stealthed_occupant() {
    let (mut state, zap) = charged_sparkmage();
    let mut gap = state.clone();
    gap.sites[7] = None;
    assert!(!gap.actions(Player::P0).contains(&zap));
    assert!(gap.apply(Player::P0, zap).is_err());
    site(&mut state, "Valley", 1, 7);
    let hidden = veteran(&mut state, "Amazon Warriors", 1, 7);
    unit_mut(&mut state, hidden).stealth = true;
    for ward in [false, true] {
        let mut branch = state.clone();
        branch.sites[7].as_mut().unwrap().ward = ward;
        play(&mut branch, zap);
        assert!(branch.avatar_of(0).unwrap().tapped);
        assert!(!branch.sites[7].unwrap().ward);
        assert_eq!(unit(&branch, hidden).damage, if ward { 0 } else { 2 });
    }
}

#[test]
fn sparkmage_allows_the_same_prevention_order_with_or_without_a_random_choice() {
    let (mut state, zap) = charged_sparkmage();
    let victim = veteran(&mut state, "Tufted Turtles", 1, 7);
    unit_mut(&mut state, victim).ward = true;
    for multiple in [false, true] {
        let mut branch = state.clone();
        if multiple {
            veteran(&mut branch, "Foot Soldier", 1, 7);
            veteran(&mut branch, "Black Cat", 1, 9);
        }
        play(&mut branch, zap);
        if multiple {
            play(&mut branch, Action::ChooseRandomOutcome { outcome: victim });
        }
        play(
            &mut branch,
            Action::ChooseDamagePrevention {
                unit_id: victim,
                effect: DamagePrevention::Ward,
            },
        );
        assert!(!unit(&branch, victim).ward);
        assert_eq!(unit(&branch, victim).damage, 0);
        assert!(!branch.has_pending_response());
    }
}
