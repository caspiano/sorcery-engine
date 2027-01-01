//! Official FAQs for Bureau of Occult Control.
use crate::support::*;
use sorcery_engine::engine::CastTarget;
use sorcery_engine::grid::CardinalDirection;

/// Player 1 has a Bureau. Player 0 has this much mana and these cards in its cemetery.
fn taxed(first: &str, second: &str, mana: u16, cemetery: &[&str]) -> GameState {
    let mut state = realm_for(first, second);
    site(&mut state, 19, 1, "Bureau of Occult Control");
    set_mana(&mut state, mana);
    state.players[0].cemetery = cemetery.iter().map(|name| card(name)).collect();
    state
}

fn set_mana(state: &mut GameState, mana: u16) {
    let spare = state.available_mana(0) - mana;
    assert!(state.pay_mana(0, spare as u8));
}

fn from_cemetery(state: &GameState) -> Action {
    Action::CastCemeteryMagic { cemetery_idx: 0, caster_id: avatar(state, 0) }
}

/// Player `player`'s Deathspeaker casts a copy of the first card in `owner`'s cemetery.
fn speak(state: &GameState, player: u8, owner: u8, sq: u8) -> Action {
    Action::CastSpell {
        source: CastSource::BanishForCopy { owner, index: 0 },
        caster_id: avatar(state, player),
        target: CastTarget::minion(at(sq, Surface)),
    }
}

/// FAQ, Bureau of Occult Control and Wormelow Tump: "You still have to pay the Bureau tax! The cards themselves are not being affected"
#[test]
fn a_cemetery_protected_by_wormelow_tump_is_still_taxed() {
    for (mana, pays) in [(2, false), (3, true)] {
        let mut state = taxed("Sorcerer", "Deathspeaker", mana, &["Ghostfire", "Bosk Troll"]);
        site(&mut state, 0, 0, "Wormelow Tump");
        // The Tump works: an opponent's Deathspeaker can't banish the Troll, until the Tump is gone.
        let mut theirs = state.clone();
        theirs.active_player = 1;
        theirs.players[0].cemetery = [card("Bosk Troll")].into_iter().collect();
        let steal = speak(&theirs, 1, 0, 16);
        assert!(!offers(&theirs, 1).contains(&steal));
        site(&mut theirs, 0, 0, "Valley");
        assert!(offers(&theirs, 1).contains(&steal));

        // Ghostfire costs its owner (1), and (2) for the Bureau.
        let cast = from_cemetery(&state);
        assert_eq!(offers(&state, 0).contains(&cast), pays, "{mana} mana");
        if pays {
            act(&mut state, 0, cast);
            assert_eq!(state.available_mana(0), 0);
        }
    }
}

/// FAQ, Bureau of Occult Control: "You must pay the (2) before even casting the spell, as a separate cost.
/// Once you actually cast it, you resolve the effect normally and your access tax has already been paid."
#[test]
fn ghostfire_from_the_cemetery_pays_first_and_is_then_banished() {
    let shoot = Action::ChooseDirection { direction: CardinalDirection::North };
    let mut state = taxed("Sorcerer", "Sorcerer", 2, &["Ghostfire"]);
    assert!(!offers(&state, 0).contains(&from_cemetery(&state)), "(1) is enough for the spell, but not for the tax");
    state.gain_mana(0, 1);
    let cast = from_cemetery(&state);
    act(&mut state, 0, cast);
    assert_eq!(state.available_mana(0), 0, "paid before the spell does anything");
    assert!(!offers(&state, 0).iter().any(|action| matches!(action, Action::ChoosePayment { .. })));
    act(&mut state, 0, shoot);
    assert!(!state.has_pending_response(), "no second chance to refuse the banishment");
    assert_eq!(state.players[0].banished, [card("Ghostfire")]);
    assert!(state.players[0].cemetery.is_empty());

    // From hand it costs (1). Putting it in the cemetery is free.
    let mut state = taxed("Sorcerer", "Sorcerer", 1, &[]);
    cast_magic(&mut state, "Ghostfire", None, None);
    act(&mut state, 0, shoot);
    assert_eq!(state.available_mana(0), 0);
    assert_eq!(state.players[0].cemetery.as_slice(), [card("Ghostfire")]);
}

/// FAQ, Bureau of Occult Control: "Deathspeaker must pay (2) to use his ability, even if on Death's Door, as this is not
/// an increase to the cost of the ability but a separate cost which must be paid in advance."
#[test]
fn a_deathspeaker_at_deaths_door_still_pays_two() {
    for (bureau, mana, pays) in [(false, 0, true), (true, 1, false), (true, 2, true)] {
        let mut state = taxed("Deathspeaker", "Sorcerer", mana, &["Bosk Troll"]);
        if !bureau { site(&mut state, 19, 1, "Spire"); }
        let own = avatar(&state, 0);
        let own = unit_mut(&mut state, own);
        (own.life, own.deaths_door, own.door_turn) = (0, true, 1);
        let cast = speak(&state, 0, 0, 7);
        assert_eq!(offers(&state, 0).contains(&cast), pays, "Bureau {bureau}, {mana} mana");
        if pays {
            act(&mut state, 0, cast);
            assert_eq!(state.available_mana(0), 0);
            assert_eq!(state.players[0].banished, [card("Bosk Troll")]);
        }
    }
}

/// FAQ, Bureau of Occult Control: "It will not be reduced by effects that reduce casting cost (e.g. [[Mix Aer]])"
#[test]
fn mix_aer_reduces_the_spell_but_not_the_tax() {
    // Recurring Specter costs (2). Mix Aer would have (1) left over.
    for (mana, pays) in [(1, false), (2, true)] {
        let mut state = taxed("Sorcerer", "Sorcerer", mana, &["Recurring Specter"]);
        let own = avatar(&state, 0);
        let source_id = artifact(&mut state, "Mix Aer", 0, at(2, Surface), Some(own));
        let ability = Activation::Printed { slot: 0, target_sq: None, target_unit: None };
        act(&mut state, 0, Action::ActivateAbility { source_id, ability });
        let cast = Action::CastCemeteryMinion { cemetery_idx: 0, sq: 7, region: Surface };
        assert_eq!(offers(&state, 0).contains(&cast), pays, "{mana} mana");
        if pays {
            act(&mut state, 0, cast);
            assert_eq!(state.available_mana(0), 0);
            assert_eq!(unit(&state, named(&state, "Recurring Specter")).sq, 7);
        }
    }
}
