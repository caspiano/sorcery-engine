//! Official FAQs for Battlemage.
use crate::support::*;

/// An attacker of player 0 on 7 with two Foot Soldiers of player 1, and a spell to draw for each player.
fn attack_on_two(attacker: &str) -> (GameState, u16, [u16; 2]) {
    let mut state = realm_for(if attacker == "Battlemage" { attacker } else { "Sorcerer" }, "Sorcerer");
    let attacker = if attacker == "Battlemage" { avatar(&state, 0) } else { put(&mut state, attacker, 0, at(7, Surface)) };
    unit_mut(&mut state, attacker).sq = 7;
    let soldiers = [0; 2].map(|_| put(&mut state, "Foot Soldier", 1, at(7, Surface)));
    for player in 0..2 { state.players[player].spellbook = vec![card("Zap!"), card("Firebolts"), card("Blink")].into(); }
    (state, attacker, soldiers)
}

fn defend(state: &mut GameState, defender: u16) {
    let units = 1 << state.unit_index(defender).unwrap();
    act(state, 1, Action::Defend { units });
}

/// FAQ, Battlemage: "If the Battlemage attacks and kills two enemies in a single fight ... does the Battlemage draw two cards?" "Yes."
#[test]
fn killing_two_enemies_in_one_fight_draws_two_cards() {
    let (mut state, mage, [target, defender]) = attack_on_two("Battlemage");
    act(&mut state, 0, Action::AttackUnit { attacker_id: mage, target_id: target });
    defend(&mut state, defender);
    act(&mut state, 1, Action::StayInFight { stay: true });
    act(&mut state, 0, Action::AllocateDamage { target_id: target, amount: 1 });
    assert!(![target, defender].iter().any(|&id| alive(&state, id)));
    act(&mut state, 0, Action::OrderKillTrigger { source_id: mage, victim_id: target });
    for victim_id in [target, defender] { act(&mut state, 0, Action::ChooseKillDraw { source_id: mage, victim_id, draw: true }); }
    assert_eq!(state.players[0].hand, [card("Blink"), card("Firebolts")]);
    assert!(!state.has_pending_response());
}

/// FAQ, Battlemage and Sea Raider: "Yes. An attack was made, and then a minion was killed. As long as your attacking unit
/// used the Move and Attack ability and then got kill credit, this ability is satisfied."
#[test]
fn killing_a_defender_counts_although_another_unit_was_attacked() {
    for name in ["Battlemage", "Sea Raider"] {
        let (mut state, attacker, [target, defender]) = attack_on_two(name);
        act(&mut state, 0, Action::AttackUnit { attacker_id: attacker, target_id: target });
        defend(&mut state, defender);
        act(&mut state, 1, Action::StayInFight { stay: false });
        assert_eq!([target, defender].map(|id| alive(&state, id)), [true, false]);
        if name == "Battlemage" {
            act(&mut state, 0, Action::ChooseKillDraw { source_id: attacker, victim_id: defender, draw: true });
            assert_eq!(state.players[0].hand, [card("Blink")]);
        } else {
            assert_eq!(state.players[1].spellbook.as_slice(), [card("Zap!"), card("Firebolts")]);
            assert_eq!(state.plundered_spell_at(0, 0), Some(card("Blink")));
        }
    }
}

/// FAQ, Battlemage: "An interception does not cause an "attack," and instead is merely a fight between the unit
/// that used "Move and Attack" and the unit that intercepted."
#[test]
fn killing_an_interceptor_draws_nothing() {
    for attack in [false, true] {
        let (mut state, mage, [foe, _]) = attack_on_two("Battlemage");
        unit_mut(&mut state, mage).sq = 2;
        act(&mut state, 0, Action::MoveUnit { unit_id: mage, dest: at(7, Surface) });
        act(&mut state, 0, Action::ChooseMoveAttack { attacker_id: mage, target: attack.then_some(AttackTarget::Unit(foe)) });
        if attack {
            act(&mut state, 1, Action::Defend { units: 0 });
        } else {
            for unit_id in [Some(foe), None] { act(&mut state, 1, Action::Intercept { unit_id }); }
        }
        assert!(!alive(&state, foe));
        assert_eq!(offers(&state, 0).iter().any(|action| matches!(action, Action::ChooseKillDraw { .. })), attack);
        assert_eq!(state.has_pending_response(), attack);
        assert!(state.players[0].hand.is_empty());
    }
}
