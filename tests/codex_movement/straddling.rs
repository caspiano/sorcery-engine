//! Codex, Oversized Units: "An oversized unit could simultaneously occupy both land and water sites, as well as void
//! squares if it had voidwalk."
//!
//! An effect judges each part of the unit by that part's own location. So every test here leaves the corners of a
//! Mountain Giant over a void in turn, and it can't matter which one.
use super::oversized::{below_ground, body, giant_at, parts};
use super::*;
use sorcery_engine::cards::Keywords;
use sorcery_engine::ecs::geometry::occupied_squares;
use sorcery_engine::engine::{Activation, AttackTarget, CastSource, CastTarget, MovementTarget, ResponseTarget, SiteTarget};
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

fn play(s: &mut GameState, name: &str, sq: u8) {
    s.sites[usize::from(sq)] = None;
    s.players[0].hand = vec![card(name)];
    let avatar = s.players[0].avatar_unit_id;
    unit_mut(s, avatar).tapped = false;
    act(s, 0, Action::AvatarPlaySite { hand_idx: 0, sq });
}

#[test]
fn a_genesis_reaches_minions_atop_nearby_sites_whichever_corner_is_over_a_void() {
    for (hole, board, giant) in straddling(1) {
        let after = |name: &str| {
            let mut s = board.clone();
            play(&mut s, name, 13);
            s
        };
        assert!(unit(&after("Silent Hills"), giant).silenced, "{hole}");
        assert!(after("Babbling Brook").unit_index(giant).is_none(), "{hole}: the void banishes it without Voidwalk");
        let s = after("Quagmire");
        assert!(s.unit_keywords(unit(&s, giant)).has(Keywords::IMMOBILE), "{hole}");
        // Beacon counts sites, and the void isn't one. The enemy Avatar stands on another.
        let atop = 1 + [7, 12].into_iter().filter(|&sq| sq != hole).count();
        let gained = after("Beacon").available_mana(0) - after("Valley").available_mana(0);
        assert_eq!(usize::from(gained), atop, "{hole}");
    }
}

#[test]
fn damage_to_minions_above_ground_reaches_a_giant_partly_over_a_void() {
    for (hole, board, giant) in straddling(1) {
        for (spell, damage) in [("Murder of Crows", 1), ("Hellfire", 2)] {
            let mut s = board.clone();
            cast_spell(&mut s, spell);
            assert_eq!(unit(&s, giant).damage, damage, "{spell}, {hole}");
        }
        for sq in giant_at(6).into_iter().filter(|&sq| sq != hole) {
            let mut s = board.clone();
            put(&mut s, "Root Spider", 0, below_ground(sq));
            settle(&mut s);
            assert!(s.unit_index(giant).is_none(), "Root Spider under {sq} disables its Voidwalk, {hole}");
        }
    }
}

#[test]
fn temple_of_moloch_takes_a_giant_partly_over_a_void() {
    for (hole, board, giant) in straddling(0) {
        for sq in giant_at(6).into_iter().filter(|&sq| sq != hole) {
            let mut s = board.clone();
            site(&mut s, sq, 0, "Temple of Moloch");
            act(&mut s, 0, Action::ActivateSite { sq, target: SiteTarget::Offering(giant) });
            assert!(s.unit_index(giant).is_none());
        }
    }
}

