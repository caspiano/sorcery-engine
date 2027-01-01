//! Official FAQs for Dormant Monstrosity.
use crate::support::*;

/// FAQ, Dormant Monstrosity: "Count any unit in any square adjacent to the summoning square (including the summoning square
/// itself). Each unit counts once, regardless of how many adjacent squares it occupies."
#[test]
fn each_unit_in_an_adjacent_square_counts_once() {
    let mut state = realm();
    void(&mut state, &[4]);
    site(&mut state, 9, 0, "Valley");
    let own = avatar(&state, 0);
    unit_mut(&mut state, own).sq = 0;
    let cast = Action::CastMinion { hand_idx: 0, sq: 4, region: Void };
    let price = |state: &GameState| {
        let mut state = state.clone();
        hold(&mut state, 0, "Dormant Monstrosity");
        let before = state.available_mana(0);
        act(&mut state, 0, cast);
        before - state.available_mana(0)
    };
    assert_eq!(price(&state), 7);
    put(&mut state, "Foot Soldier", 0, at(8, Surface));
    assert_eq!(price(&state), 7, "diagonal is not adjacent");
    put(&mut state, "Hounds of Ondaros", 1, at(4, Void));
    assert_eq!(price(&state), 5, "the corner itself");
    put(&mut state, "Cave Trolls", 0, at(9, Underground));
    settle(&mut state);
    assert_eq!(price(&state), 3, "underground");
    // A Megamoeba grows over 3, 8 and 9, so it is in both squares next to the corner.
    let amoeba = put(&mut state, "Megamoeba", 0, at(3, Surface));
    for sq in [8, 9] {
        act(&mut state, 0, Action::MoveUnit { unit_id: amoeba, dest: at(sq, Surface) });
        if state.has_pending_response() { act_on(&mut state, 0, |action| matches!(action, Action::ChooseMoveAttack { target: None, .. })); }
        unit_mut(&mut state, amoeba).tapped = false;
    }
    assert_eq!(sorcery_engine::ecs::geometry::occupied_squares(unit(&state, amoeba)), 1 << 3 | 1 << 8 | 1 << 9);
    assert_eq!(price(&state), 1, "once, not twice");
}
