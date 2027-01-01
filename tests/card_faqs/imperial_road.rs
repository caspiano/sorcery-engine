//! Official FAQs for Imperial Road.
use crate::support::*;
use sorcery_engine::effects::HookKind;

/// FAQ, Imperial Road, on a Village played on the opponent's turn: "The genesis effect triggers, but you don't have any
/// mana available on your opponent's turn, so no."
#[test]
fn a_village_played_on_the_opponents_turn_has_no_mana_for_its_foot_soldier() {
    let soldiers = |state: &GameState| state.units.iter().filter(|unit| unit.card == card("Foot Soldier")).count();
    let village_of = |state: &GameState| state.sites[7].map(|site| (site.card, site.controller));
    let mut state = realm();
    void(&mut state, &[6, 7]);
    hold(&mut state, 0, "Imperial Road");
    hold(&mut state, 1, "Common Village");
    act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 6 });
    let mut trace = vec![];
    let village = Action::ChooseGenesisTarget { id: Some(0), at: Some(at(7, Surface)) };
    apply_action_with::<true, _>(&mut state, 1, village, &StaticScriptRegistry::build(), &mut trace).unwrap();
    assert!(trace.iter().any(|hit| hit.card == card("Common Village") && matches!(hit.hook_kind, HookKind::Genesis)), "it triggers");
    assert_eq!(village_of(&state), Some((card("Common Village"), 1)));
    assert!(offers(&state, 1).is_empty(), "no mana, so nothing to choose");
    assert_eq!((state.available_mana(1), soldiers(&state)), (0, 0));

    // On the player's own turn, the same Village takes the mana.
    let mut state = realm();
    void(&mut state, &[7]);
    hold(&mut state, 0, "Common Village");
    act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 7 });
    let mana = state.available_mana(0);
    act(&mut state, 0, Action::ChooseSiteGenesisToken { source_sq: 7, region: Some(Surface) });
    assert_eq!((state.available_mana(0), soldiers(&state)), (mana - 1, 1));
}
