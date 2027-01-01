//! Official FAQs for Blaze of Glory.
use crate::support::*;

/// Player 0 has infiltrated the Autumn Unicorn of player 1 on 5 and cast Blaze of Glory on it.
/// Beside it are a Lugbog Cat and a Skeleton of player 1, and minions of player 0 on 0.
fn glory(mine: &[&str]) -> (GameState, [u16; 3], Vec<u16>) {
    let mut state = realm();
    let theirs = [("Autumn Unicorn", 5), ("Lugbog Cat", 6), ("Skeleton", 10)].map(|(name, sq)| put(&mut state, name, 1, at(sq, Surface)));
    let mine = mine.iter().map(|name| put(&mut state, name, 0, at(0, Surface))).collect();
    let unicorn = theirs[0];
    cast_magic(&mut state, "Infiltrate", None, Some(unicorn));
    assert_eq!((unit(&state, unicorn).controller, unit(&state, unicorn).stealth), (0, true));
    cast_magic(&mut state, "Blaze of Glory", None, None);
    act(&mut state, 0, Action::ChooseUnit { unit_id: unicorn });
    (state, theirs, mine)
}

fn fight(target: u16) -> Action {
    Action::ChooseTarget { target_id: Some(target) }
}

/// FAQ, Blaze of Glory: "I choose to have it fight your Skeleton first, which breaks stealth, returning control of the Unicorn to you.
/// ... The Unicorn isn't done fighting yet because it still sees an enemy - the Bosk Troll! ... The Bosk Troll dies ... Then the Unicorn dies."
#[test]
fn a_minion_that_changes_sides_between_fights_fights_its_new_enemies() {
    let (mut state, [unicorn, cat, skeleton], mine) = glory(&["Bosk Troll"]);
    assert_eq!(offers(&state, 0), [fight(cat), fight(skeleton)], "the fights are not optional");
    act(&mut state, 0, fight(skeleton));
    assert_eq!([unicorn, skeleton, mine[0]].map(|id| alive(&state, id)), [false; 3]);
    assert_eq!(unit(&state, cat).damage, 0, "the Unicorn's own side again");
    assert_eq!(state.players[1].cemetery.as_slice(), [card("Autumn Unicorn")]);
    assert!(state.players[0].cemetery.contains(&card("Bosk Troll")));
}

/// FAQ, Blaze of Glory: "The caster of Blaze of Glory still chooses the order in which the fights happen. Note that the fights are not optional."
#[test]
fn the_caster_orders_the_fights_even_after_losing_control_of_the_ally() {
    let (mut state, [unicorn, cat, skeleton], mine) = glory(&["Bosk Troll", "Wild Boars"]);
    act(&mut state, 0, fight(skeleton));
    assert_eq!(unit(&state, unicorn).controller, 1);
    assert!(offers(&state, 1).is_empty());
    let offered = offers(&state, 0);
    assert_eq!((offered.len(), mine.iter().all(|&id| offered.contains(&fight(id)))), (2, true), "{offered:?}");
    act(&mut state, 0, fight(mine[1]));
    assert_eq!([unicorn, mine[0], mine[1], cat].map(|id| alive(&state, id)), [false, false, false, true]);
}
