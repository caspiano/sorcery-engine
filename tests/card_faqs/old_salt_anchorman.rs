//! Official FAQs for Old Salt Anchorman.
use crate::support::*;
use sorcery_engine::engine::{SiteSelection, SlotOrder};

/// FAQ, Old Salt Anchorman: it doesn't stop "effects which cause an ally to take their own steps (e.g. Guile Sirens, Coy Nixie, Lure)".
#[test]
fn its_allies_still_take_their_own_steps_toward_a_lure() {
    for lure in ["Guile Sirens", "Coy Nixie", "Lure"] {
        let mut state = realm();
        let me = avatar(&state, 0);
        unit_mut(&mut state, me).sq = 0;
        let troll = put(&mut state, "Bosk Troll", 1, at(8, Surface));
        put(&mut state, "Old Salt Anchorman", 1, at(14, Surface));
        let source_id = put(&mut state, if lure == "Lure" { "Bosk Troll" } else { lure }, 0, at(7, Surface));
        match lure {
            "Lure" => cast_magic(&mut state, lure, None, None),
            "Coy Nixie" => act(&mut state, 0, Action::ActivateAbility {
                source_id, ability: Activation::Printed { slot: 0, target_sq: None, target_unit: Some(troll) },
            }),
            _ => {
                pass_turn(&mut state);
                act(&mut state, 1, Action::EndTurn);
                act(&mut state, 0, Action::OrderStartTargetedTrigger { source_id, target_id: troll });
            }
        }
        assert_eq!(unit(&state, troll).sq, 7, "{lure}");
    }
}

/// FAQ, Old Salt Anchorman: it protects from "forceful burrowing (e.g. Bury), submerge (e.g. Drown), and teleportation
/// (e.g. Chaos Twister)". "Yes, all of those effects are movement."
#[test]
fn its_allies_cannot_be_buried_drowned_or_blown_away() {
    for (spell, sq, moved) in [("Bury", 8, Some(Underground)), ("Drown", 9, Some(Underwater)), ("Chaos Twister", 8, None)] {
        for guarded in [false, true] {
            let mut state = realm();
            let knight = put(&mut state, "The Green Knight", 1, at(sq, Surface));
            unit_mut(&mut state, knight).extra_keywords.0 |= Keywords::BURROWING | Keywords::SUBMERGE;
            put(&mut state, if guarded { "Old Salt Anchorman" } else { "Bosk Troll" }, 1, at(14, Surface));
            cast_magic(&mut state, spell, None, Some(knight));
            let after = unit(&state, knight);
            if guarded {
                assert_eq!((after.sq, after.region, after.damage), (sq, Surface, 0), "{spell}");
            } else if let Some(region) = moved {
                assert_eq!((after.sq, after.region), (sq, region), "{spell}");
            } else {
                assert_eq!(after.damage, 5, "its power is 5, the average of 3 and 7");
            }
        }
    }
}

/// FAQ, Old Salt Anchorman: "your opponent can still rearrange sites, because that doesn't count as moving the units, just the sites."
#[test]
fn a_site_still_carries_its_allies_along() {
    for guarded in [false, true] {
        let setup = || {
            let mut state = realm();
            let troll = put(&mut state, "Cave Trolls", 1, at(8, Surface));
            put(&mut state, if guarded { "Old Salt Anchorman" } else { "Bosk Troll" }, 1, at(3, Surface));
            (state, troll)
        };
        let place = |state: &GameState, id| (unit(state, id).sq, unit(state, id).region);

        // Squares 7 and 8 change places. Earthquake then burrows what it can move, and the Anchorman stops that part.
        let (mut state, troll) = setup();
        cast_magic(&mut state, "Earthquake", None, None);
        let swap = SiteSelection::Permutation { anchor: 7, order: SlotOrder::new(&[1, 0, 2, 3]).unwrap() };
        act(&mut state, 0, Action::ChooseSites { sites: swap });
        assert_eq!([7, 8].map(|sq| state.sites[sq].unwrap().card), ["Valley", "Spire"].map(card));
        assert_eq!(place(&state, troll), (7, if guarded { Surface } else { Underground }));

        let (mut state, troll) = setup();
        let wanderers = cast_minion(&mut state, "Atlas Wanderers", at(7, Surface));
        act(&mut state, 0, Action::ChooseSiteGenesisTarget { source_sq: 7, target_sq: 8 });
        assert_eq!([7, 8].map(|sq| state.sites[sq].unwrap().card), ["Valley", "Spire"].map(card));
        assert_eq!((place(&state, troll), place(&state, wanderers)), ((7, Surface), (8, Surface)));
    }
}
