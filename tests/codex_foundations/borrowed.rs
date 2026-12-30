//! Codex, Ability and Abilities that Reference the Card's Own Name. Compare
//! the printed card to a different minion carrying the same text on a Bust.
use super::abilities::equip_bust;
use super::*;
use sorcery_engine::abilities_layer::has_source;
use sorcery_engine::engine::{AttackTarget, check_state_based};

pub(super) fn bearer(state: &mut GameState, source: &str, host: Option<&str>) -> u16 {
    let id = put(state, host.unwrap_or(source), 0, 6);
    if host.is_some() {
        equip_bust(state, 0, id, source);
    }
    check_state_based(state);
    assert!(has_source(state, unit(state, id), card(source)));
    id
}

fn printed_or_granted(state: &mut GameState, name: &str, granted: bool) -> u16 {
    bearer(state, name, granted.then_some("Bosk Troll"))
}

#[test]
fn the_bust_grants_root_spiders_disabling_ability_with_burrowing() {
    for granted in [false, true] {
        let mut state = realm(0);
        let unit_id = printed_or_granted(&mut state, "Root Spider", granted);
        let victim = put(&mut state, "Foot Soldier", 1, 6);
        assert!(!unit(&state, victim).is_disabled());
        play(
            &mut state,
            Action::MoveUnit {
                unit_id,
                dest: Loc {
                    sq: 6,
                    region: Region::Underground,
                },
            },
        );
        assert_eq!(unit(&state, unit_id).region, Region::Underground);
        assert!(unit(&state, victim).is_disabled(), "granted={granted}");
    }
}

// The Sister is beside the bearer, outside the Basilisk's forward reach.
// Only the artifact supplies the passive that affects the stationary victim.
#[test]
fn a_silenced_bearer_still_disables_minions_at_rest_through_the_bust() {
    for silenced in [false, true] {
        let mut state = realm(0);
        let victim = put(&mut state, "Foot Soldier", 1, 11);
        let id = printed_or_granted(&mut state, "Hillock Basilisk", true);
        if silenced {
            put(&mut state, "Sister Stefánia", 1, 5);
        }
        check_state_based(&mut state);
        assert_eq!(unit(&state, id).silenced, silenced);
        assert!(has_source(
            &state,
            unit(&state, id),
            card("Hillock Basilisk")
        ));
        assert!(unit(&state, victim).is_disabled(), "silenced={silenced}");
        let artifact_id = state.artifacts[0].id;
        play(
            &mut state,
            Action::Drop {
                unit_id: id,
                artifact_id,
            },
        );
        assert!(!unit(&state, victim).is_disabled());
    }
}

// Attack, step 2. The target can evade before the defend window opens.
#[test]
fn a_granted_wisp_trigger_offers_evasion_before_defense() {
    for granted in [false, true] {
        let mut state = realm(0);
        let target_id = printed_or_granted(&mut state, "Wills-o'-the-Wisp", granted);
        let attacker_id = put(&mut state, "Bosk Troll", 1, 6);
        state.active_player = 1;
        play(
            &mut state,
            Action::AttackUnit {
                attacker_id,
                target_id,
            },
        );
        play(
            &mut state,
            Action::Evade {
                dest: Some(surface(7)),
            },
        );
        assert_eq!(unit(&state, target_id).sq, 7);
        assert_eq!(unit(&state, target_id).damage, 0);
        assert_eq!(unit(&state, attacker_id).damage, 0);
    }
}

#[test]
fn the_chimeras_granted_ability_can_declare_three_distinct_attack_targets() {
    for granted in [false, true] {
        let mut state = realm(0);
        let attacker_id = printed_or_granted(&mut state, "Karkemish Chimera", granted);
        let [a, b, c] = std::array::from_fn(|_| put(&mut state, "Foot Soldier", 1, 6));
        let choose = |id| Action::ChooseMoveAttack {
            attacker_id,
            target: Some(AttackTarget::Unit(id)),
        };
        play(
            &mut state,
            Action::AttackUnit {
                attacker_id,
                target_id: a,
            },
        );
        refused(&state, 0, choose(a));
        play(&mut state, choose(b));
        refused(&state, 0, choose(b));
        play(&mut state, choose(c));
        assert!(!offers(&state, 0).contains(&choose(a)));
    }
}

// Attack, after the fight. Each kill belongs to the actual attacker.
#[test]
fn a_granted_sea_raider_trigger_discards_the_enemys_spell_and_allows_casting_it() {
    for granted in [false, true] {
        let mut state = realm(0);
        let attacker_id = printed_or_granted(&mut state, "Sea Raider", granted);
        let target_id = put(&mut state, "Foot Soldier", 1, 6);
        state.players[1].spellbook.push(card("Zap!"));
        let total = state.players[1].spellbook.len();
        play(
            &mut state,
            Action::AttackUnit {
                attacker_id,
                target_id,
            },
        );
        assert!(state.unit_index(target_id).is_none());
        assert!(state.unit_index(attacker_id).is_some());
        assert_eq!(
            state.players[1].spellbook.len(),
            total - 1,
            "granted={granted}"
        );
        assert_eq!(state.plundered_spell_at(0, 0), Some(card("Zap!")));
    }
}

#[test]
fn a_granted_kill_trigger_untaps_its_recipient_or_summons_at_the_victim() {
    let mut failures = Vec::new();
    for donor in ["Tvinnax Berserker", "Stygian Archers"] {
        for granted in [false, true] {
            let mut state = realm(0);
            let attacker_id = printed_or_granted(&mut state, donor, granted);
            let target_id = put(&mut state, "Foot Soldier", 1, 6);
            play(
                &mut state,
                Action::AttackUnit {
                    attacker_id,
                    target_id,
                },
            );
            assert!(state.unit_index(target_id).is_none());
            let applied = if donor == "Tvinnax Berserker" {
                !unit(&state, attacker_id).tapped
            } else {
                state
                    .units
                    .iter()
                    .any(|u| u.card == card("Skeleton") && u.sq == 6 && u.controller == 0)
            };
            if !applied {
                failures.push((donor, granted));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "missing attack kill triggers {failures:?}"
    );
}

#[test]
fn lord_of_greed_prevents_a_voluntary_drop_when_granted_by_the_bust() {
    for granted in [false, true] {
        let mut state = realm(0);
        let unit_id = printed_or_granted(&mut state, "Lord of Greed", granted);
        sorcery_engine::effects::conjure_artifact_for(
            &mut state,
            "Sword and Shield",
            0,
            6,
            Region::Surface,
            Some(unit_id),
        );
        let artifact_id = state.artifacts.last().unwrap().id;
        assert!(
            state
                .unit_keywords(unit(&state, unit_id))
                .has(Keywords::UNIT_CANT_DROP)
        );
        refused(
            &state,
            0,
            Action::Drop {
                unit_id,
                artifact_id,
            },
        );
    }
}
