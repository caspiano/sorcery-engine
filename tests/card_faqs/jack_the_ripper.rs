//! Official FAQs for Jack the Ripper.
use crate::support::*;
use sorcery_engine::engine::CastTarget;

/// Player 0 casts Jack to a Mortal where it stands.
fn send_jack(state: &mut GameState, victim: u16) {
    hold(state, 0, "Jack the Ripper");
    act_on(state, 0, |action| matches!(action, Action::CastSpell { target: CastTarget::AtMortal { victim: id, .. }, .. } if *id == victim));
}

/// FAQ, Jack the Ripper, cast to the opponent's King of the Realm: "Jack will then silence and kill the King, and return to
/// your control."
#[test]
fn he_kills_an_enemy_king_and_comes_back_to_his_player() {
    let mut state = realm();
    let king = put(&mut state, "King of the Realm", 1, at(12, Surface));
    let soldier = put(&mut state, "Foot Soldier", 0, at(6, Surface));
    settle(&mut state);
    assert_eq!(unit(&state, soldier).controller, 1);

    // While the King lives, he takes Jack too.
    let mut elsewhere = state.clone();
    send_jack(&mut elsewhere, soldier);
    assert!(!alive(&elsewhere, soldier));
    assert_eq!(unit(&elsewhere, named(&elsewhere, "Jack the Ripper")).controller, 1);

    send_jack(&mut state, king);
    assert!(!alive(&state, king));
    let jack = unit(&state, named(&state, "Jack the Ripper"));
    assert_eq!((jack.controller, jack.sq, jack.stealth), (0, 12, true));
    assert_eq!(unit(&state, soldier).controller, 0);
}

/// FAQ, Jack the Ripper: "The inclusion of the capitalized 'Monstrous' in his typeline makes him a Monster (and thus Evil)."
#[test]
fn he_is_a_mortal_and_an_evil_monster() {
    for (name, monster) in [("Jack the Ripper", true), ("Foot Soldier", false)] {
        let mut state = realm();
        let id = put(&mut state, name, 1, at(7, Surface));
        cast_minion(&mut state, "Monster Hunter", at(6, Surface));
        assert_eq!(alive(&state, id), !monster, "{name}: Monster Hunter kills a nearby Monster");

        let mut state = realm();
        let id = put(&mut state, name, 1, at(7, Surface));
        for sq in [5, 6] { site(&mut state, sq, 0, "Wasteland"); }
        hold(&mut state, 0, "Begone!");
        let caster_id = avatar(&state, 0);
        let begone = Action::CastMagic { hand_idx: 0, caster_id, target_sq: None, target_unit: Some(id) };
        assert_eq!(offers(&state, 0).contains(&begone), monster, "{name}: Begone! banishes an Evil minion");

        let mut state = realm();
        let id = put(&mut state, name, 1, at(7, Surface));
        put(&mut state, "King of the Realm", 0, at(12, Surface));
        settle(&mut state);
        assert_eq!(unit(&state, id).controller, 0, "{name} is a Mortal");
    }
}

/// FAQ, Jack the Ripper: "If cast to the void, he will be banished before the rest of his cast ability can resolve. If
/// summoned underground or underwater ... he will die before he can complete his task as well, assuming he doesn't
/// immediately gain the ability to survive in that location."
#[test]
fn he_kills_nobody_where_he_cannot_survive() {
    for (victim, place, agartha) in [
        ("Foot Soldier", at(7, Surface), false), ("Phase Assassin", at(7, Void), false), ("Swan Maidens", at(7, Underwater), false),
        ("Foot Soldier", at(7, Underground), false), ("Foot Soldier", at(7, Underground), true),
    ] {
        let mut state = realm();
        match place.region {
            Void => void(&mut state, &[7]),
            Underwater => site(&mut state, 7, 0, "Pond"),
            _ => site(&mut state, 7, 0, "Valley"),
        }
        if agartha { site(&mut state, 9, 0, "Kingdom of Agartha"); }
        // The team keeps its own ally alive underground, and not Jack.
        if place.region == Underground { put(&mut state, "Dwarven Digging Team", 1, at(8, Surface)); }
        let id = put(&mut state, victim, 1, place);
        settle(&mut state);
        assert!(alive(&state, id));
        send_jack(&mut state, id);
        let survives = place.region == Surface || agartha;
        let jack = card("Jack the Ripper");
        assert_eq!(state.units.iter().any(|unit| unit.card == jack), survives, "{place:?}");
        assert_eq!(state.players[0].banished.contains(&jack), place.region == Void);
        assert_eq!(state.players[0].cemetery.contains(&jack), !survives && place.region != Void);
        assert_eq!(alive(&state, id), !survives, "{place:?}");
        if !survives { assert!(!unit(&state, id).silenced); }
    }
}
