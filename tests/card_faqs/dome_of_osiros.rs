//! Official FAQs for Dome of Osiros.
use crate::support::*;

/// Player 1's Dome is on 17, with its Avatar and a minion there. Player 0 has an untapped attacker there too.
fn dome() -> (GameState, u16, u16) {
    let mut state = realm();
    site(&mut state, 17, 1, "Dome of Osiros");
    let guard = put(&mut state, "Ten-tonne Slug", 1, at(17, Surface));
    let attacker = put(&mut state, "Brown Bears", 0, at(17, Surface));
    (state, attacker, guard)
}

/// FAQ, Dome of Osiros: "It's not possible to declare an attack against a minion here. If you attack an avatar here and a
/// minion defends, the minion becomes a legal target, per the Defend rules."
#[test]
fn a_minion_here_cannot_be_attacked_but_can_defend_the_avatar() {
    let (mut state, attacker_id, guard) = dome();
    let enemy = avatar(&state, 1);
    let attacks = |state: &GameState| -> Vec<Action> {
        offers(state, 0).into_iter().filter(|action| matches!(action, Action::AttackUnit { .. } | Action::AttackSite { .. })).collect()
    };
    assert_eq!(attacks(&state), [Action::AttackUnit { attacker_id, target_id: enemy }]);
    let mut open = state.clone();
    site(&mut open, 17, 1, "Pond");
    assert!(attacks(&open).contains(&Action::AttackUnit { attacker_id, target_id: guard }), "only the Dome protects it");

    act(&mut state, 0, Action::AttackUnit { attacker_id, target_id: enemy });
    let units = 1 << state.unit_index(guard).unwrap();
    act(&mut state, 1, Action::Defend { units });
    act(&mut state, 1, Action::StayInFight { stay: false });
    assert!(!alive(&state, attacker_id), "the Slug strikes back for 7");
    assert_eq!((unit(&state, guard).damage, unit(&state, enemy).life), (4, 20));
}

/// FAQ, Dome of Osiros, on Leap Attack and Spin Attack: "Dome of Osiros only prevents "attacks" from the Move and Attack
/// basic ability, or other card text that uses the word "attack" (e.g. Crave Golem)."
#[test]
fn spells_named_attack_still_strike_minions_here() {
    for spell in ["Spin Attack", "Leap Attack"] {
        let (mut state, attacker, guard) = dome();
        if spell == "Spin Attack" {
            cast_magic(&mut state, spell, Some(17), Some(attacker));
        } else {
            cast_magic(&mut state, spell, None, None);
            act(&mut state, 0, Action::ChooseUnit { unit_id: attacker });
            act(&mut state, 0, Action::ChooseEntity { entity_id: None });
        }
        assert!(!state.has_pending_response());
        assert_eq!((unit(&state, guard).damage, unit(&state, avatar(&state, 1)).life), (4, 16), "{spell}");
        assert_eq!(unit(&state, attacker).damage, 0, "a strike isn't a fight");
    }
}

/// The same FAQ. The Golem's text does say "attacks".
#[test]
fn a_crave_golem_cannot_attack_a_minion_here() {
    for (name, protected) in [("Dome of Osiros", true), ("Pond", false)] {
        let mut state = realm();
        site(&mut state, 7, 1, name);
        let golem = put(&mut state, "Crave Golem", 0, at(7, Surface));
        let prey = put(&mut state, "Foot Soldier", 1, at(7, Surface));
        pass_turn(&mut state);
        assert_eq!(alive(&state, prey), protected, "{name}");
        assert_eq!(unit(&state, golem).damage, if protected { 0 } else { 1 });
    }
}
