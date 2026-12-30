//! Codex Kill Credit, examples in priority order. Observe each candidate separately
//! through Crown of the Victor after resolution so its bonus cannot affect the kill.
use super::*;
use sorcery_engine::effects::conjure_artifact_for;
use sorcery_engine::engine::{Activation, LaunchCost};
use sorcery_engine::grid::CardinalDirection;

#[track_caller]
fn credit(state: &GameState, id: u16, earned: bool) {
    let mut probe = state.clone();
    let u = get(state, id);
    conjure_artifact_for(
        &mut probe,
        "Crown of the Victor",
        u.controller,
        u.sq,
        u.region,
        Some(id),
    );
    assert_eq!(
        probe.unit_attack(get(&probe, id)) - state.unit_attack(u),
        if earned { 3 } else { 0 },
        "kill credit for unit {id}"
    );
}

#[test]
fn vile_imp_only_earns_credit_for_lethal_genesis_damage() {
    for (victim, dies) in [
        ("Foot Soldier", true),
        ("Field Laborers", true),
        ("Bosk Troll", false),
    ] {
        let mut state = realm(0);
        state.sites[6] = Some(Site::played(card("Wasteland"), 0, 6));
        state.players[0].hand.push(card("Vile Imp"));
        state.gain_mana(0, 2);
        let target = minion(&mut state, victim, 1, 7);
        act(
            &mut state,
            0,
            Action::CastMinion {
                hand_idx: 0,
                sq: 6,
                region: Region::Surface,
            },
        );
        let imp = state
            .units
            .iter()
            .find(|u| u.card == card("Vile Imp"))
            .unwrap()
            .id;
        act(
            &mut state,
            0,
            Action::ChooseEntity {
                entity_id: Some(target),
            },
        );
        assert_eq!(state.unit_index(target).is_none(), dies, "{victim}");
        credit(&state, imp, dies);
        credit(&state, state.players[0].avatar_unit_id, false);
    }
}

fn cast(state: &mut GameState, name: &str, target: Option<u16>) -> u16 {
    state.players[0].hand.push(card(name));
    state.gain_mana(0, 3);
    let caster_id = state.players[0].avatar_unit_id;
    let spell = choices(state, 0)
        .into_iter()
        .find(|a| {
            matches!(a,
                Action::CastMagic{caster_id:id,target_unit:u,..} if *id==caster_id && *u==target
            )
        })
        .unwrap_or_else(|| panic!("cannot cast {name} on {target:?}"));
    act(state, 0, spell);
    caster_id
}

#[test]
fn bury_credits_the_caster_for_forced_underground_death() {
    for (victim, dies) in [("Bosk Troll", true), ("Sand Worm", false)] {
        let mut state = realm(0);
        let target = minion(&mut state, victim, 1, 7);
        let caster = cast(&mut state, "Bury", Some(target));
        assert_eq!(state.unit_index(target).is_none(), dies);
        if !dies {
            assert_eq!(get(&state, target).region, Region::Underground);
        }
        credit(&state, caster, dies);
    }
}

#[test]
fn asmodeus_earns_credit_on_activation_even_for_friendly_destruction() {
    for player in 0..=1 {
        let mut state = realm(0);
        let source_id = minion(&mut state, "Asmodeus", 0, 6);
        let victim = minion(&mut state, "Field Laborers", player, 6);
        act(
            &mut state,
            0,
            Action::ActivateAbility {
                source_id,
                ability: Activation::BreakStealth,
            },
        );
        assert!(state.unit_index(victim).is_none());
        assert!(
            state.players[player as usize]
                .cemetery
                .contains(&card("Field Laborers"))
        );
        credit(&state, source_id, true);
        credit(&state, state.players[0].avatar_unit_id, false);
    }
}

#[test]
fn both_trebuchet_activators_share_credit_and_bystanders_do_not() {
    for reverse in [false, true] {
        let mut state = realm(0);
        let mut pair = [
            minion(&mut state, "Foot Soldier", 0, 2),
            minion(&mut state, "Foot Soldier", 0, 2),
        ];
        if reverse {
            pair.reverse();
        }
        let [bearer, helper_id] = pair;
        let idle = minion(&mut state, "Foot Soldier", 0, 2);
        conjure_artifact_for(
            &mut state,
            "Payload Trebuchet",
            0,
            2,
            Region::Surface,
            Some(bearer),
        );
        let source_id = state.artifacts.last().unwrap().id;
        state.players[0].hand.push(card("Arc Lightning"));
        let victim = minion(&mut state, "Foot Soldier", 1, 5);
        act(
            &mut state,
            0,
            Action::ActivateAbility {
                source_id,
                ability: Activation::LaunchAt {
                    helper_id,
                    sq: 5,
                    cost: LaunchCost::Discard,
                    index: 0,
                },
            },
        );
        assert!(state.unit_index(victim).is_none());
        for id in pair {
            assert!(get(&state, id).tapped);
            credit(&state, id, true);
        }
        credit(&state, idle, false);
    }
}

