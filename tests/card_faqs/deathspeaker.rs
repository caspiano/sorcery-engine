//! Official FAQs for Deathspeaker, and for the other Avatars that share them.
use crate::support::*;
use sorcery_engine::engine::CastTarget;

/// Player 0's Deathspeaker, with these dead minions in player 1's cemetery.
fn realm_with_dead(names: &[&str]) -> GameState {
    let mut state = realm_for("Deathspeaker", "Sorcerer");
    state.players[1].cemetery = names.iter().map(|name| card(name)).collect();
    state
}

/// Player 0 casts a copy of the first card in player 1's cemetery.
fn speak(caster_id: u16, sq: u8) -> Action {
    Action::CastSpell { source: CastSource::BanishForCopy { owner: 1, index: 0 }, caster_id, target: CastTarget::minion(at(sq, Surface)) }
}

fn present(state: &GameState, name: &str) -> bool {
    state.units.iter().any(|unit| unit.card == card(name))
}

/// The copy is gone and left nothing in any zone, and the original is banished.
fn assert_released(state: &GameState, name: &str) {
    assert!(!present(state, name), "{name}");
    assert_eq!(state.players[1].banished.as_slice(), [card(name)]);
    for player in &state.players { assert!(!player.cemetery.contains(&card(name)), "{name}"); }
    assert!(!state.players[0].banished.contains(&card(name)), "{name}");
}

/// FAQ, Deathspeaker, on the threshold at Death's Door: "Yes. Only the casting cost is reduced to (0)."
#[test]
fn at_deaths_door_the_copy_is_free_but_still_needs_its_threshold() {
    let mut state = realm_with_dead(&["Apprentice Wizard"]);
    for sq in [3, 7, 11] { site(&mut state, sq, 0, "Valley"); }
    let me = avatar(&state, 0);
    let dying = unit_mut(&mut state, me);
    (dying.life, dying.deaths_door, dying.door_turn) = (0, true, 1);
    let mana = state.available_mana(0) as u8;
    assert!(state.pay_mana(0, mana));
    assert_eq!((state.available_mana(0), state.thresholds_of(0).air), (0, 0));
    assert!(!offers(&state, 0).contains(&speak(me, 1)), "no air");
    site(&mut state, 3, 0, "Spire");
    state.players[0].spellbook = [card("Zap!")].into_iter().collect();
    // The new site brings its own mana.
    let mana = state.available_mana(0) as u8;
    assert!(mana == 0 || state.pay_mana(0, mana));
    act(&mut state, 0, speak(me, 1));
    assert_eq!(state.players[0].hand.as_slice(), [card("Zap!")]);
    assert_released(&state, "Apprentice Wizard");
}

/// FAQ, Deathspeaker: "Deathrite only triggers when the minion dies, and the Deathspeaker's ability banishes the minion."
#[test]
fn banishing_the_copy_triggers_no_deathrite() {
    let mut state = realm_with_dead(&["Kettletop Leprechaun"]);
    state.players[0].atlas = [card("Valley")].into_iter().collect();
    let me = avatar(&state, 0);
    act(&mut state, 0, speak(me, 1));
    assert!(state.players[0].hand.is_empty());
    assert_released(&state, "Kettletop Leprechaun");

    // The Geistwood would make the Wizard's Genesis a Deathrite too.
    let mut state = realm_with_dead(&["Apprentice Wizard"]);
    site(&mut state, 1, 0, "The Geistwood");
    state.players[0].spellbook = ["Zap!"; 3].map(card).into_iter().collect();
    act(&mut state, 0, speak(me, 1));
    assert_eq!(state.players[0].spellbook.len(), 2, "Genesis only");
    assert_released(&state, "Apprentice Wizard");
    let wizard = put(&mut state, "Apprentice Wizard", 0, at(1, Surface));
    cast_magic(&mut state, "Zap!", Some(1), Some(wizard));
    assert_eq!(state.players[0].spellbook.len(), 1, "one that dies there does draw");
}

/// FAQ, Deathspeaker: "The token dies because of Bottomless Pit (interrupting the Deathspeaker's ability), Deathrite
/// resolves, then the token copy is banished like all tokens when it dies."
#[test]
fn a_copy_that_dies_as_it_enters_triggers_its_deathrite() {
    let mut state = realm_with_dead(&["Kettletop Leprechaun"]);
    site(&mut state, 1, 0, "Bottomless Pit");
    state.players[0].atlas = [card("Valley")].into_iter().collect();
    let me = avatar(&state, 0);
    act(&mut state, 0, speak(me, 1));
    assert_eq!(state.players[0].hand.as_slice(), [card("Valley")]);
    assert_released(&state, "Kettletop Leprechaun");
}

/// FAQ, Deathspeaker: "the minion is in the realm for a brief moment, so any passive abilities it has will be applied
/// during that window before it is banished."
#[test]
fn a_passive_ability_applies_before_the_copy_is_banished() {
    let mut state = realm_with_dead(&["Wicked Witch"]);
    let [near, far, sturdy] = [("Bosk Troll", 7), ("Bosk Troll", 14), ("Brown Bears", 7)].map(|(name, sq)| {
        let id = put(&mut state, name, 1, at(sq, Surface));
        unit_mut(&mut state, id).damage = 1;
        id
    });
    let me = avatar(&state, 0);
    act(&mut state, 0, speak(me, 6));
    assert!(!alive(&state, near), "with -2 power, 1 damage kills the Troll");
    assert!(alive(&state, far));
    assert_eq!((unit(&state, sturdy).damage, state.unit_power(unit(&state, sturdy))), (1, 4), "the Witch is gone again");
    assert_released(&state, "Wicked Witch");
}

