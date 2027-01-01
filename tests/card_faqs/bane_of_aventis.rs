//! Official FAQs for Bane of Aventis.
use crate::support::*;

/// FAQ, Bane of Aventis: "This change of control is indefinite, and will last even after those minions lose their Wards."
#[test]
fn it_keeps_the_minions_it_took_after_they_lose_their_wards() {
    let mut state = realm();
    let [taken, unwarded] = [0; 2].map(|_| put(&mut state, "Bosk Troll", 1, at(7, Surface)));
    unit_mut(&mut state, taken).ward = true;
    let bane = cast_minion(&mut state, "Bane of Aventis", at(6, Surface));
    assert_eq!([taken, unwarded].map(|id| unit(&state, id).controller), [0, 1]);
    pass_turn(&mut state);
    hold(&mut state, 1, "Zap!");
    let caster_id = avatar(&state, 1);
    act(&mut state, 1, Action::CastMagic { hand_idx: 0, caster_id, target_sq: Some(7), target_unit: Some(taken) });
    let troll = unit(&state, taken);
    assert_eq!((troll.ward, troll.damage, troll.controller), (false, 0, 0));
    pass_turn(&mut state);
    assert_eq!(unit(&state, taken).controller, 0);
    cast_magic(&mut state, "Disintegrate", None, Some(bane));
    assert!(!alive(&state, bane));
    assert_eq!(unit(&state, taken).controller, 0, "nor does it end when Bane of Aventis leaves");
}
