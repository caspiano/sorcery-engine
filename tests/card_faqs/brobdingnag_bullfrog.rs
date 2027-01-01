//! Official FAQs for Brobdingnag Bullfrog.
use crate::support::*;
use sorcery_engine::engine::{CastTarget, Picks, SiteTarget, SwapTarget};

/// Player 0 casts a Bullfrog on 6, and it swallows a tapped Ghoul of `player`. Another Ghoul of player 1 is there too.
fn swallowed(player: u8) -> (GameState, [u16; 3]) {
    let mut state = realm();
    site(&mut state, 6, 0, "River Rapids");
    let ghoul = put(&mut state, "Ghoul", player, at(6, Surface));
    unit_mut(&mut state, ghoul).tapped = true;
    let frog = cast_minion(&mut state, "Brobdingnag Bullfrog", at(6, Surface));
    let free = put(&mut state, "Ghoul", 1, at(6, Surface));
    assert!(in_belly(&state, ghoul, frog));
    (state, [frog, ghoul, free])
}

fn in_belly(state: &GameState, ghoul: u16, frog: u16) -> bool {
    unit(state, ghoul).carried_by == Some(frog) && unit(state, ghoul).sq == unit(state, frog).sq && unit(state, ghoul).is_disabled()
}

/// Every position in which the play can end, whatever the players choose.
fn endings(state: &GameState) -> Vec<GameState> {
    if !state.has_pending_response() { return vec![state.clone()]; }
    (0..2).flat_map(|player| offers(state, player).into_iter().map(move |action| (player, action))).flat_map(|(player, action)| {
        let mut next = state.clone();
        act(&mut next, player, action);
        endings(&next)
    }).collect()
}

/// Every ending of a forced movement at the Bullfrog's site, with the ids of the Bullfrog, the swallowed Ghoul and the free one.
fn pushed(name: &str) -> (Vec<GameState>, [u16; 3]) {
    let (mut state, ids) = swallowed(1);
    if name != "River Rapids" {
        cast_magic(&mut state, name, Some(if name == "Riptide" { 5 } else { 6 }), None);
        return (endings(&state), ids);
    }
    let pushes = offers(&state, 0).into_iter().filter(|action| matches!(action, Action::ActivateSite { sq: 6, target: SiteTarget::Move { .. } }));
    (pushes.flat_map(|action| { let mut next = state.clone(); act(&mut next, 0, action); endings(&next) }).collect(), ids)
}

/// FAQ, Brobdingnag Bullfrog: "non-teleportation, forced movement effects can't move the swallowed minion away from the Bullfrog.
/// For example, ... River Rapids, Riptide, or Scatter would not."
#[test]
fn a_push_or_pull_cannot_take_the_swallowed_minion() {
    for name in ["River Rapids", "Riptide", "Scatter"] {
        let (ends, [frog, ghoul, free]) = pushed(name);
        assert!(ends.iter().filter(|end| unit(end, frog).sq == 6).all(|end| in_belly(end, ghoul, frog)), "{name}");
        assert!(ends.iter().any(|end| unit(end, free).sq != 6), "{name} moves a minion that isn't swallowed");
    }
}

/// FAQ, Brobdingnag Bullfrog: "forced movement effects can't move the swallowed minion away from the Bullfrog."
/// Codex, Carrying Artifacts: "If a unit is forcefully moved, anything they're carrying moves with them."
#[test]
fn a_bullfrog_that_is_pushed_or_pulled_keeps_the_swallowed_minion() {
    let lost: Vec<_> = ["River Rapids", "Riptide", "Scatter"].into_iter().filter(|name| {
        let (ends, [frog, ghoul, _]) = pushed(name);
        let mut moved = ends.iter().filter(|end| unit(end, frog).sq != 6).peekable();
        assert!(moved.peek().is_some(), "{name} moves the Bullfrog");
        !moved.all(|end| in_belly(end, ghoul, frog))
    }).collect();
    assert!(lost.is_empty(), "the swallowed minion is left behind by {lost:?}");
}

/// FAQ, Brobdingnag Bullfrog: "Blink or Swap would allow the minion to escape" and
/// "If the swallowed minion is teleported away somehow, does it lose Disabled?" "Yes."
#[test]
fn a_teleport_frees_the_swallowed_minion_and_it_is_no_longer_disabled() {
    for name in ["Blink", "Swap"] {
        let (mut state, [frog, ghoul, _]) = swallowed(if name == "Blink" { 0 } else { 1 });
        let dest = at(12, Surface);
        if name == "Blink" {
            cast_magic(&mut state, name, None, None);
            act(&mut state, 0, Action::Teleport { unit_id: ghoul, dest });
            act(&mut state, 0, Action::DrawChoice { deck: DeckChoice::Spellbook });
        } else {
            let other = put(&mut state, "Bosk Troll", 0, dest);
            hold(&mut state, 0, name);
            let [first, second] = [(ghoul, at(6, Surface)), (other, dest)].map(|(unit_id, at)| SwapTarget::Minion { unit_id, at, placement: None });
            let caster_id = avatar(&state, 0);
            act_on(&mut state, 0, |action| [(first, second), (second, first)].iter().any(|&(first, second)|
                *action == Action::CastSpell { source: CastSource::Hand(0), caster_id, target: CastTarget::Swap { first, second } }));
        }
        let escaped = unit(&state, ghoul);
        assert_eq!((escaped.sq, escaped.carried_by, escaped.is_disabled()), (12, None, false), "{name}");
        assert_eq!(unit(&state, frog).sq, 6);
    }
}

/// FAQ, Brobdingnag Bullfrog: "Does the swallowed minion untap? Is it still in the realm? Can it be attacked?" "Yes."
#[test]
fn the_swallowed_minion_untaps_and_can_be_attacked_in_the_realm() {
    let (mut state, [frog, ghoul, _]) = swallowed(1);
    assert!(unit(&state, ghoul).tapped);
    pass_turn(&mut state);
    assert!(!unit(&state, ghoul).tapped && in_belly(&state, ghoul, frog));
    pass_turn(&mut state);
    let troll = put(&mut state, "Bosk Troll", 0, at(6, Surface));
    act(&mut state, 0, Action::AttackUnit { attacker_id: troll, target_id: ghoul });
    act(&mut state, 1, Action::Defend { units: Picks::NONE });
    assert!(!alive(&state, ghoul));
    assert_eq!(state.players[1].cemetery.as_slice(), [card("Ghoul")]);
    assert_eq!(unit(&state, troll).damage, 0, "a disabled minion doesn't strike back");
}
