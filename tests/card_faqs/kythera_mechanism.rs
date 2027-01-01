//! Official FAQs for Kythera Mechanism.
use crate::support::*;

/// This player casts a Kythera Mechanism to their Avatar.
fn play_kythera(state: &mut GameState, player: u8) -> u16 {
    hold(state, player, "Kythera Mechanism");
    let unit_id = avatar(state, player);
    act(state, player, Action::CastCarriedArtifact { hand_idx: 0, unit_id });
    state.artifacts.iter().map(|artifact| artifact.id).max().unwrap()
}

/// The active player casts a Lightning Bolt at the two Slugs on square 12. Who picks the one it hits?
fn picks_the_target(state: &GameState, slugs: [u16; 2]) -> u8 {
    let mut state = state.clone();
    let player = state.active_player;
    hold(&mut state, player, "Lightning Bolt");
    let caster_id = avatar(&state, player);
    act(&mut state, player, Action::CastMagic { hand_idx: 0, caster_id, target_sq: Some(12), target_unit: None });
    let picker = state.action_player();
    assert_eq!(offers(&state, picker), slugs.map(|id| Action::ChooseRandomOutcome { outcome: id }));
    picker
}

/// FAQ, Kythera Mechanism, on two of them: "The most recently played one" takes precedence. If the older one is dropped and
/// picked back up: "No. Competing passive abilities are tracked based on when the card entered play."
#[test]
fn the_newest_one_rules_even_if_the_older_one_is_picked_up_again() {
    for first in [0, 1] {
        let second = 1 - first;
        let mut state = realm();
        for sq in 16..20 { site(&mut state, sq, 1, "Spire"); }
        let slugs = [(); 2].map(|()| put(&mut state, "Ten-tonne Slug", 0, at(12, Surface)));
        if first == 1 { pass_turn(&mut state); }
        let older = play_kythera(&mut state, first);
        assert_eq!(picks_the_target(&state, slugs), first);
        pass_turn(&mut state);
        play_kythera(&mut state, second);
        assert_eq!(picks_the_target(&state, slugs), second);
        pass_turn(&mut state);
        assert_eq!(picks_the_target(&state, slugs), second);
        let bearer = avatar(&state, first);
        act(&mut state, first, Action::Drop { unit_id: bearer, artifact_id: older });
        act(&mut state, first, Action::PickUp { unit_id: bearer, artifact_id: older });
        assert_eq!(picks_the_target(&state, slugs), second);
    }
}
