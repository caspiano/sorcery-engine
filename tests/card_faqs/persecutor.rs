//! Official FAQs for Persecutor.
use crate::support::*;

fn ability(state: &GameState, target_sq: Option<u8>, target_unit: Option<u16>) -> Action {
    Action::ActivateAbility { source_id: avatar(state, 0), ability: Activation::Printed { slot: 0, target_sq, target_unit } }
}

fn brand(state: &GameState, id: u16) -> Action {
    ability(state, None, Some(id))
}

/// The squares he may step to.
fn steps(state: &GameState) -> Vec<u8> {
    offers(state, 0).into_iter().filter_map(|action| match action {
        Action::ActivateAbility { source_id, ability: Activation::Printed { target_sq: Some(sq), target_unit: None, .. } }
            if source_id == avatar(state, 0) => Some(sq),
        _ => None,
    }).collect()
}

/// FAQ, Persecutor: "No, you must choose only one option each turn."
#[test]
fn he_brands_or_steps_but_not_both_in_a_turn() {
    let mut start = realm_for("Persecutor", "Sorcerer");
    let demon = put(&mut start, "Greater Blood Demon", 1, at(12, Surface));
    let troll = put(&mut start, "Bosk Troll", 1, at(14, Surface));
    for first in [brand(&start, troll), ability(&start, Some(7), None)] {
        let mut state = start.clone();
        assert!(offers(&state, 0).contains(&brand(&state, demon)) && steps(&state) == [7]);
        act(&mut state, 0, first);
        assert!(steps(&state).is_empty(), "{first:?}");
        assert!(!offers(&state, 0).contains(&brand(&state, demon)) && !offers(&state, 0).contains(&brand(&state, troll)), "{first:?}");
        pass_turn(&mut state);
        pass_turn(&mut state);
        assert!(offers(&state, 0).contains(&brand(&state, troll)), "once on each turn");
        assert!(!steps(&state).is_empty(), "once on each turn");
    }
}

/// FAQ, Persecutor: "Branding does not target, and therefore you can choose minions in different regions and/or those with
/// Stealth. This can combo successfully with other cards that care about minions being Evil!"
///
/// FAQ, Persecutor, on Monks of Kobalsa: "you can still brand them, and your cards will still treat them as Evil."
#[test]
fn he_brands_enemies_in_other_regions_with_stealth_or_that_cannot_be_modified() {
    for (name, place, stealth) in [
        ("Cave Trolls", at(14, Underground), false),
        ("Coral-Reef Kelpie", at(13, Underwater), false),
        ("Phase Assassin", at(8, Void), false),
        ("Bosk Troll", at(14, Surface), true),
        ("Cave Trolls", at(14, Underground), true),
        ("Monks of Kobalsa", at(14, Surface), false),
    ] {
        let mut state = realm_for("Persecutor", "Sorcerer");
        void(&mut state, &[8]);
        let enemy = put(&mut state, name, 1, place);
        unit_mut(&mut state, enemy).stealth = stealth;
        let caster_id = avatar(&state, 0);
        hold(&mut state, 0, "Begone!");
        let begone = Action::CastMagic { hand_idx: 0, caster_id, target_sq: None, target_unit: Some(enemy) };
        assert!(!offers(&state, 0).contains(&begone), "{name} isn't Evil yet");
        let mark = brand(&state, enemy);
        act(&mut state, 0, mark);
        assert_eq!(unit(&state, enemy).stealth, stealth, "{name}");
        assert!(state.treats_as_evil(unit(&state, enemy), 0) && !state.treats_as_evil(unit(&state, enemy), 1), "only his player's cards");
        act(&mut state, 0, begone);
        assert!(!alive(&state, enemy), "{name}");
        assert_eq!(state.players[1].banished.as_slice(), [card(name)]);
    }
}

/// FAQ, Persecutor, on whether "closest Evil" only counts units in your region: "Yes! See Closest for more details."
#[test]
fn he_steps_toward_the_closest_evil_in_his_own_region() {
    let mut state = realm_for("Persecutor", "Sorcerer");
    put(&mut state, "Vile Imp", 1, at(3, Underground));
    assert!(steps(&state).is_empty(), "no Evil on the surface");
    put(&mut state, "Vile Imp", 1, at(0, Surface));
    assert_eq!(steps(&state), [1], "away from the nearer Imp underground");
    let imp = put(&mut state, "Vile Imp", 1, at(3, Surface));
    assert_eq!(steps(&state), [3], "the nearer one on the surface");
    let step = ability(&state, Some(3), None);
    act(&mut state, 0, step);
    assert_eq!(unit(&state, avatar(&state, 0)).sq, unit(&state, imp).sq);
}