#[test]
fn a_false_idol_beside_any_corner_sees_a_giant_tap() {
    for (hole, mut s, giant) in straddling(0) {
        artifact(&mut s, "False Idol", 0, surface(18), None);
        // The Idol compares a minion with how it was after the last action, so take one first.
        let avatar = s.players[0].avatar_unit_id;
        act(&mut s, 0, Action::MoveUnit { unit_id: avatar, dest: surface(3) });
        act(&mut s, 0, Action::MoveUnit { unit_id: giant, dest: surface(5) });
        // Only the corner at 12 is near the Idol, and a void isn't on its level.
        assert_eq!(s.players[1].hand.len(), usize::from(hole != 12), "{hole}");
    }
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

/// Putrid Presence: "The subsurface of nearby sites can be attacked."
#[test]
fn putrid_presence_lets_a_buried_giant_attack_every_site_it_is_under() {
    for hole in giant_at(6) {
        let mut s = realm();
        for sq in 0..20 { site(&mut s, sq, 0, "Valley"); }
        let giant = put(&mut s, "Mountain Giant", 0, surface(5));
        unit_mut(&mut s, giant).extra_keywords.0 |= Keywords::VOIDWALK | Keywords::BURROWING | Keywords::SUBMERGE;
        unit_mut(&mut s, giant).region = Underground;
        put(&mut s, "Putrid Presence", 0, below_ground(13));
        for (sq, name) in [(7, "Valley"), (12, "Pond")] { site(&mut s, sq, 1, name); }
        s.sites[usize::from(hole)] = None;
        settle(&mut s);
        act(&mut s, 0, Action::MoveUnit { unit_id: giant, dest: below_ground(6) });
        // The attack was offered in a site's subsurface and then refused when it had another kind of ground.
        let attacked: Vec<u8> = s.actions(Player::P0).into_iter().filter_map(|action| {
            let Action::ChooseMoveAttack { target: Some(AttackTarget::SiteAt(sq)), .. } = action else { return None };
            act(&mut s.clone(), 0, action);
            Some(sq)
        }).collect();
        let expected: Vec<u8> = [7, 12].into_iter().filter(|&sq| sq != hole).collect();
        assert_eq!(attacked, expected, "{hole}");
    }
}

/// Codex: for an effect at a unit's location, "simply pick a single site or location they occupy".
#[test]
fn gift_of_the_frog_summons_to_the_chosen_part_of_a_giant() {
    for sq in giant_at(6) {
        let mut s = realm();
        let giant = put(&mut s, "Mountain Giant", 0, surface(6));
        s.players[0].hand = vec![card("Gift of the Frog")];
        let caster_id = s.players[0].avatar_unit_id;
        act(&mut s, 0, Action::CastMagic { hand_idx: 0, caster_id, target_sq: Some(sq), target_unit: Some(giant) });
        let frog = s.units.iter().find(|unit| unit.card == card("Frog")).unwrap();
        assert_eq!((frog.sq, frog.region), (sq, Surface));
    }
}

/// Blasphemy: "Each minion deals 1 damage to its site, destroys an artifact there, then taps."
#[test]
fn blasphemy_destroys_an_artifact_only_at_the_site_that_the_giant_damages() {
    for sq in giant_at(6) {
        let mut s = realm();
        let giant = put(&mut s, "Mountain Giant", 0, surface(6));
        artifact(&mut s, "Ruby Core", 0, surface(12), None);
        cast_spell(&mut s, "Blasphemy");
        act(&mut s, 0, Action::ChooseEntityAt { entity_id: giant, at: surface(sq) });
        assert_eq!(s.artifacts.is_empty(), sq == 12, "{sq}");
        assert!(unit(&s, giant).tapped);
    }
    // With a single site under it, there is nothing to pick. What it carries over the void isn't at that site.
    for carried_at in [surface(6), Loc { sq: 12, region: Void }] {
        let mut s = realm();
        let giant = put(&mut s, "Mountain Giant", 0, surface(6));
        unit_mut(&mut s, giant).extra_keywords.0 |= Keywords::VOIDWALK;
        for hole in [7, 11, 12] { s.sites[hole] = None; }
        artifact(&mut s, "Ruby Core", 0, carried_at, Some(giant));
        settle(&mut s);
        cast_spell(&mut s, "Blasphemy");
        assert_eq!(s.artifacts.is_empty(), carried_at == surface(6), "{carried_at:?}");
    }
}

/// FAQ, Selfsame Simulacrum: a larger copy "expands to its proper size" and "must continue to occupy the location that
/// was specified during casting".
#[test]
fn a_simulacrum_of_a_giant_expands_over_the_square_where_it_was_summoned() {
    let mut s = realm();
    let giant = put(&mut s, "Mountain Giant", 1, surface(6));
    s.players[0].hand = vec![card("Selfsame Simulacrum")];
    act(&mut s, 0, Action::CastMinion { hand_idx: 0, sq: 8, region: Surface });
    act(&mut s, 0, Action::ChooseEntity { entity_id: Some(giant) });
    let anchors: Vec<u8> = s.actions(Player::P0).into_iter().filter_map(|action| match action {
        Action::PlaceOversized { anchor_sq } => Some(anchor_sq),
        _ => None,
    }).collect();
    assert_eq!(anchors, [2, 3, 7, 8]);
    for anchor_sq in anchors {
        let mut s = s.clone();
        act(&mut s, 0, Action::PlaceOversized { anchor_sq });
        let copy = s.units.iter().find(|unit| unit.card == card("Mountain Giant") && unit.controller == 0).unwrap();
        assert_ne!(occupied_squares(copy) & 1 << 8, 0);
    }
}

/// Whirlwind pushes what is "atop sites in a two-by-two area", and the part that it pushes decides the direction.
#[test]
fn whirlwind_pushes_a_giant_that_has_only_one_corner_in_the_area() {
    let mut s = realm();
    let giant = put(&mut s, "Mountain Giant", 1, surface(6));
    s.players[0].hand = vec![card("Whirlwind")];
    // The area is 12, 13, 17 and 18, and only the corner at 12 is in it.
    let caster_id = s.players[0].avatar_unit_id;
    let anchors = [(true, 11), (false, 7)];
    for (clockwise, anchor) in anchors {
        let mut s = s.clone();
        act(&mut s, 0, Action::CastSpell {
            source: CastSource::Hand(0),
            caster_id,
            target: CastTarget::Movement(MovementTarget::Rotation { anchor: 12, clockwise }),
        });
        assert!(!s.has_pending_response(), "only one part can be pushed");
        assert_eq!(unit(&s, giant).sq, anchor, "clockwise {clockwise}");
    }
}

/// Magnetic Muzzle: "that player attaches it to a nearby minion".
#[test]
fn a_magnetic_muzzle_attaches_to_the_part_that_is_nearby() {
    for (hole, mut s, giant) in straddling(1) {
        let muzzle = artifact(&mut s, "Magnetic Muzzle", 0, surface(18), None);
        settle(&mut s);
        act(&mut s, 0, Action::EndTurn);
        let muzzle = s.artifacts.iter().find(|item| item.id == muzzle).unwrap();
        // Only the corner at 12 is near it, and a void isn't on its level.
        let held = (hole != 12).then_some((Some(giant), 12)).unwrap_or((None, 18));
        assert_eq!((muzzle.carried_by, muzzle.sq), held, "{hole}");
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

/// Codex: for an effect at a unit's location, "simply pick a single site or location they occupy".
#[test]
fn draco_corvus_lands_at_the_chosen_part_of_a_tapped_giant() {
    for (hole, mut s, giant) in straddling(1) {
        unit_mut(&mut s, giant).tapped = true;
        let draco = put(&mut s, "Draco Corvus", 0, surface(3));
        settle(&mut s);
        let offered: Vec<_> = s.actions(Player::P0).into_iter().filter_map(|action| match action {
            Action::ActivateAbility { source_id, ability: Activation::Printed { slot: 0, target_sq, target_unit } }
                if source_id == draco && target_unit == Some(giant) => target_sq,
            _ => None,
        }).collect();
        let sites: Vec<_> = giant_at(6).into_iter().filter(|&sq| sq != hole).collect();
        assert_eq!(offered, sites, "{hole}");
        for sq in sites {
            let mut s = s.clone();
            let ability = Activation::Printed { slot: 0, target_sq: Some(sq), target_unit: Some(giant) };
            act(&mut s, 0, Action::ActivateAbility { source_id: draco, ability });
            assert_eq!((unit(&s, draco).sq, unit(&s, draco).region), (sq, Surface), "{hole}");
        }
    }
}

/// Ball Lightning is safe for its caster only where it began, and a larger caster chooses that square.
#[test]
fn ball_lightning_spares_its_giant_caster_at_the_square_where_it_began() {
    let hits = [6, 7, 11, 12].map(|sq| {
        let mut s = realm();
        for sq in 0..20 { site(&mut s, sq, 0, "Spire"); }
        let giant = put(&mut s, "Mountain Giant", 0, surface(6));
        unit_mut(&mut s, giant).extra_keywords.0 |= Keywords::SPELLCASTER;
        // One enemy stands on each part of the Giant, where the ball can turn.
        for part in giant_at(6) { put(&mut s, "Foot Soldier", 1, surface(part)); }
        s.players[0].hand = vec![card("Ball Lightning")];
        act(&mut s, 0, Action::CastMagic { hand_idx: 0, caster_id: giant, target_sq: None, target_unit: None });
        act(&mut s, 0, Action::ChooseProjectileOrigin { sq });
        let directions = s.actions(Player::P0);
        directions.into_iter().map(|direction| {
            let mut s = s.clone();
            act(&mut s, 0, direction);
            s.actions(Player::P0).contains(&Action::ChooseProjectileHit { unit_id: giant })
        }).filter(|&hit| hit).count()
    });
    assert!(hits.iter().all(|&count| count == hits[0]), "{hits:?}");
}

/// Aria Wraith destroys "all artifacts and disabled minions nearby", and a Giant can carry an artifact at any corner.
#[test]
fn aria_wraith_destroys_a_carried_artifact_by_where_it_is_held() {
    for (hole, board, giant) in straddling(1) {
        for sq in giant_at(6).into_iter().filter(|&sq| sq != hole) {
            let mut s = board.clone();
            artifact(&mut s, "Ruby Core", 1, surface(sq), Some(giant));
            let wraith = put(&mut s, "Aria Wraith", 0, surface(13));
            unit_mut(&mut s, wraith).stealth = true;
            settle(&mut s);
            let ability = Activation::Printed { slot: 0, target_sq: None, target_unit: None };
            act(&mut s, 0, Action::ActivateAbility { source_id: wraith, ability });
            assert_eq!(s.artifacts.is_empty(), [7, 12].contains(&sq), "held at {sq}, {hole}");
        }
    }
}

/// Watery Grave: "Whenever an enemy drowns nearby, summon a Skeleton token atop that site."
#[test]
fn a_giant_drowns_at_the_site_that_floods_below_it() {
    for pond in giant_at(6) {
        let mut s = realm();
        for sq in 0..20 { site(&mut s, sq, 0, "Valley"); }
        site(&mut s, 13, 0, "Watery Grave");
        let giant = put(&mut s, "Mountain Giant", 1, surface(6));
        unit_mut(&mut s, giant).extra_keywords.0 |= Keywords::BURROWING;
        unit_mut(&mut s, giant).region = Underground;
        settle(&mut s);
        assert!(s.unit_index(giant).is_some());
        site(&mut s, pond, 0, "Pond");
        settle(&mut s);
        assert!(s.unit_index(giant).is_none(), "it can't submerge");
        let tokens: Vec<u8> = s.units.iter().filter(|unit| unit.card == card("Skeleton")).map(|unit| unit.sq).collect();
        let near: Vec<u8> = [pond].into_iter().filter(|sq| [7, 12].contains(sq)).collect();
        assert_eq!(tokens, near);
    }
}

/// Tide Naiads: "This site is flooded." The ground changes under a buried Giant as they arrive, and its artifact goes along.
#[test]
fn an_artifact_under_ground_follows_its_giant_into_a_site_that_floods() {
    let mut s = realm();
    for sq in 0..20 { site(&mut s, sq, 0, "Valley"); }
    let giant = put(&mut s, "Mountain Giant", 0, surface(6));
    unit_mut(&mut s, giant).extra_keywords.0 |= Keywords::BURROWING | Keywords::SUBMERGE;
    unit_mut(&mut s, giant).region = Underground;
    let core = artifact(&mut s, "Ruby Core", 0, below_ground(11), Some(giant));
    let naiads = put(&mut s, "Tide Naiads", 0, surface(10));
    settle(&mut s);
    act(&mut s, 0, Action::MoveUnit { unit_id: naiads, dest: surface(11) });
    let core = s.artifacts.iter().find(|item| item.id == core).unwrap();
    assert_eq!((core.carried_by, core.sq, core.region), (Some(giant), 11, sorcery_engine::grid::Region::Underwater));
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
