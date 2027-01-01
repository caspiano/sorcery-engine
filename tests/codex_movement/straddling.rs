//! Codex, Oversized Units: "An oversized unit could simultaneously occupy both land and water sites, as well as void
//! squares if it had voidwalk."
//!
//! An effect judges each part of the unit by that part's own location. So every test here leaves the corners of a
//! Mountain Giant over a void in turn, and it can't matter which one.
use super::oversized::{below_ground, body, giant_at, parts};
use super::*;
use sorcery_engine::cards::Keywords;
use sorcery_engine::engine::{Activation, CastSource, CastTarget, ResponseTarget};
use sorcery_engine::grid::Region::{Underground, Void};

/// A Giant on squares 6, 7, 11 and 12, with Voidwalk and a void under one of its corners.
fn straddling(owner: u8) -> impl Iterator<Item = (u8, GameState, u16)> {
    giant_at(6).into_iter().map(move |hole| {
        let mut s = realm();
        let giant = put(&mut s, "Mountain Giant", owner, surface(6));
        unit_mut(&mut s, giant).extra_keywords.0 |= Keywords::VOIDWALK;
        s.sites[usize::from(hole)] = None;
        if hole == 6 { unit_mut(&mut s, giant).region = Void; }
        settle(&mut s);
        (hole, s, giant)
    })
}

/// Dodge Roll: "An attacked ally may move to another adjacent location to evade the attack."
#[test]
fn dodge_roll_moves_a_giant_while_each_part_stays_in_its_region() {
    for (hole, mut s, giant) in straddling(1) {
        // The corner over the void can go to another void.
        s.sites[usize::from(hole) + 1] = None;
        if hole % 5 == 1 { s.sites[usize::from(hole) + 1] = Some(Site::played(card("Valley"), 0, hole + 1)); }
        for (sq, name) in [(15, "Pond"), (16, "Pond")] { site(&mut s, sq, 1, name); }
        settle(&mut s);
        let attacker = put(&mut s, "Foot Soldier", 0, surface(if hole == 11 { 12 } else { 11 }));
        s.players[1].hand.push(card("Dodge Roll"));
        let caster_id = s.players[1].avatar_unit_id;
        act(&mut s, 0, Action::AttackUnit { attacker_id: attacker, target_id: giant });
        act(&mut s, 1, Action::CastResponse { source: CastSource::Hand(0), caster_id, target: ResponseTarget::AttackedAlly });
        for action in s.actions(Player::P1) {
            let Action::Evade { dest: Some(dest) } = action else { continue };
            let mut next = s.clone();
            act(&mut next, 1, action);
            let Some(slot) = next.unit_index(giant) else { panic!("{hole}: {dest:?} killed the giant") };
            let voids = |s: &GameState, unit: &Unit| sorcery_engine::ecs::geometry::locations(s, unit).filter(|at| at.region == Void).count();
            assert_eq!(voids(&next, &next.units[slot]), 1, "{hole}: {dest:?}");
        }
    }
}

/// Codex: for a pull, "choose a single location the oversized unit occupies". The rest of it comes along.
#[test]
fn gloam_toads_drag_in_the_nearest_part_of_a_giant_whose_other_corner_is_over_a_void() {
    let mut s = realm();
    let giant = put(&mut s, "Mountain Giant", 1, surface(6));
    unit_mut(&mut s, giant).extra_keywords.0 |= Keywords::VOIDWALK;
    for sq in [6, 7, 8] { s.sites[sq] = None; }
    unit_mut(&mut s, giant).region = Void;
    let toads = put(&mut s, "Gloam Toads", 0, surface(13));
    settle(&mut s);
    let drag = Action::ActivateAbility {
        source_id: toads,
        ability: Activation::Printed { slot: 0, target_sq: None, target_unit: Some(giant) },
    };
    act(&mut s, 0, drag);
    let expected = giant_at(7).map(|sq| (sq, if sq < 9 { Void } else { Surface }));
    assert_eq!(parts(&s, giant), body(expected));
}

/// Swap: a large unit that is below stays below, whichever square takes its stored corner.
#[test]
fn swap_offers_a_buried_giant_every_place_around_the_other_target() {
    use sorcery_engine::engine::SwapTarget;
    // The soldier is at 14, so a corner over the void at 8 is the stored one. At 9 it's another.
    let places = [8, 9].map(|hole: u8| {
        let mut s = realm();
        for sq in 0..20 { site(&mut s, sq, 0, "Valley"); }
        for sq in [0, 1, 3, 4] { site(&mut s, sq, 0, ["Spire", "Pond"][usize::from(sq % 2)]); }
        let giant = put(&mut s, "Mountain Giant", 0, surface(6));
        unit_mut(&mut s, giant).extra_keywords.0 |= Keywords::BURROWING | Keywords::VOIDWALK | Keywords::SPELLCASTER;
        unit_mut(&mut s, giant).region = Underground;
        let other = put(&mut s, "Foot Soldier", 1, below_ground(14));
        unit_mut(&mut s, other).extra_keywords.0 |= Keywords::BURROWING;
        s.sites[usize::from(hole)] = None;
        settle(&mut s);
        s.players[0].hand = vec![card("Swap")];
        s.actions(Player::P0).into_iter().filter(|action| matches!(action, Action::CastSpellFrom {
            caster_id, target: CastTarget::Swap { first: SwapTarget::Minion { .. }, second: SwapTarget::Minion { .. } }, ..
        } if *caster_id == giant)).count()
    });
    assert!(places[0] > 0 && places.iter().all(|&count| count == places[0]), "{places:?}");
}