#[test]
fn a_catapult_keeps_both_activators_across_redirects_and_awards_only_a_real_kill() {
    use sorcery_engine::engine::DamageRedirect;
    for (payload, ward, dies) in [
        ("Foot Soldier", false, false),
        ("Amazon Warriors", false, true),
        ("Amazon Warriors", true, false),
    ] {
        let mut state = realm(0);
        let bearer = minion(&mut state, "Pit Vipers", 0, 2);
        let helper_id = minion(&mut state, "Foot Soldier", 0, 2);
        conjure_artifact_for(
            &mut state,
            "Corpse Catapult",
            0,
            2,
            Region::Surface,
            Some(bearer),
        );
        let source_id = state.artifacts.last().unwrap().id;
        state.players[0].cemetery.push(card(payload));
        let avatar = state.players[1].avatar_unit_id;
        get_mut(&mut state, avatar).sq = 5;
        let guards = [0, 1].map(|_| minion(&mut state, "Bruin", 1, 6));
        for guard in guards {
            get_mut(&mut state, guard).ward = ward;
        }
        act(
            &mut state,
            0,
            Action::ActivateAbility {
                source_id,
                ability: Activation::LaunchAt {
                    helper_id,
                    sq: 5,
                    cost: LaunchCost::Banish { owner: 0 },
                    index: 0,
                },
            },
        );
        for id in [bearer, helper_id] {
            assert!(get(&state, id).tapped);
            credit(&state, id, false);
        }
        for unit_id in guards {
            let mut branch = state.clone();
            act(
                &mut branch,
                1,
                Action::ChooseDamageRedirect {
                    from: avatar,
                    choice: Some(DamageRedirect::Printed { unit_id }),
                },
            );
            assert_eq!(branch.unit_index(unit_id).is_none(), dies);
            assert_eq!(get(&branch, avatar).life, 20);
            for id in [bearer, helper_id] {
                credit(&branch, id, dies);
            }
        }
    }
}

#[test]
fn grapple_shot_prioritises_the_striker_over_the_spellcaster() {
    for (start, end, direction) in [
        (10, 14, CardinalDirection::East),
        (14, 10, CardinalDirection::West),
    ] {
        let mut state = realm(0);
        state.sites[0] = Some(Site::played(card("Spire"), 0, 0));
        let striker = minion(&mut state, "Ten-tonne Slug", 0, start);
        let victim = minion(&mut state, "Foot Soldier", 1, end);
        let caster = cast(&mut state, "Grapple Shot", None);
        act(&mut state, 0, Action::ChooseUnit { unit_id: striker });
        act(&mut state, 0, Action::ChooseDirection { direction });
        act(
            &mut state,
            0,
            Action::ChooseTarget {
                target_id: Some(victim),
            },
        );
        assert_eq!(get(&state, striker).sq, end);
        assert!(state.unit_index(victim).is_none());
        credit(&state, striker, true);
        credit(&state, caster, false);
    }
}

#[test]
fn losing_a_passive_defence_bonus_never_credits_the_source() {
    for player in 0..=1 {
        let mut state = realm(0);
        let mayor = minion(&mut state, "Mayor of Milborne", 0, 6);
        let victim = minion(&mut state, "Field Laborers", player, 12);
        get_mut(&mut state, victim).damage = 2;
        settle(&mut state);
        assert_eq!(state.unit_defence(get(&state, victim)), 3);
        act(
            &mut state,
            0,
            Action::MoveUnit {
                unit_id: mayor,
                dest: surface(1),
            },
        );
        assert!(state.unit_index(victim).is_none());
        credit(&state, mayor, false);
    }
}

#[test]
fn a_marked_changeling_returned_to_hand_still_earns_the_killer_credit() {
    for owner in 0..=1 {
        let mut state = realm(0);
        state.sites[0] = Some(Site::played(card("Spire"), 0, 0));
        state.sites[7] = Some(Site::played(card("The Geistwood"), 0, 7));
        let id = minion(&mut state, "Fey Changeling", owner, 7);
        minion(&mut state, "Foot Soldier", owner, 7);
        let caster = cast(&mut state, "Zap!", Some(id));
        act(
            &mut state,
            owner,
            Action::ChooseGenesisTarget {
                id: Some(id),
                at: None,
            },
        );
        assert!(state.unit_index(id).is_none());
        assert!(
            state.players[owner as usize]
                .hand
                .contains(&card("Fey Changeling"))
        );
        assert!(
            !state.players[owner as usize]
                .cemetery
                .contains(&card("Fey Changeling"))
        );
        credit(&state, caster, true);
    }
}
