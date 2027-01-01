//! Official FAQs for Gnome Hollows.
use crate::support::*;
use sorcery_engine::grid::{Border, CardinalDirection};

/// FAQ, Gnome Hollows: "It's first summoned (enters the realm), then ongoing effects are applied (e.g. Crusade)."
#[test]
fn a_2_power_minion_may_be_summoned_there_even_if_it_then_grows() {
    for source in ["Crusade", "House Arn Bannerman"] {
        let mut state = realm();
        site(&mut state, 6, 0, "Gnome Hollows");
        if source == "Crusade" {
            cast_aura(&mut state, source, 6);
        } else {
            put(&mut state, source, 0, at(7, Surface));
        }
        hold(&mut state, 0, "Bosk Troll");
        assert!(!offers(&state, 0).contains(&Action::CastMinion { hand_idx: 0, sq: 6, region: Surface }), "it has 3 power");
        let boars = cast_minion(&mut state, "Wild Boars", at(6, Surface));
        assert_eq!((unit(&state, boars).sq, state.unit_power(unit(&state, boars))), (6, 3), "{source}");
    }
}

/// FAQ, Gnome Hollows and Grapple Shot: "Pull" requires each location entered to be closer to the destination. "Making
/// any detours wouldn't be getting closer", "so the unit cannot take that path."
#[test]
fn a_dragged_unit_does_not_go_around_an_obstacle() {
    for (obstacle, ally, arrives) in [
        ("Gnome Hollows", "Bosk Troll", false), ("Gnome Hollows", "Wild Boars", true),
        ("Wall of Ice", "Bosk Troll", false), ("Wall of Ice", "Cloud Spirit", true), ("none", "Bosk Troll", true),
    ] {
        let mut state = realm();
        match obstacle {
            "Gnome Hollows" => site(&mut state, 12, 0, obstacle),
            "Wall of Ice" => {
                hold(&mut state, 0, obstacle);
                let border = Border { square: 11, direction: CardinalDirection::East };
                act(&mut state, 0, Action::CastBorderAura { hand_idx: 0, border });
            }
            _ => {}
        }
        let ally_id = put(&mut state, ally, 0, at(10, Surface));
        let enemy = put(&mut state, "Brown Bears", 1, at(13, Surface));
        cast_magic(&mut state, "Grapple Shot", None, None);
        act(&mut state, 0, Action::ChooseUnit { unit_id: ally_id });
        act(&mut state, 0, Action::ChooseDirection { direction: CardinalDirection::East });
        let label = format!("{ally} against {obstacle}");
        assert_eq!(unit(&state, ally_id).sq, if arrives { 13 } else { 11 }, "{label}");
        let strike = Action::ChooseTarget { target_id: Some(enemy) };
        assert_eq!(offers(&state, 0).contains(&strike), arrives, "{label}");
        assert_eq!(state.has_pending_response(), arrives, "{label}");
    }
}

/// FAQ, Gnome Hollows and Megamoeba: "First, Megamoeba enters, then it grows in power immediately after entering."
#[test]
fn a_2_power_megamoeba_enters_and_then_grows_to_3() {
    let mut state = realm();
    for sq in [7, 8] {
        site(&mut state, sq, 0, "Gnome Hollows");
    }
    let amoeba = put(&mut state, "Megamoeba", 0, at(5, Surface));
    let power = |state: &GameState| state.unit_power(unit(state, amoeba));
    for (sq, grown) in [(6, 2), (7, 3)] {
        act(&mut state, 0, Action::MoveUnit { unit_id: amoeba, dest: at(sq, Surface) });
        assert_eq!(power(&state), grown);
        unit_mut(&mut state, amoeba).tapped = false;
    }
    let reaches = |sq| offers(&state, 0).contains(&Action::MoveUnit { unit_id: amoeba, dest: at(sq, Surface) });
    assert!(!reaches(8), "3 power can't enter the next Gnome Hollows");
    assert!(reaches(12));
}
