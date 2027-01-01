//! Official FAQs for Megamoeba.
use crate::support::*;
use sorcery_engine::ecs::geometry::occupied_squares;
use sorcery_engine::engine::ResponseTarget;
use sorcery_engine::grid::bit;

/// Power and occupied squares.
fn body(state: &GameState, id: u16) -> (i16, u32) {
    let amoeba = unit(state, id);
    (i16::from(state.unit_power(amoeba)), occupied_squares(amoeba))
}

/// FAQ, Megamoeba: after Dodge Roll "the target is still valid, but Megamoeba now has +1 power from the extra location".
#[test]
fn dodge_roll_does_not_evade_the_attack_but_adds_power() {
    for roll in [false, true] {
        let mut state = realm();
        site(&mut state, 18, 1, "Pond");
        hold(&mut state, 1, "Dodge Roll");
        let amoeba = put(&mut state, "Megamoeba", 1, at(7, Surface));
        let troll = put(&mut state, "Bosk Troll", 0, at(7, Surface));
        assert_eq!(body(&state, amoeba), (1, bit(7)));
        act(&mut state, 0, Action::AttackUnit { attacker_id: troll, target_id: amoeba });
        if roll {
            let caster_id = avatar(&state, 1);
            act(&mut state, 1, Action::CastResponse { source: CastSource::Hand(0), caster_id, target: ResponseTarget::AttackedAlly });
            act(&mut state, 1, Action::Evade { dest: Some(at(8, Surface)) });
        } else {
            act(&mut state, 1, Action::PassAttackResponses);
        }
        assert!(!state.has_pending_response());
        assert_eq!(unit(&state, troll).damage, if roll { 2 } else { 1 });
        assert!(!alive(&state, amoeba), "the Troll's 3 damage kills it");
    }
}

/// FAQ, Megamoeba: teleported, "the Megamoeba can become a single oversized unit that spans non-adjacent squares".
#[test]
fn a_teleport_adds_a_location_far_from_the_rest() {
    let mut state = realm();
    let amoeba = put(&mut state, "Megamoeba", 0, at(6, Surface));
    cast_magic(&mut state, "Teleport", Some(14), None);
    act(&mut state, 0, Action::Teleport { unit_id: amoeba, dest: at(14, Surface) });
    assert_eq!(body(&state, amoeba), (2, bit(6) | bit(14)));
}

/// FAQ, Megamoeba: it can "move first, and then attack that original enemy, thus growing in power beforehand".
#[test]
fn it_can_grow_and_then_attack_an_enemy_where_it_started() {
    for (name, reaches) in [("Megamoeba", true), ("Bosk Troll", false)] {
        let mut state = realm();
        let attacker_id = put(&mut state, name, 0, at(7, Surface));
        let enemy = put(&mut state, "Ten-tonne Slug", 1, at(7, Surface));
        act(&mut state, 0, Action::MoveUnit { unit_id: attacker_id, dest: at(8, Surface) });
        let attack = offers(&state, 0).into_iter().find(|action| matches!(*action,
            Action::ChooseMoveAttack { target: Some(AttackTarget::Unit(id) | AttackTarget::UnitAt { unit_id: id, .. }), .. } if id == enemy));
        assert_eq!(attack.is_some(), reaches, "{name}: {:?}", offers(&state, 0));
        if let Some(attack) = attack {
            act(&mut state, 0, attack);
            assert_eq!(unit(&state, enemy).damage, 2);
        }
    }
}

/// FAQ, Megamoeba: if it "doesn't attack, any enemy that shares a location with them may tap to intercept."
#[test]
fn an_enemy_at_its_old_location_can_intercept_it() {
    for (name, shares) in [("Megamoeba", true), ("Bosk Troll", false)] {
        let mut state = realm();
        let id = put(&mut state, name, 0, at(7, Surface));
        let enemy = put(&mut state, "Ten-tonne Slug", 1, at(7, Surface));
        act(&mut state, 0, Action::MoveUnit { unit_id: id, dest: at(8, Surface) });
        let stay = Action::ChooseMoveAttack { attacker_id: id, target: None };
        if offers(&state, 0).contains(&stay) { act(&mut state, 0, stay); }
        let intercept = Action::Intercept { unit_id: Some(enemy) };
        assert_eq!(offers(&state, 1).contains(&intercept), shares, "{name}");
        if shares {
            act(&mut state, 1, intercept);
            assert!(unit(&state, enemy).tapped);
            assert!(!alive(&state, id));
            assert_eq!(unit(&state, enemy).damage, 2);
        }
    }
}
