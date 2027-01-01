//! Official FAQs for King of the Realm.
use crate::support::*;

/// FAQ, King of the Realm, on a Mortal with Deathrite: "The King's controller, since Deathrite triggers while the units are
/// technically still in the realm."
#[test]
fn his_player_gets_the_deathrite_of_an_enemy_mortal() {
    for king in [false, true] {
        let mut state = realm();
        let bitten = put(&mut state, "Bitten", 0, at(7, Surface));
        if king { put(&mut state, "King of the Realm", 1, at(12, Surface)); }
        settle(&mut state);
        // "Summon a Skeleton token here under your opponent's control."
        cast_magic(&mut state, "Lightning Bolt", Some(7), None);
        assert!(!alive(&state, bitten));
        assert_eq!(unit(&state, named(&state, "Skeleton")).controller, u8::from(!king), "King {king}");
    }
}

/// FAQ, King of the Realm, on the Genesis of a Mortal the opponent plays: "The player with the King gets the benefit, since
/// they control the Mortal as soon as it's in play."
#[test]
fn his_player_gets_the_genesis_of_a_mortal_the_opponent_plays() {
    for king in [false, true] {
        let mut state = realm();
        if king { put(&mut state, "King of the Realm", 1, at(12, Surface)); }
        let scholar = cast_minion(&mut state, "Apprentice Wizard", at(6, Surface));
        // "Genesis: Draw a spell."
        let drawn = [0, 1].map(|player: usize| state.players[player].hand.len());
        assert_eq!((unit(&state, scholar).controller, drawn), if king { (1, [0, 1]) } else { (0, [1, 0]) });
    }
}
