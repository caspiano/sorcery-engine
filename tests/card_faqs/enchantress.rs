//! Official FAQs for Enchantress, and for the other oversized units that share them.
use crate::support::*;
use sorcery_engine::ecs::geometry::occupied_squares;

const TOP: [u8; 4] = [11, 12, 16, 17];
const ACROSS: [u8; 4] = [16, 17, 1, 2];
const BOTTOM: [u8; 4] = [1, 2, 6, 7];

fn mask(squares: [u8; 4]) -> u32 {
    squares.iter().fold(0, |mask, sq| mask | 1 << sq)
}

/// An oversized unit of player 0 on `TOP`: a Mountain Giant, or a Flood that the Enchantress animates.
fn board(name: &str, connection: impl Fn(&mut GameState)) -> (GameState, u16) {
    let mut state = realm_for("Enchantress", "Sorcerer");
    // Out of reach, so that nothing can be attacked after the move.
    let enemy = avatar(&state, 1);
    unit_mut(&mut state, enemy).sq = 19;
    connection(&mut state);
    if name == "Mountain Giant" {
        let giant = put(&mut state, name, 0, at(11, Surface));
        return (state, giant);
    }
    let id = state.alloc_id();
    state.auras.push(Aura {
        id, card: card(name), owner: 0, controller: 0, sq_mask: mask(TOP), entered_turn: 1, entered_at: 1,
        animation: None, copied_from: None, mesmerism: None, border: None,
    });
    hold(&mut state, 0, "Bosk Troll");
    act(&mut state, 0, Action::CastMinion { hand_idx: 0, sq: 5, region: Surface });
    act(&mut state, 0, Action::AnimateAura { aura_id: Some(id) });
    (state, id)
}

/// FAQ, Magellan Globe: "the oversized unit can occupy 2 locations on the top row and 2 locations on the bottom row."
#[test]
fn an_oversized_unit_can_stay_across_the_edges_that_magellan_globe_connects() {
    for name in ["Mountain Giant", "Flood"] {
        let up = |id| Action::MoveUnit { unit_id: id, dest: at(16, Surface) };
        let (state, id) = board(name, |_| {});
        assert!(!offers(&state, 0).contains(&up(id)), "no Globe");

        let (mut state, id) = board(name, |state| { artifact(state, "Magellan Globe", 0, at(8, Surface), None); });
        act(&mut state, 0, up(id));
        // The Giant may attack a site it stands on.
        act_on(&mut state, 0, |action| matches!(action, Action::ChooseMoveAttack { target: None, .. }));
        assert!(!state.has_pending_response());
        assert_eq!(occupied_squares(unit(&state, id)), mask(ACROSS), "{name}");
        pass_turn(&mut state);
        assert_eq!(occupied_squares(unit(&state, id)), mask(ACROSS), "{name} stays there");
    }
}

/// FAQ, Polar Explorers and Ruler of Thul: "an oversized unit that finds its way there falls to one side or the other.
/// Its controller places it in the closest legal position, controller's choice if tied."
#[test]
fn an_oversized_unit_falls_to_one_side_when_it_can_only_move_across_the_edge() {
    for name in ["Mountain Giant", "Flood"] {
        for (source, sq) in [("Polar Explorers", 11), ("Ruler of Thul", 8)] {
            let (mut state, id) = board(name, |state| { put(state, source, 0, at(sq, Surface)); });
            act(&mut state, 0, Action::MoveUnit { unit_id: id, dest: at(16, Surface) });
            let sides = [(1, BOTTOM), (11, TOP)];
            assert_eq!(offers(&state, 0), sides.map(|(anchor_sq, _)| Action::PlaceOversized { anchor_sq }), "{name}, {source}");
            for (anchor_sq, squares) in sides {
                let mut state = state.clone();
                act(&mut state, 0, Action::PlaceOversized { anchor_sq });
                assert_eq!(occupied_squares(unit(&state, id)), mask(squares), "{name}, {source}");
            }
        }
    }
}
