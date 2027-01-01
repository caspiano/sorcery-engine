//! Official FAQs for Sir Morien.
use crate::support::*;
use sorcery_engine::grid::CardinalDirection::{East, North, South, West};

/// FAQ, Sir Morien: "Can enemy projectiles be shot from Morien's location?" "No, Morien cuts them down immediately"
#[test]
fn enemy_projectiles_cannot_be_shot_from_his_location() {
    for owner in [0, 1] {
        for (direction, sq) in [(North, 12), (East, 8), (South, 2), (West, 6)] {
            let mut state = realm();
            let me = avatar(&state, 0);
            unit_mut(&mut state, me).sq = 0;
            let morien = put(&mut state, "Sir Morien", owner, at(7, Surface));
            let archers = put(&mut state, "Belmotte Longbowmen", 0, at(7, Surface));
            let target = put(&mut state, "Ten-tonne Slug", 1, at(sq, Surface));
            let shoot = Action::ShootRanged { unit_id: archers, direction };
            // Player 0 shoots. Their own Morien lets the shot out, and the opponent's stops it if it may be taken at all.
            if owner == 0 || offers(&state, 0).contains(&shoot) { act(&mut state, 0, shoot); }
            assert!(!state.has_pending_response());
            let damage = [morien, archers, target].map(|id| unit(&state, id).damage);
            assert_eq!(damage, [0, 0, if owner == 0 { 3 } else { 0 }], "{direction:?}, player {owner}'s Morien");
        }
    }
}
