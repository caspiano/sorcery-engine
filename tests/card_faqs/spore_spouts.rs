//! Official FAQs for Spore Spouts.
use crate::support::*;

/// FAQ, Spore Spouts: "You check at the time of casting, before the minion enters the realm. This means that you can summon
/// a Vengeful Heir to any site, even if it enters the realm as a minion which would be too large"
#[test]
fn power_is_checked_as_the_minion_is_cast() {
    let mut state = realm();
    void(&mut state, &[14]);
    state.players[0].cemetery.push(card("Sir Pellinore"));
    let far = Action::CastMinion { hand_idx: 0, sq: 18, region: Surface };
    hold(&mut state, 0, "Vengeful Heir");
    assert!(!offers(&state, 0).contains(&far), "18 is the opponent's site");

    hold(&mut state, 0, "Spore Spouts");
    act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 14 });
    hold(&mut state, 0, "Sir Pellinore");
    assert!(!offers(&state, 0).contains(&far), "Sir Pellinore himself is 5/3");
    hold(&mut state, 0, "Vengeful Heir");
    act(&mut state, 0, far);
    act(&mut state, 0, Action::ChooseCemeteryCard { card: Some(CemeteryCard { owner: 0, index: 0 }) });
    let heir = named(&state, "Sir Pellinore");
    assert_eq!((unit(&state, heir).sq, state.unit_attack(unit(&state, heir)), state.unit_defence(unit(&state, heir))), (18, 5, 3));
    assert_eq!(state.players[0].banished, [card("Sir Pellinore")]);
}
