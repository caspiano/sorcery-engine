//! Official FAQs for Golgor.
use crate::support::*;

/// FAQ, Golgor: "you must banish all minions at the targeted location with 2 or less power."
#[test]
fn it_banishes_every_weak_minion_at_the_location() {
    let mut state = realm();
    let golgor = put(&mut state, "Golgor", 0, at(7, Surface));
    let weak = [("Foot Soldier", 1), ("Wild Boars", 1), ("Eltham Townsfolk", 0)]
        .map(|(name, player)| put(&mut state, name, player, at(12, Surface)));
    let spared = [("Bosk Troll", 1, at(12, Surface)), ("Palliburrie Bats", 1, at(12, Underground)), ("Wild Boars", 1, at(13, Surface))]
        .map(|(name, player, place)| put(&mut state, name, player, place));
    act(&mut state, 0, Action::ActivateAbility {
        source_id: golgor, ability: Activation::Printed { slot: 0, target_sq: Some(12), target_unit: None },
    });
    assert!(!state.has_pending_response(), "there is no choice of minions");
    assert!(weak.iter().all(|&id| !alive(&state, id)));
    assert!(spared.iter().all(|&id| alive(&state, id)));
    assert_eq!(state.players[0].banished, [card("Eltham Townsfolk")]);
    assert!(state.players[1].banished.contains(&card("Wild Boars")));
}
