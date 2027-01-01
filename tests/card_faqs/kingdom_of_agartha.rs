//! Official FAQs for Kingdom of Agartha.
use crate::support::*;

/// FAQ, Kingdom of Agartha, active "whenever you have three earth affinity! It is not optional; it's a passive ability
/// that's always on while you have the necessary affinity."
#[test]
fn it_is_on_exactly_while_its_player_has_three_earth_affinity() {
    let mut state = realm();
    for sq in 0..15 { site(&mut state, sq, 0, ["Pond", "Wasteland"][usize::from(sq % 2)]); }
    for (sq, name) in [(13, "Kingdom of Agartha"), (7, "Valley")] { site(&mut state, sq, 0, name); }
    void(&mut state, &[1]);
    let own = put(&mut state, "Bosk Troll", 0, at(7, Surface));
    let enemy = put(&mut state, "Bosk Troll", 1, at(13, Surface));
    let burrow = |unit_id, sq| Action::MoveUnit { unit_id, dest: at(sq, Underground) };
    assert_eq!(state.thresholds_of(0).earth, 2);
    assert!(!offers(&state, 0).contains(&burrow(own, 7)));

    hold(&mut state, 0, "Valley");
    act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 1 });
    assert_eq!(state.thresholds_of(0).earth, 3);
    act(&mut state, 0, burrow(own, 7));
    pass_turn(&mut state);
    act(&mut state, 1, burrow(enemy, 13));
    pass_turn(&mut state);
    assert!(alive(&state, own) && alive(&state, enemy), "it is on in both turns, for both players");

    // Player 0 destroys the new Valley and is back to two, so both Trolls die underground.
    let razer = put(&mut state, "Bosk Troll", 0, at(1, Surface));
    cast_magic(&mut state, "Raze", Some(1), Some(razer));
    assert_eq!(state.thresholds_of(0).earth, 2);
    assert!(!alive(&state, own) && !alive(&state, enemy) && alive(&state, razer));
}
