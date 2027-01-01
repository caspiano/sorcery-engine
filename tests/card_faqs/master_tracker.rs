//! Official FAQs for Master Tracker.
use crate::support::*;

/// FAQ, Master Tracker: once it leaves, "a future enemy that arrives with Stealth" keeps it.
/// "But enemies that already lost Stealth won't regain it."
#[test]
fn stealth_lost_to_it_is_gone_but_later_arrivals_keep_theirs() {
    let mut state = realm();
    let before = put(&mut state, "Moss Troll", 0, at(6, Surface));
    let tracker = put(&mut state, "Master Tracker", 1, at(13, Surface));
    settle(&mut state);
    let during = cast_minion(&mut state, "Moss Troll", at(7, Surface));
    assert!(!unit(&state, before).stealth && !unit(&state, during).stealth);
    for _ in 0..2 { cast_magic(&mut state, "Zap!", Some(13), Some(tracker)); }
    assert!(!alive(&state, tracker));
    let after = cast_minion(&mut state, "Moss Troll", at(8, Surface));
    assert_eq!([before, during, after].map(|id| unit(&state, id).stealth), [false, false, true]);
}
