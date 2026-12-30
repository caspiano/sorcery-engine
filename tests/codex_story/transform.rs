use super::*;
use sorcery_engine::cards::Keywords;
use sorcery_engine::effects::conjure_artifact_for;

fn shapeshift(state: &mut GameState, id: u16, into: &str) {
    state.players[0].spellbook.push(card(into));
    cast(state, "Shapeshift", None, None);
    play(
        state,
        Action::ChooseGenesisTarget {
            id: Some(id),
            at: None,
        },
    );
    play(
        state,
        Action::ChooseCard {
            card: Some(card(into)),
        },
    );
    assert_eq!(unit(state, id).card, card(into));
}

// Codex, Transform. A new form replaces printed characteristics. A grant
// and the age of the object outlast the change. Genesis does not fire.
#[test]
fn shapeshift_replaces_printed_flight_but_keeps_grants_and_the_turn_of_entry() {
    for fresh in [false, true] {
        for granted in [false, true] {
            let mut state = realm();
            let old = if granted {
                "Bosk Troll"
            } else {
                "Plumed Pegasus"
            };
            let id = veteran(&mut state, old, 0, 7);
            if fresh {
                unit_mut(&mut state, id).entered_turn = state.turn;
            }
            if granted {
                cast(&mut state, "Power of Flight", None, Some(id));
            }
            assert!(
                state
                    .unit_keywords(unit(&state, id))
                    .has(Keywords::AIRBORNE)
            );
            let water = state.terrain_masks().water;
            shapeshift(&mut state, id, "Great Old One");
            let changed = unit(&state, id);
            let keywords = state.unit_keywords(changed);
            assert_eq!(state.unit_power(changed), 16);
            assert!(keywords.has(Keywords::SUBMERGE));
            assert_eq!(keywords.has(Keywords::AIRBORNE), granted);
            assert_eq!(state.terrain_masks().water, water);
            assert!(state.players[0].banished.contains(&card(old)));
            assert_eq!(state.actions(0).contains(&step(id, 8)), !fresh);
        }
    }
}

#[test]
fn transforming_neither_retriggers_entry_keywords_nor_loses_existing_marks() {
    for form in ["Band of Thieves", "Sacred Stag"] {
        for flags in 0..4 {
            let mut state = realm();
            let id = veteran(&mut state, "Bosk Troll", 0, 7);
            let original = unit_mut(&mut state, id);
            original.tapped = true;
            original.damage = 1;
            original.stealth = flags & 1 != 0;
            original.ward = flags & 2 != 0;
            conjure_artifact_for(&mut state, "Bull Whip", 0, 7, Region::Surface, Some(id));
            shapeshift(&mut state, id, form);
            let changed = unit(&state, id);
            assert_eq!((changed.owner, changed.controller), (0, 0));
            assert_eq!((changed.tapped, changed.damage), (true, 1));
            assert_eq!(
                (changed.stealth, changed.ward),
                (flags & 1 != 0, flags & 2 != 0),
                "{form}"
            );
            assert_eq!(state.artifacts[0].carried_by, Some(id));
        }
    }
}

#[test]
fn becoming_evil_clears_the_ward_but_preserves_the_stealth_mark() {
    let mut state = realm();
    let id = veteran(&mut state, "Band of Thieves", 0, 7);
    unit_mut(&mut state, id).ward = true;
    assert!(unit(&state, id).stealth);
    shapeshift(&mut state, id, "Great Old One");
    assert!(unit(&state, id).stealth);
    assert!(!unit(&state, id).ward);
}

// Codex, Spellbook. A transformed atlas card still cannot be shuffled
// into the spellbook. Ignore that effect without extracting the minion.
#[test]
fn cast_into_exile_cannot_shuffle_an_awakened_site_into_the_spellbook() {
    let mut state = realm();
    for sq in 0..8 {
        site(&mut state, "Stream", 0, sq);
    }
    let card_id = card("Island Leviathan");
    site(&mut state, "Island Leviathan", 0, 0);
    play(&mut state, Action::TransformSite { sq: 0 });
    let id = state.units.iter().find(|u| u.card == card_id).unwrap().id;
    play(&mut state, step(id, 1));
    let before = state.players[0].spellbook.clone();
    cast(&mut state, "Cast into Exile", None, Some(id));
    assert_eq!(state.players[0].spellbook, before);
    assert_eq!(unit(&state, id).physical_card(), card_id);
    assert!(state.players[0].cemetery.contains(&card("Cast into Exile")));
}
