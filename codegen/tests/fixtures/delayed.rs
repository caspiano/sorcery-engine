#[test]
fn composed_card_delayed_target_filter_and_order() {
    let mut state = realm("Dream-Quest");
    let soldier = veteran(&mut state, "Foot Soldier", 0, 5);
    let enemy = veteran(&mut state, "Foot Soldier", 1, 6);
    set_spellbook(
        &mut state,
        0,
        &["Firebolts", "Blink", "Apprentice Wizard", "Zap!", "Browse"],
    );
    cast(&mut state);
    assert!(!legal(&state, 0, pull(enemy)));
    choose(&mut state, 0, pull(soldier));
    assert!(disabled(&state, soldier));
    next_turn_of_player_zero(&mut state);
    choose(&mut state, 0, wake(soldier, true));
    let search = |name| Action::ChooseCard {
        card: Some(card(name)),
    };
    assert!(!legal(&state, 0, search("Blink")));
    choose(&mut state, 0, search("Apprentice Wizard"));
    assert!(state.players[0].hand.contains(&card("Apprentice Wizard")));
    assert_eq!(
        state.players[0].spellbook.as_slice(),
        ["Firebolts", "Blink", "Zap!", "Browse"].map(card)
    );
}
