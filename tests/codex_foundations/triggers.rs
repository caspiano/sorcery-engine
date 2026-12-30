//! Codex, Ability and Attacking. A granted trigger watches its new bearer,
//! including the location where the bearer actually struck.
use super::abilities::equip_bust;
use super::*;
use sorcery_engine::abilities_layer::has_source;
use sorcery_engine::engine::{DeckChoice, check_state_based};

fn bearer(state: &mut GameState, source: &str, host: Option<&str>) -> u16 {
    let id = put(state, host.unwrap_or(source), 0, 6);
    if host.is_some() {
        equip_bust(state, 0, id, source);
    }
    check_state_based(state);
    assert!(has_source(state, unit(state, id), card(source)));
    id
}

#[test]
fn winter_nymph_taps_nearby_entries_from_the_bearers_position() {
    for host in [None, Some("Bosk Troll")] {
        let mut state = realm(0);
        bearer(&mut state, "Winter Nymph", host);
        for (sq, nearby) in [(8, false), (7, true)] {
            state.players[0].hand.push(card("Bosk Troll"));
            play(
                &mut state,
                Action::CastMinion {
                    hand_idx: 0,
                    sq,
                    region: Region::Surface,
                },
            );
            let entry = state
                .units
                .iter()
                .find(|u| u.sq == sq && u.card == card("Bosk Troll"))
                .unwrap();
            assert_eq!(entry.tapped, nearby, "{host:?} at {sq}");
        }
    }
}

#[test]
fn bridge_troll_transfers_the_attackers_unspent_mana_to_the_bearers_controller() {
    for host in [None, Some("Bosk Troll")] {
        let mut state = realm(0);
        let target_id = bearer(&mut state, "Bridge Troll", host);
        let attacker_id = put(&mut state, "Foot Soldier", 1, 6);
        state.active_player = 1;
        state.gain_mana(1, 9);
        let mana = state.available_mana(1);
        assert!(mana > 0);
        let mut control = state.clone();
        play(
            &mut state,
            Action::AttackUnit {
                attacker_id,
                target_id,
            },
        );
        assert_eq!(state.available_mana(1), 0, "{host:?}");
        for game in [&mut state, &mut control] {
            play(game, Action::EndTurn);
            play(
                game,
                Action::DrawChoice {
                    deck: DeckChoice::Spellbook,
                },
            );
        }
        assert_eq!(
            state.available_mana(0),
            control.available_mana(0) + mana,
            "{host:?}"
        );
    }
}

#[test]
fn lord_of_destruction_destroys_the_struck_site_and_other_minions_there() {
    for (host, sq) in [
        (None, 6),
        (Some("Bosk Troll"), 6),
        (Some("Mountain Giant"), 12),
    ] {
        let mut state = realm(0);
        let attacker_id = bearer(&mut state, "Lord of Destruction", host);
        state.sites[sq as usize] = Some(Site::played(card("Valley"), 1, sq));
        let victim = put(&mut state, "Foot Soldier", 0, sq);
        let witness = put(&mut state, "Foot Soldier", 0, if sq == 6 { 12 } else { 6 });
        play(&mut state, Action::AttackSite { attacker_id, sq });
        assert!(state.sites[sq as usize].unwrap().is_rubble, "{host:?}");
        assert!(state.unit_index(attacker_id).is_some());
        assert!(state.unit_index(victim).is_none(), "{host:?}");
        assert!(state.unit_index(witness).is_some(), "{host:?}");
    }
}

#[test]
fn sir_agravaine_strikes_as_the_bearer_after_another_ally_attacks() {
    for host in [None, Some("Bosk Troll")] {
        let mut state = realm(0);
        let knight = bearer(&mut state, "Sir Agravaine", host);
        let attacker_id = put(&mut state, "Foot Soldier", 0, 7);
        let target_id = put(&mut state, "Sir Perceval", 1, 7);
        let power = state.unit_attack(unit(&state, knight));
        play(
            &mut state,
            Action::AttackUnit {
                attacker_id,
                target_id,
            },
        );
        assert_eq!(unit(&state, target_id).damage, 1 + power, "{host:?}");
    }
}

// Codex, At Rest. Move and attack is a single declaration. The stationary
// defender is already disabled before it can join, but its neighbor can
// enter and fight because it isn't at rest during its Defend ability.
#[test]
fn an_arriving_basilisk_disables_stationary_but_not_entering_defenders() {
    use sorcery_engine::engine::AttackTarget;
    use sorcery_engine::movement::MovePath;
    for seat in [0, 1] {
        let mut state = realm(seat);
        let stationary = put(&mut state, "Foot Soldier", 1 - seat, 7);
        let side = put(&mut state, "Bosk Troll", 1 - seat, 8);
        let attacker = put(&mut state, "Hillock Basilisk", seat, 6);
        state.sites[7] = Some(Site::played(card("Valley"), 1 - seat, 7));
        check_state_based(&mut state);
        assert!(!unit(&state, stationary).is_disabled());
        let path = MovePath::from_steps(&[surface(7)]).unwrap();
        state
            .apply(
                seat,
                Action::MoveByPath {
                    unit_id: attacker,
                    path,
                    attack: Some(AttackTarget::Site),
                },
            )
            .unwrap();
        let defend = |id| Action::Defend {
            units: 1 << state.unit_index(id).unwrap(),
        };
        assert!(unit(&state, stationary).is_disabled());
        refused(&state, 1 - seat, defend(stationary));
        let entering = defend(side);
        play(&mut state, entering);
        assert!(state.unit_index(attacker).is_none());
        assert!(state.unit_index(side).is_none());
    }
}

// Codex, Attacking. A unit that joins via Defend isn't a second attacked
// unit. Only the original attack opens Dodge Roll or the Wisp's escape.
#[test]
fn defending_with_a_wisp_does_not_open_a_second_attack_reaction() {
    use sorcery_engine::engine::{CastSource, ResponseTarget};
    let mut state = realm(0);
    let attacker_id = put(&mut state, "Bosk Troll", 0, 7);
    let target_id = put(&mut state, "Foot Soldier", 1, 7);
    let guard = put(&mut state, "Wills-o'-the-Wisp", 1, 7);
    state.sites[12] = Some(Site::played(card("Stream"), 1, 12));
    state.sites[13] = Some(Site::played(card("Stream"), 1, 13));
    state.players[1].hand.push(card("Dodge Roll"));
    let roll = Action::CastResponse {
        source: CastSource::Hand(0),
        caster_id: state.players[1].avatar_unit_id,
        target: ResponseTarget::AttackedAlly,
    };
    play(
        &mut state,
        Action::AttackUnit {
            attacker_id,
            target_id,
        },
    );
    assert!(offers(&state, 1).contains(&roll));
    play(&mut state, Action::PassAttackResponses);
    let defend = Action::Defend {
        units: 1 << state.unit_index(guard).unwrap(),
    };
    play(&mut state, defend);
    refused(&state, 1, roll);
    assert!(
        !offers(&state, 1)
            .iter()
            .any(|a| matches!(a, Action::Evade { .. }))
    );
    play(&mut state, Action::StayInFight { stay: false });
    assert!(state.unit_index(guard).is_none());
}
