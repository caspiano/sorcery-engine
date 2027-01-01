//! Official FAQs for The Void.
use crate::support::*;
use sorcery_engine::grid::CardinalDirection;

/// FAQ, The Void, on moving from its subsurface straight to the surface beside it, and from its surface straight below the
/// site beside it: "Yes! Minions with voidwalk can continue to use their voidwalk abilities to move accordingly."
#[test]
fn a_voidwalker_moves_from_it_to_either_level_of_the_next_site() {
    for (site_name, across) in [("The Void", true), ("Valley", false)] {
        for (from, to) in [(Underground, Surface), (Surface, Underground)] {
            let mut state = realm();
            site(&mut state, 7, 0, site_name);
            site(&mut state, 8, 0, "Valley");
            let hounds = put(&mut state, "Hounds of Ondaros", 0, at(7, from));
            let go = Action::MoveUnit { unit_id: hounds, dest: at(8, to) };
            assert_eq!(offers(&state, 0).contains(&go), across, "{site_name}, {from:?} to {to:?}");
            if across {
                act(&mut state, 0, go);
                assert_eq!((unit(&state, hounds).sq, unit(&state, hounds).region), (8, to));
            }
        }
    }
}

/// FAQ, The Void: "It is a void, so they can choose to cast their Voidwalk minions to here if they wish."
#[test]
fn the_opponent_may_cast_a_voidwalk_minion_to_it() {
    for (name, voidwalks) in [("Spectral Stalker", true), ("Sling Pixies", false)] {
        let mut state = realm();
        site(&mut state, 7, 0, "The Void");
        pass_turn(&mut state);
        hold(&mut state, 1, name);
        let here: Vec<_> = offers(&state, 1).into_iter().filter(|a| matches!(a, Action::CastMinion { sq: 7, .. })).collect();
        assert_eq!(!here.is_empty(), voidwalks, "{name}: {here:?}");
        assert!(offers(&state, 1).contains(&Action::CastMinion { hand_idx: 0, sq: 16, region: Surface }), "{name} to their own site");
        assert!(!offers(&state, 1).iter().any(|a| matches!(a, Action::CastMinion { sq: 8, .. })), "{name} to another enemy site");
        if voidwalks {
            act(&mut state, 1, here[0]);
            let stalker = named(&state, name);
            assert_eq!((unit(&state, stalker).sq, unit(&state, stalker).controller), (7, 1));
        }
    }
}

/// FAQ, The Void: "Can forced movement move a minion from a surface location to the surface of The Void?" "Yes!"
#[test]
fn forced_movement_can_move_a_minion_onto_it() {
    // Slide goes east from 8. Ogre Goons have no Voidwalk, so The Void banishes them, and an empty void stops them.
    for (there, name, ends) in [("The Void", "Spectral Stalker", Some(9)), ("The Void", "Ogre Goons", None), ("", "Ogre Goons", Some(8))] {
        let mut state = realm();
        if there.is_empty() { void(&mut state, &[9]); } else { site(&mut state, 9, 0, there); }
        let id = put(&mut state, name, 0, at(8, Surface));
        cast_magic(&mut state, "Slide", None, Some(id));
        act(&mut state, 0, Action::ChooseDirection { direction: CardinalDirection::East });
        assert_eq!(alive(&state, id).then(|| unit(&state, id).sq), ends, "{name} toward {there:?}");
        assert_eq!(state.players[0].banished.contains(&card(name)), ends.is_none(), "{name} toward {there:?}");
        if ends == Some(9) { assert_eq!(unit(&state, id).region, Surface); }
    }
}

/// FAQ, The Void: "Can my avatar enter this site?" "Yes."
#[test]
fn an_avatar_may_enter_it() {
    let mut state = realm();
    site(&mut state, 7, 0, "The Void");
    void(&mut state, &[3]);
    let me = avatar(&state, 0);
    assert!(!offers(&state, 0).iter().any(|a| matches!(a, Action::MoveUnit { unit_id, dest } if *unit_id == me && dest.sq == 3)), "an empty void");
    act(&mut state, 0, Action::MoveUnit { unit_id: me, dest: at(7, Surface) });
    settle(&mut state);
    assert_eq!((unit(&state, me).sq, unit(&state, me).region, unit(&state, me).life, state.winner), (7, Surface, 20, None));
}
