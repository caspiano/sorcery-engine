//! Official FAQs for Grigori Rasputin.
use crate::support::*;

/// The allies that player 0 can banish to cast Rasputin, and where he would appear.
fn offerings(state: &GameState) -> Vec<(u16, Loc)> {
    offers(state, 0).into_iter().filter_map(|action| match action {
        Action::CastByBanishment { ally, dest, .. } => Some((ally, dest)),
        _ => None,
    }).collect()
}

/// FAQ, Grigori Rasputin: "you can only choose an ally in the realm to be banished by Rasputin's ability."
#[test]
fn an_evil_card_in_the_hand_or_cemetery_cannot_be_banished() {
    let mut state = realm();
    state.players[0].cemetery.extend([card("Grigori Rasputin"), card("Hellhounds")]);
    hold(&mut state, 0, "Hellhounds");
    put(&mut state, "Hellhounds", 1, at(18, Surface));
    assert!(offerings(&state).is_empty());
    let ally = put(&mut state, "Hellhounds", 0, at(18, Surface));
    assert_eq!(offerings(&state), [(ally, at(18, Surface))]);
}

/// FAQ, Grigori Rasputin: the ally "may be anywhere and not limited to your own sites." "Rasputin gains the printed
/// power and abilities of the ally. Resolve Genesis abilities", and "finally, the Banished ally is actually removed".
#[test]
fn the_ally_stays_until_the_borrowed_genesis_has_resolved() {
    let mut state = realm();
    state.players[0].cemetery.push(card("Grigori Rasputin"));
    let imp = put(&mut state, "Vile Imp", 0, at(18, Surface));
    unit_mut(&mut state, imp).power_mod = 1;
    let enemy = put(&mut state, "Brown Bears", 1, at(19, Surface));
    act_on(&mut state, 0, |action| matches!(action, Action::CastByBanishment { ally, .. } if *ally == imp));
    let rasputin = named(&state, "Grigori Rasputin");
    assert_eq!((unit(&state, rasputin).sq, unit(&state, rasputin).region), (18, Surface));
    assert!(state.has_pending_response(), "the Imp's Genesis asks for a target");
    assert!(alive(&state, imp));
    assert!(state.players[0].banished.is_empty());
    act(&mut state, 0, Action::ChooseEntity { entity_id: Some(enemy) });
    assert_eq!(unit(&state, enemy).damage, 2);
    assert!(!state.has_pending_response());
    assert!(!alive(&state, imp));
    assert_eq!(state.players[0].banished, [card("Vile Imp")]);
    assert_eq!(state.unit_power(unit(&state, rasputin)), 4, "2 and the Imp's printed 2");
}
