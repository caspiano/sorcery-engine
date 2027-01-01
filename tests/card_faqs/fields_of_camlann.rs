//! Official FAQs for Fields of Camlann.
use crate::support::*;
use sorcery_engine::engine::WardBearer;

/// FAQ, Fields of Camlann: "The non-active player chooses a minion, then the active player chooses a minion. Then all other
/// minions are killed. The non-active player resolves any triggered abilities (like deathrite), and finally the active
/// player resolves their triggered abilities." A Sacred Stag's Deathrite is "You may Ward this site."
#[test]
fn the_non_active_player_chooses_first_and_resolves_deathrites_first() {
    let mut state = realm();
    void(&mut state, &[7]);
    let minions = [(0, 5, 6), (1, 15, 16)].map(|(player, kept, killed)| {
        [put(&mut state, "Bosk Troll", player, at(kept, Surface)), put(&mut state, "Sacred Stag", player, at(killed, Surface))]
    });
    // A Ward would save the Stags.
    for [_, killed] in minions { unit_mut(&mut state, killed).ward = false; }
    hold(&mut state, 0, "Fields of Camlann");
    act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 7 });
    for player in [1, 0] {
        assert_eq!(state.action_player(), player);
        assert!(offers(&state, 1 - player).is_empty());
        let [kept, killed] = minions[usize::from(player)];
        assert_eq!(offers(&state, player), [kept, killed].map(|id| Action::ChooseEntity { entity_id: Some(id) }));
        assert!(minions.iter().flatten().all(|&id| alive(&state, id)), "nothing dies before both have chosen");
        act(&mut state, player, Action::ChooseEntity { entity_id: Some(kept) });
    }
    for (player, sq) in [(1, 16), (0, 6)] {
        for [kept, killed] in minions { assert!(alive(&state, kept) && !alive(&state, killed)); }
        assert_eq!(state.action_player(), player);
        assert!(offers(&state, 1 - player).is_empty());
        act(&mut state, player, Action::ChooseWard { bearer: Some(WardBearer::Site(sq)) });
        assert!(state.sites[usize::from(sq)].unwrap().ward);
    }
    assert!(!state.has_pending_response());
}