/// FAQ, Deathspeaker: "Pay mana, meet threshold, banish it from the cemetery", the minion enters, its Genesis resolves,
/// and then "The minion is banished."
#[test]
fn the_copy_is_in_the_realm_until_its_genesis_has_resolved() {
    let mut state = realm_with_dead(&["Clamor of Harpies"]);
    let soldier = put(&mut state, "Foot Soldier", 1, at(8, Surface));
    let mana = state.available_mana(0);
    let me = avatar(&state, 0);
    act(&mut state, 0, speak(me, 6));
    assert_eq!(mana - state.available_mana(0), 4);
    assert!(present(&state, "Clamor of Harpies"), "while its Genesis waits for an answer");
    assert!(state.players[1].cemetery.is_empty());
    assert_eq!(state.players[1].banished.as_slice(), [card("Clamor of Harpies")]);
    act(&mut state, 0, Action::ChooseGenesisTarget { id: Some(soldier), at: Some(at(6, Surface)) });
    assert!(!alive(&state, soldier), "the Harpies strike it");
    assert_released(&state, "Clamor of Harpies");
}

/// FAQ, Deathspeaker: entering also triggers "Effects like Wayfaring Pilgrim, Giant Shark, Mariner's Curse, Bottomless
/// Pit, etc."
#[test]
fn other_effects_that_trigger_on_entering_also_resolve() {
    // Wayfaring Pilgrim, in a corner.
    let mut state = realm_with_dead(&["Wayfaring Pilgrim"]);
    let me = avatar(&state, 0);
    state.players[0].spellbook = [card("Zap!")].into_iter().collect();
    act(&mut state, 0, speak(me, 0));
    act(&mut state, 0, Action::ChooseDeck { deck: Some(DeckChoice::Spellbook) });
    assert_eq!(state.players[0].hand.as_slice(), [card("Zap!")]);
    assert_released(&state, "Wayfaring Pilgrim");

    // Giant Shark, in the same body of water.
    let mut state = realm_with_dead(&["Brown Bears"]);
    site(&mut state, 6, 0, "Pond");
    let shark = put(&mut state, "Giant Shark", 1, at(5, Underwater));
    act(&mut state, 0, speak(me, 6));
    let pursuit = offers(&state, 1)[0];
    assert!(matches!(pursuit, Action::Pursue { source_id, .. } if source_id == shark));
    act(&mut state, 1, pursuit);
    assert_eq!((unit(&state, shark).sq, unit(&state, shark).damage), (6, 4), "they fight before the Bears are banished");
    assert_released(&state, "Brown Bears");

    // Mariner's Curse, on a water site.
    let mut state = realm_with_dead(&["Brown Bears"]);
    cast_aura(&mut state, "Mariner's Curse", 5);
    assert!(state.players[0].hand.is_empty());
    act(&mut state, 0, speak(me, 5));
    assert_eq!((state.players[0].hand.as_slice(), state.auras.len()), ([card("Mariner's Curse")].as_slice(), 0));
    assert_released(&state, "Brown Bears");
}

/// FAQ, Deathspeaker, Enchantress, Sparkmage and Templar: "As long as you control the spellcaster, the game sees it as a
/// spell "((you))" cast, meaning the player."
#[test]
fn a_spell_cast_by_an_allied_spellcaster_counts_for_the_avatars_ability() {
    let setup = |name: &str| {
        let mut state = realm_for(name, "Sorcerer");
        let wizard = put(&mut state, "Apprentice Wizard", 0, at(6, Surface));
        (avatar(&state, 0), state, wizard)
    };
    let (_, mut state, wizard) = setup("Deathspeaker");
    state.players[1].cemetery = [card("Apprentice Wizard")].into_iter().collect();
    state.players[0].spellbook = [card("Zap!")].into_iter().collect();
    act(&mut state, 0, speak(wizard, 1));
    assert_eq!(state.players[0].hand.as_slice(), [card("Zap!")]);

    let (_, mut state, caster_id) = setup("Enchantress");
    cast_aura(&mut state, "Flood", 7);
    let flood = state.auras[0].id;
    hold(&mut state, 0, "Bosk Troll");
    act(&mut state, 0, Action::CastMinionWithCaster { hand_idx: 0, caster_id, sq: 1, region: Surface });
    act(&mut state, 0, Action::AnimateAura { aura_id: Some(flood) });
    assert!(alive(&state, flood), "the Flood is a minion now");

    let (me, mut state, caster_id) = setup("Sparkmage");
    let [first, second] = [7, 8].map(|sq| put(&mut state, "Ten-tonne Slug", 1, at(sq, Surface)));
    hold(&mut state, 0, "Arc Lightning");
    act(&mut state, 0, Action::CastMagic { hand_idx: 0, caster_id, target_sq: Some(7), target_unit: Some(first) });
    act(&mut state, 0, Action::ActivateAbility { source_id: me, ability: Activation::Printed { slot: 0, target_sq: Some(8), target_unit: None } });
    assert_eq!(unit(&state, second).damage, 2, "Arc Lightning has two air");

    let (_, mut state, caster_id) = setup("Templar");
    hold(&mut state, 0, "White Knight");
    let mana = state.available_mana(0);
    act(&mut state, 0, Action::CastMinionWithCaster { hand_idx: 0, caster_id, sq: 1, region: Surface });
    assert_eq!(mana - state.available_mana(0), 4);
}
