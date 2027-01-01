//! Official FAQs for Frost Elemental.
use crate::support::*;

/// FAQ, Frost Elemental: "You may target an avatar with this Genesis ability, but since avatars cannot be disabled, it will have no effect."
#[test]
fn an_avatar_can_be_targeted_but_is_not_disabled() {
    let mut state = realm();
    let enemy = avatar(&state, 1);
    let soldier = put(&mut state, "Foot Soldier", 1, at(11, Surface));
    hold(&mut state, 0, "Frost Elemental");
    act(&mut state, 0, Action::CastMinion { hand_idx: 0, sq: 12, region: Surface });
    let target = |id| move |action: &Action| matches!(action, Action::ChooseGenesisTarget { id: Some(found), .. } if *found == id);
    let mut other = state.clone();
    act_on(&mut other, 0, target(soldier));
    assert!(unit(&other, soldier).is_disabled());

    act_on(&mut state, 0, target(enemy));
    assert!(!unit(&state, enemy).is_disabled());
    pass_turn(&mut state);
    act(&mut state, 1, Action::AvatarDrawSite);
}
