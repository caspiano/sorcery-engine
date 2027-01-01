use sorcery_engine::session::Player;
use super::*;
use sorcery_engine::cards::Keywords;
use sorcery_engine::ecs::geometry::{locations, occupied_squares, overlaps_area};
use sorcery_engine::engine::{CardinalDirection, FootprintRotation, SiteTarget};
use sorcery_engine::grid::{
    Region::{Underground, Underwater, Void},
    adjacent_area, nearby_mask,
};
use std::collections::BTreeSet;

fn mask(squares: &[u8]) -> u32 {
    squares.iter().fold(0, |seen, &sq| seen | (1 << sq))
}

fn giant_at(anchor: u8) -> [u8; 4] {
    [anchor, anchor + 1, anchor + 5, anchor + 6]
}

// Codex, Normal Size and Oversized Units.
#[test]
fn ordinary_entities_have_one_location_and_the_giant_has_four() {
    for sq in 0..20 {
        let mut s = realm();
        let avatar = s.players[0].avatar_unit_id;
        unit_mut(&mut s, avatar).sq = sq;
        let minion = put(&mut s, "Foot Soldier", 0, surface(sq));
        let bow = artifact(&mut s, "Fail-not Bow", 0, surface(sq), Some(minion));
        for id in [avatar, minion, bow] {
            assert_eq!(
                s.realm.entity(id.try_into().unwrap()).unwrap().squares(),
                1 << sq
            );
        }
        for id in [avatar, minion] {
            assert!(locations(&s, unit(&s, id)).eq([surface(sq)]));
        }
        if sq < 15 && sq % 5 < 4 {
            let giant = put(&mut s, "Mountain Giant", 1, surface(sq));
            let parts = giant_at(sq);
            assert_eq!(occupied_squares(unit(&s, giant)), mask(&parts));
            for origin in 0u8..20 {
                let adjacent = parts.iter().any(|&part| {
                    (origin / 5).abs_diff(part / 5) + (origin % 5).abs_diff(part % 5) <= 1
                });
                let nearby = parts.iter().any(|&part| {
                    (origin / 5)
                        .abs_diff(part / 5)
                        .max((origin % 5).abs_diff(part % 5))
                        <= 1
                });
                for (area, expected) in [
                    (adjacent_area(origin, false), adjacent),
                    (nearby_mask(origin, false), nearby),
                ] {
                    assert_eq!(
                        overlaps_area(&s, unit(&s, giant), surface(origin), area),
                        expected,
                        "anchor {sq}, source {origin}"
                    );
                    assert!(!overlaps_area(
                        &s,
                        unit(&s, giant),
                        Loc {
                            sq: origin,
                            region: Underground
                        },
                        area
                    ));
                }
            }
        }
    }
}

#[test]
fn summoning_a_giant_needs_one_controlled_site_and_four_legal_locations() {
    // Exercise every subset of controlled portions, and each blocked portion separately.
    let parts = giant_at(6);
    for controlled in 0..16 {
        let mut s = realm();
        for sq in 0..20 {
            site(&mut s, sq, 0, "Valley");
        }
        for (index, &sq) in parts.iter().enumerate() {
            site(
                &mut s,
                sq,
                u8::from(controlled & (1 << index) == 0),
                "Valley",
            );
        }
        s.players[0].hand.push(card("Mountain Giant"));
        let cast = Action::CastMinion {
            hand_idx: 0,
            sq: 6,
            region: Surface,
        };
        assert_eq!(
            s.actions(Player::P0).contains(&cast),
            controlled != 0,
            "controlled {controlled:04b}"
        );
        for &blocked in &parts {
            for terrain in [None, Some("Gnome Hollows")] {
                let mut restricted = s.clone();
                restricted.sites[usize::from(blocked)] =
                    terrain.map(|name| Site::played(card(name), 0, blocked));
                assert!(
                    !restricted.actions(Player::P0).contains(&cast),
                    "illegal square {blocked} with {terrain:?}"
                );
            }
        }
    }
}

fn coast(water: u8, keywords: u32) -> (GameState, u16) {
    let mut s = realm();
    for (index, sq) in giant_at(6).into_iter().enumerate() {
        site(
            &mut s,
            sq,
            0,
            if water & (1 << index) == 0 {
                "Valley"
            } else {
                "Pond"
            },
        );
    }
    let giant = put(&mut s, "Mountain Giant", 0, surface(6));
    unit_mut(&mut s, giant).extra_keywords.0 |= keywords;
    (s, giant)
}

// Codex, Burrowing or Submerging Oversized Units. The keyword needed at each
// portion follows the terrain below it, independently of the anchor.
#[test]
fn changing_depth_voluntarily_requires_a_keyword_for_each_terrain() {
    let burrow = Keywords::BURROWING;
    let dive = Keywords::SUBMERGE;
    for water in 0..16 {
        let needed = if water == 0 {
            burrow
        } else if water == 15 {
            dive
        } else {
            burrow | dive
        };
        let below = |index| {
            if water & (1u8 << index) == 0 {
                Underground
            } else {
                Underwater
            }
        };
        for keywords in [0, burrow, dive, burrow | dive] {
            let (mut s, giant) = coast(water, keywords);
            let movement = Action::MoveUnit {
                unit_id: giant,
                dest: Loc {
                    sq: 6,
                    region: below(0),
                },
            };
            let permitted = keywords & needed == needed;
            assert_eq!(
                s.actions(Player::P0).contains(&movement),
                permitted,
                "water {water:04b}, keywords {keywords}"
            );
            if permitted {
                act(&mut s, 0, movement);
                let parts = locations(&s, unit(&s, giant)).collect::<Vec<_>>();
                for (index, sq) in giant_at(6).into_iter().enumerate() {
                    assert!(parts.contains(&Loc {
                        sq,
                        region: below(index)
                    }));
                }
            }
        }
    }
}

#[test]
fn bury_and_drown_require_uniform_terrain_even_with_both_keywords() {
    for water in 0..16 {
        for (spell, allowed, region) in [("Bury", 0, Underground), ("Drown", 15, Underwater)] {
            let (mut s, giant) = coast(water, Keywords::BURROWING | Keywords::SUBMERGE);
            cast_on(&mut s, spell, giant);
            assert_eq!(
                unit(&s, giant).region,
                if water == allowed { region } else { Surface },
                "{spell}, water {water:04b}"
            );
        }
    }
}

#[test]
fn the_same_artifact_portion_moves_right_then_forward() {
    for start in giant_at(6) {
        let mut s = realm();
        let giant = put(&mut s, "Mountain Giant", 0, surface(6));
        artifact(&mut s, "Bull Whip", 0, surface(start), Some(giant));
        for anchor in [6, 7, 12] {
            if anchor != 6 {
                unit_mut(&mut s, giant).tapped = false;
                act(
                    &mut s,
                    0,
                    Action::MoveUnit {
                        unit_id: giant,
                        dest: surface(anchor),
                    },
                );
            }
            assert_eq!(occupied_squares(unit(&s, giant)), mask(&giant_at(anchor)));
            let held = &s.artifacts[0];
            assert_eq!(
                (held.carried_by, held.sq),
                (Some(giant), start + anchor - 6)
            );
        }
    }
}

// Codex, Traversing Borders. The Bridge is already straddled on the first
// step. Moving back across that same border is a new crossing.
#[test]
fn a_giant_can_leave_a_straddled_bridge_but_cannot_return_across_it() {
    for bridge in [6, 7] {
        let mut s = realm();
        let enemy = s.players[1].avatar_unit_id;
        unit_mut(&mut s, enemy).sq = 19;
        site(&mut s, bridge, 0, "Perilous Bridge");
        let giant = put(&mut s, "Mountain Giant", 0, surface(6));
        let step = |sq| Action::MoveUnit {
            unit_id: giant,
            dest: surface(sq),
        };
        act(&mut s, 0, step(11));
        assert_eq!(occupied_squares(unit(&s, giant)), mask(&giant_at(11)));
        unit_mut(&mut s, giant).tapped = false;
        assert!(s.actions(Player::P0).contains(&step(12)), "still free to walk east");
        assert!(!s.actions(Player::P0).contains(&step(6)));
        assert!(s.apply(Player::P0, step(6)).is_err());
    }
}

// Codex, Oversized Units. Whirling Blades on an animated Drought attacks
// each enemy in the union of the visited areas, including where it began.
#[test]
fn whirling_blades_with_an_animated_drought_covers_eight_or_six_locations() {
    for (last, expected) in [(11, 8), (1, 6)] {
        let mut s = realm();
        cast_aura(&mut s, "Drought", 1);
        let drought = s.auras[0].id;
        let avatar = s.players[0].avatar_unit_id;
        unit_mut(&mut s, avatar).card = card("Enchantress");
        let enemy = s.players[1].avatar_unit_id;
        unit_mut(&mut s, enemy).sq = 19;
        let victims: Vec<_> = (0..20)
            .map(|sq| put(&mut s, "Foot Soldier", 1, surface(sq)))
            .collect();
        cast_spell(&mut s, "Whirling Blades");
        act(
            &mut s,
            0,
            Action::AnimateAura {
                aura_id: Some(drought),
            },
        );
        act(&mut s, 0, Action::ChooseUnit { unit_id: drought });
        for sq in [6, last] {
            act(&mut s, 0, Action::ChooseDestination { dest: surface(sq) });
        }
        let path = [1, 6, last]
            .into_iter()
            .fold(0, |all, anchor| all | mask(&giant_at(anchor)));
        assert_eq!(path.count_ones(), expected);
        let casualties = victims
            .iter()
            .enumerate()
            .filter(|&(_, id)| s.unit_index(*id).is_none())
            .fold(0, |all, (sq, _)| all | (1u32 << sq));
        assert_eq!(casualties, path, "last {last}");
    }
}

#[test]
fn grapple_shot_from_the_giants_right_portion_passes_the_imp_on_its_left() {
    let mut s = realm();
    let enemy = s.players[1].avatar_unit_id;
    unit_mut(&mut s, enemy).sq = 19;
    let giant = put(&mut s, "Mountain Giant", 0, surface(1));
    let imp = put(&mut s, "Vile Imp", 1, surface(11));
    let troll = put(&mut s, "Bosk Troll", 1, surface(17));
    grapple(&mut s, giant);
    let origin = |sq| Action::ChooseProjectileOrigin { sq };
    assert_eq!(s.actions(Player::P0), giant_at(1).map(origin));
    act(&mut s, 0, origin(7));
    act(
        &mut s,
        0,
        Action::ChooseDirection {
            direction: CardinalDirection::North,
        },
    );
    assert_eq!(occupied_squares(unit(&s, giant)), mask(&giant_at(11)));
    act(
        &mut s,
        0,
        Action::ChooseTarget {
            target_id: Some(troll),
        },
    );
    assert!(s.unit_index(troll).is_none());
    assert_eq!(unit(&s, imp).damage, 0);
}

/// Grow the Avatar through two genuine attacks with The Rack.
fn stretched_avatar(anchor: u8, arms: [u8; 2]) -> (GameState, u16) {
    let mut s = realm();
    let victim = s.players[0].avatar_unit_id;
    unit_mut(&mut s, victim).sq = anchor;
    let attacker_id = put(&mut s, "Bosk Troll", 1, surface(anchor));
    artifact(&mut s, "The Rack", 1, surface(anchor), Some(attacker_id));
    s.active_player = 1;
    for sq in arms {
        let attacker = unit_mut(&mut s, attacker_id);
        attacker.tapped = false;
        attacker.damage = 0;
        act(
            &mut s,
            1,
            Action::AttackUnit {
                attacker_id,
                target_id: victim,
            },
        );
        let decline = Action::Defend { units: 0 };
        if s.actions(Player::P0).contains(&decline) {
            act(&mut s, 0, decline);
        }
        act(
            &mut s,
            1,
            Action::ChooseEntityAt {
                entity_id: victim,
                at: surface(sq),
            },
        );
    }
    s.active_player = 0;
    assert_eq!(
        occupied_squares(unit(&s, victim)),
        mask(&[anchor, arms[0], arms[1]])
    );
    (s, victim)
}

#[test]
fn a_stretched_avatar_is_near_every_square_in_the_l_shaped_diagram() {
    let (s, avatar) = stretched_avatar(6, [7, 11]);
    let affected: Vec<_> = (0..20)
        .filter(|&sq| overlaps_area(&s, unit(&s, avatar), surface(sq), nearby_mask(sq, false)))
        .collect();
    assert_eq!(
        affected,
        [0, 1, 2, 3, 5, 6, 7, 8, 10, 11, 12, 13, 15, 16, 17]
    );
}

/// No rotation is encoded as an ordinary teleport of the anchor.
/// Quarter and half turns specify the pivot and its destination.
fn blink_outcomes(s: &GameState, id: u16, pivot: u8, landing: u8) -> BTreeSet<u32> {
    let anchor = (unit(s, id).sq + landing) - pivot;
    let straight = Action::Teleport {
        unit_id: id,
        dest: surface(anchor),
    };
    let rotated = FootprintRotation::ALL.map(|rotation| Action::TeleportFootprint {
        unit_id: id,
        from: surface(pivot),
        dest: surface(landing),
        rotation,
    });
    let options = s.actions(Player::P0);
    std::iter::once(straight)
        .chain(rotated)
        .filter(|action| options.contains(action))
        .map(|action| {
            let mut after = s.clone();
            after.apply(Player::P0, action).unwrap();
            occupied_squares(unit(&after, id))
        })
        .collect()
}

#[test]
fn blink_can_place_a_giant_in_all_four_positions_around_the_destination() {
    let mut s = realm();
    let giant = put(&mut s, "Mountain Giant", 0, surface(10));
    cast_spell(&mut s, "Blink");
    let expected = [6, 7, 1, 2].map(|anchor| mask(&giant_at(anchor)));
    assert_eq!(blink_outcomes(&s, giant, 11, 7), expected.into());
}

#[test]
fn blink_rotates_the_rack_around_the_chosen_portion() {
    let (mut s, avatar) = stretched_avatar(11, [10, 16]);
    use sorcery_engine::engine::{CastSource, CastTarget};
    s.players[0].hand.push(card("Blink"));
    act(
        &mut s,
        0,
        Action::CastSpellFrom {
            source: CastSource::Hand(0),
            caster_id: avatar,
            origin: surface(11),
            target: CastTarget::Magic {
                target_sq: None,
                target_unit: None,
            },
        },
    );
    let around_elbow = [[6, 7, 12], [7, 8, 12], [2, 7, 8], [2, 6, 7]];
    assert_eq!(
        blink_outcomes(&s, avatar, 11, 7),
        around_elbow.map(|parts| mask(&parts)).into()
    );
    let around_tip = [[6, 7, 12], [6, 1, 2], [6, 5, 0], [6, 11, 10]];
    assert_eq!(
        blink_outcomes(&s, avatar, 10, 6),
        around_tip.map(|parts| mask(&parts)).into()
    );
}

#[test]
fn every_portion_under_major_explosion_contributes_to_the_same_damage_total() {
    let mut s = realm();
    let giant = put(&mut s, "Mountain Giant", 1, surface(6));
    // Allow the giant to survive so the complete damage packet is observable.
    unit_mut(&mut s, giant).power_mod = 20;
    let caster_id = s.players[0].avatar_unit_id;
    s.players[0].hand.push(card("Major Explosion"));
    for center in giant_at(6) {
        let mut world = s.clone();
        unit_mut(&mut world, caster_id).sq = center;
        act(
            &mut world,
            0,
            Action::CastMagic {
                hand_idx: 0,
                caster_id,
                target_sq: Some(center),
                target_unit: None,
            },
        );
        assert_eq!(unit(&world, giant).damage, 7 + 5 + 5 + 3, "center {center}");
    }
}

#[test]
fn defenders_must_reach_the_attacked_portion_of_a_giant() {
    for attacked in giant_at(6) {
        let mut s = realm();
        let enemy = s.players[1].avatar_unit_id;
        unit_mut(&mut s, enemy).sq = 19;
        let giant = put(&mut s, "Mountain Giant", 0, surface(6));
        let at_left = put(&mut s, "Bosk Troll", 1, surface(5));
        let at_right = put(&mut s, "Bosk Troll", 1, surface(13));
        // A defender able to reach the chosen site keeps the window open.
        put(&mut s, "Bosk Troll", 1, surface(attacked));
        for sq in 0..20 {
            site(&mut s, sq, 1, "Valley");
        }
        let attack = |sq| Action::AttackSite {
            attacker_id: giant,
            sq,
        };
        let options = s.actions(Player::P0);
        for sq in 0..20 {
            assert_eq!(options.contains(&attack(sq)), giant_at(6).contains(&sq));
        }
        act(&mut s, 0, attack(attacked));
        let options = s.actions(Player::P1);
        for (id, reachable) in [(at_left, 6), (at_right, 12)] {
            let units = 1 << s.unit_index(id).unwrap();
            assert_eq!(
                options.contains(&Action::Defend { units }),
                attacked == reachable,
                "defender {id}, square {attacked}"
            );
        }
    }
}

#[test]
fn displace_can_target_only_the_portions_in_the_casters_region() {
    use sorcery_engine::engine::{CastSource, CastTarget, DisplaceTarget};
    use sorcery_engine::grid::Region::Void;
    let mut s = realm();
    let giant = put(&mut s, "Mountain Giant", 1, surface(6));
    unit_mut(&mut s, giant).extra_keywords.0 |= Keywords::VOIDWALK;
    s.sites[12] = None;
    settle(&mut s);
    let parts = locations(&s, unit(&s, giant)).collect::<Vec<_>>();
    assert_eq!(
        parts,
        [
            surface(6),
            surface(7),
            surface(11),
            Loc {
                sq: 12,
                region: Void
            }
        ]
    );
    s.players[0].hand.push(card("Displace"));
    let options = s.actions(Player::P0);
    for at in parts {
        let cast = Action::CastSpell {
            source: CastSource::Hand(0),
            caster_id: s.players[0].avatar_unit_id,
            target: CastTarget::Displace(DisplaceTarget::Minion { unit_id: giant, at }),
        };
        assert_eq!(
            options.contains(&cast),
            at.region == Surface,
            "target {at:?}"
        );
    }
}

// Codex, Cards that Refer to a Unit's Site or Location. Strike the enemies at
// the chosen location, leaving enemies on the other portions untouched.
#[test]
fn spin_attack_resolves_at_one_chosen_location_of_a_giant() {
    for sq in giant_at(6) {
        let mut s = realm();
        let giant = put(&mut s, "Mountain Giant", 0, surface(6));
        let victims = giant_at(6).map(|part| (part, put(&mut s, "Foot Soldier", 1, surface(part))));
        cast_on(&mut s, "Spin Attack", giant);
        if s.has_pending_response() {
            act(
                &mut s,
                0,
                Action::ChooseEntityAt {
                    entity_id: giant,
                    at: surface(sq),
                },
            );
        }
        let killed: Vec<_> = victims
            .into_iter()
            .filter_map(|(part, id)| s.unit_index(id).is_none().then_some(part))
            .collect();
        assert_eq!(killed, [sq]);
    }
}

#[test]
fn recall_can_place_a_giant_with_its_upper_right_portion_at_the_caster() {
    let mut s = realm();
    let caster = s.players[0].avatar_unit_id;
    unit_mut(&mut s, caster).sq = 19;
    let giant = put(&mut s, "Mountain Giant", 0, surface(1));
    cast_spell(&mut s, "Recall");
    act(
        &mut s,
        0,
        Action::ChooseTarget {
            target_id: Some(giant),
        },
    );
    act(&mut s, 0, Action::ChooseTarget { target_id: None });
    assert_eq!(occupied_squares(unit(&s, giant)), mask(&giant_at(13)));
}

// The Pallid Bust gives an oversized bearer War Horse's ability to carry an
// ally, without changing its size. Test the non-anchor portion explicitly.
#[test]
fn the_pallid_bust_can_grant_a_giant_war_horses_pickup_ability() {
    use sorcery_engine::engine::{CastSource, CastTarget, CemeteryCard};
    let mut s = realm();
    let giant = put(&mut s, "Mountain Giant", 0, surface(6));
    let passenger = put(&mut s, "Foot Soldier", 0, surface(12));
    let caster_id = s.players[0].avatar_unit_id;
    s.players[0].cemetery.push(card("War Horse"));
    s.players[0].hand.push(card("The Pallid Bust"));
    act(
        &mut s,
        0,
        Action::CastSpell {
            source: CastSource::Hand(0),
            caster_id,
            target: CastTarget::Equip {
                unit_id: giant,
                at: surface(6),
            },
        },
    );
    act(
        &mut s,
        0,
        Action::ChooseCemeteryCard {
            card: Some(CemeteryCard { owner: 0, index: 0 }),
        },
    );
    settle(&mut s);
    assert!(
        s.unit_keywords(unit(&s, giant))
            .has(Keywords::CARRIES_ONE_ALLY)
    );
    let units = 1 << s.unit_index(passenger).unwrap();
    act(
        &mut s,
        0,
        Action::PickUpCargo {
            unit_id: giant,
            artifacts: 0,
            units,
        },
    );
    act(
        &mut s,
        0,
        Action::MoveUnit {
            unit_id: giant,
            dest: surface(7),
        },
    );
    let rider = unit(&s, passenger);
    assert_eq!((rider.sq, rider.carried_by), (13, Some(giant)));
}

// Codex, Pick Up. Every subset of the four portions can be selected in
// one action. Held items, foreign locations and other regions are excluded.
#[test]
fn a_giant_can_pick_up_any_nonempty_subset_from_all_four_locations() {
    let mut s = realm();
    let giant = put(&mut s, "Mountain Giant", 0, surface(6));
    for part in giant_at(6) {
        artifact(&mut s, "Bull Whip", 1, surface(part), None);
    }
    artifact(&mut s, "Bull Whip", 1, surface(13), None);
    artifact(
        &mut s,
        "Bull Whip",
        1,
        Loc {
            sq: 6,
            region: Underground,
        },
        None,
    );
    let guard = put(&mut s, "Foot Soldier", 1, surface(7));
    artifact(&mut s, "Bull Whip", 1, surface(7), Some(guard));
    let pickup = |s: &GameState| {
        s.actions(Player::P0)
            .into_iter()
            .filter_map(|action| match action {
                Action::PickUp {
                    unit_id,
                    artifact_id,
                } if unit_id == giant => Some((
                    1u16 << s
                        .artifacts
                        .iter()
                        .position(|a| a.id == artifact_id)
                        .unwrap(),
                    action,
                )),
                Action::PickUpArtifacts { unit_id, slots } if unit_id == giant => {
                    Some((slots, action))
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let offers = pickup(&s);
    assert_eq!(
        offers.iter().map(|p| p.0).collect::<BTreeSet<_>>(),
        (1..16).collect()
    );
    for (selection, action) in offers {
        let mut after = s.clone();
        after.apply(Player::P0, action).unwrap();
        for (slot, item) in after.artifacts.iter().enumerate() {
            assert_eq!(item.carried_by == Some(giant), selection & (1 << slot) != 0);
            assert_eq!(item.sq, s.artifacts[slot].sq);
        }
        assert!(pickup(&after).is_empty());
    }
}

// Test movement independently of the grant's Pick Up action.
#[test]
fn a_passenger_rides_on_the_same_portion_when_the_giant_moves() {
    use sorcery_engine::abilities_layer::{GrantDuration, grant_abilities};
    for start in giant_at(6) {
        let mut s = realm();
        let giant = put(&mut s, "Mountain Giant", 0, surface(6));
        grant_abilities(&mut s, giant, card("War Horse"), GrantDuration::ThisTurn);
        let passenger = put(&mut s, "Foot Soldier", 0, surface(start));
        unit_mut(&mut s, passenger).carried_by = Some(giant);
        act(
            &mut s,
            0,
            Action::MoveUnit {
                unit_id: giant,
                dest: surface(7),
            },
        );
        assert!(
            s.unit_keywords(unit(&s, giant))
                .has(Keywords::CARRIES_ONE_ALLY)
        );
        let rider = unit(&s, passenger);
        assert_eq!((rider.sq, rider.carried_by), (start + 1, Some(giant)));
    }
}

// Codex, Teleporting Oversized Units. Blink stays in the same region.
// Rotations and plain translations must both respect all four portions,
// even when the Giant could enter the void on a voluntary step.
#[test]
fn blink_must_keep_each_part_of_a_voidwalker_in_its_region() {
    for blocked in [8, 13] {
        let mut s = realm();
        let giant = put(&mut s, "Mountain Giant", 0, surface(6));
        unit_mut(&mut s, giant).extra_keywords.0 |= Keywords::VOIDWALK;
        s.sites[blocked] = None;
        let step = Action::MoveUnit {
            unit_id: giant,
            dest: surface(7),
        };
        assert!(
            s.actions(Player::P0).contains(&step),
            "a voluntary step may enter the void"
        );
        cast_spell(&mut s, "Blink");
        let blink = |sq| Action::Teleport {
            unit_id: giant,
            dest: surface(sq),
        };
        assert!(s.actions(Player::P0).contains(&blink(5)));
        assert!(
            !s.actions(Player::P0).contains(&blink(7)),
            "would send a surface portion into void {blocked}"
        );
        assert!(s.apply(Player::P0, blink(7)).is_err());
    }
}

// As If Connected and the Polar Explorers FAQ. A movement-only connection
// cannot keep a Giant balanced across the seam between top and bottom.
#[test]
fn polar_explorers_let_a_giant_cross_then_choose_the_nearest_side() {
    for start in [1, 11] {
        let mut s = realm();
        let enemy = s.players[1].avatar_unit_id;
        unit_mut(&mut s, enemy).sq = 19;
        let giant = put(&mut s, "Mountain Giant", 0, surface(start));
        let across = Action::MoveUnit {
            unit_id: giant,
            dest: surface(16),
        };
        assert!(!s.actions(Player::P0).contains(&across));
        put(&mut s, "Polar Explorers", 0, surface(start));
        act(&mut s, 0, across);
        for anchor_sq in [1, 11] {
            let mut after = s.clone();
            act(&mut after, 0, Action::PlaceOversized { anchor_sq });
            assert_eq!(
                occupied_squares(unit(&after, giant)),
                mask(&giant_at(anchor_sq))
            );
        }
    }
}

#[test]
fn recall_chooses_the_portion_that_lands_here_before_moving_any_ally() {
    let mut s = realm();
    let caster = s.players[0].avatar_unit_id;
    unit_mut(&mut s, caster).sq = 7;
    let giant = put(&mut s, "Mountain Giant", 0, surface(10));
    let foot = put(&mut s, "Foot Soldier", 0, surface(6));
    cast_spell(&mut s, "Recall");
    let choose = |target_id| Action::ChooseTarget { target_id };
    act(&mut s, 0, choose(Some(foot)));
    act(&mut s, 0, choose(Some(giant)));
    assert_eq!(s.actions(Player::P0).len(), 4);
    for (from, anchor) in [(10, 7), (11, 6), (15, 2), (16, 1)] {
        let mut branch = s.clone();
        act(
            &mut branch,
            0,
            Action::ChooseEntityAt {
                entity_id: giant,
                at: surface(from),
            },
        );
        assert_eq!(unit(&branch, giant).sq, 10);
        assert_eq!(unit(&branch, foot).sq, 6);
        act(&mut branch, 0, choose(None));
        assert_eq!(
            occupied_squares(unit(&branch, giant)),
            mask(&giant_at(anchor))
        );
        assert_eq!(unit(&branch, foot).sq, 7);
        assert!(branch.players[0].cemetery.contains(&card("Recall")));
    }
}

#[test]
fn recall_can_rotate_an_oversized_ally_to_land_its_cargo_on_the_caster() {
    let mut s = realm();
    let caster = s.players[0].avatar_unit_id;
    unit_mut(&mut s, caster).sq = 19;
    let giant = put(&mut s, "Mountain Giant", 0, surface(1));
    artifact(&mut s, "Lance", 0, surface(1), Some(giant));
    cast_spell(&mut s, "Recall");
    act(
        &mut s,
        0,
        Action::ChooseTarget {
            target_id: Some(giant),
        },
    );
    act(
        &mut s,
        0,
        Action::TeleportFootprint {
            unit_id: giant,
            from: surface(1),
            dest: surface(19),
            rotation: FootprintRotation::HalfTurn,
        },
    );
    act(&mut s, 0, Action::ChooseTarget { target_id: None });
    assert_eq!(occupied_squares(unit(&s, giant)), mask(&giant_at(13)));
    assert_eq!(s.artifacts[0].sq, 19);
    assert_eq!(s.artifacts[0].carried_by, Some(giant));
}

#[test]
fn pudge_drags_the_portion_the_projectile_hit_to_the_butcher() {
    let mut s = realm();
    let opponent = s.players[1].avatar_unit_id;
    unit_mut(&mut s, opponent).sq = 19;
    let pudge = put(&mut s, "Pudge Butcher", 0, surface(17));
    let giant = put(&mut s, "Mountain Giant", 1, surface(6));
    let hook = s
        .actions(Player::P0)
        .into_iter()
        .find(|a| {
            matches!(a,
        Action::ActivateAbility {source_id,..} if *source_id==pudge)
        })
        .unwrap();
    act(&mut s, 0, hook);
    act(
        &mut s,
        0,
        Action::ChooseDirection {
            direction: CardinalDirection::South,
        },
    );
    assert_eq!(occupied_squares(unit(&s, giant)), mask(&giant_at(11)));
}

#[test]
fn a_straddled_wall_of_fire_damages_only_on_reentry() {
    use sorcery_engine::grid::Border;
    let mut s = realm();
    let enemy = s.players[1].avatar_unit_id;
    unit_mut(&mut s, enemy).sq = 19;
    let giant = put(&mut s, "Mountain Giant", 0, surface(6));
    s.players[0].hand.push(card("Wall of Fire"));
    act(
        &mut s,
        0,
        Action::CastBorderAura {
            hand_idx: 0,
            border: Border {
                square: 7,
                direction: CardinalDirection::North,
            },
        },
    );
    let step = |sq| Action::MoveUnit {
        unit_id: giant,
        dest: surface(sq),
    };
    act(&mut s, 0, step(11));
    assert_eq!(unit(&s, giant).damage, 0);
    unit_mut(&mut s, giant).tapped = false;
    act(&mut s, 0, step(6));
    assert_eq!(unit(&s, giant).damage, 3);
}

#[test]
fn a_silenced_megamoeba_checks_walls_against_its_original_portions() {
    use sorcery_engine::grid::Border;
    let mut s = realm();
    let id = put(&mut s, "Megamoeba", 0, surface(6));
    let step = |sq| Action::MoveUnit {
        unit_id: id,
        dest: surface(sq),
    };
    act(&mut s, 0, step(7));
    assert_eq!(occupied_squares(unit(&s, id)), mask(&[6, 7]));
    s.players[0].hand.push(card("Wall of Fire"));
    act(
        &mut s,
        0,
        Action::CastBorderAura {
            hand_idx: 0,
            border: Border {
                square: 6,
                direction: CardinalDirection::East,
            },
        },
    );
    let body = unit_mut(&mut s, id);
    body.silenced = true;
    body.power_mod = 7;
    body.tapped = false;
    act(&mut s, 0, step(8));
    assert_eq!(occupied_squares(unit(&s, id)), mask(&[7, 8]));
    assert_eq!(unit(&s, id).damage, 0);
    unit_mut(&mut s, id).tapped = false;
    act(&mut s, 0, step(7));
    assert_eq!(occupied_squares(unit(&s, id)), mask(&[6, 7]));
    assert_eq!(unit(&s, id).damage, 3);
}

// Codex Near, Nearby, Oversized
// Units. A separate caster keeps the spell origin distinct from the Avatar.
#[test]
fn guards_summons_to_every_site_near_any_portion_of_the_avatar() {
    for (mut state, parts) in [
        (realm(), vec![2u8]),
        (stretched_avatar(6, [7, 11]).0, vec![6, 7, 11]),
    ] {
        let caster_id = put(&mut state, "Apprentice Wizard", 0, surface(19));
        state.players[0].hand = vec![card("Guards!")];
        for sq in [3, 17] {
            site(&mut state, sq, 1, "Valley");
        }
        state.sites[1] = None;
        let expected: BTreeSet<u8> = (0u8..20)
            .filter(|&sq| {
                sq != 1
                    && parts.iter().any(|&from| {
                        (from % 5).abs_diff(sq % 5) <= 1 && (from / 5).abs_diff(sq / 5) <= 1
                    })
            })
            .collect();
        act(
            &mut state,
            0,
            Action::CastMagic {
                hand_idx: 0,
                caster_id,
                target_sq: None,
                target_unit: None,
            },
        );
        let actual = state
            .units
            .iter()
            .filter(|u| u.card == card("Foot Soldier"));
        assert_eq!(
            actual.clone().map(|u| u.sq).collect::<BTreeSet<_>>(),
            expected
        );
        assert_eq!(actual.clone().count(), expected.len());
        assert!(
            actual
                .into_iter()
                .all(|u| u.controller == 0 && u.region == Surface)
        );
    }
}

// Codex Nearby and Oversized Units.
// Only one of the Avatar's portions occupies a Pond. The only other water
// belongs to the opponent and extends the same body in a straight line.
#[test]
fn each_stretched_portion_can_supply_the_avatars_body_of_water() {
    use sorcery_engine::engine::Activation;
    for name in ["Avatar of Water", "Waveshaper"] {
        for (start, extension, last) in [(6, 1, 0), (7, 8, 9), (11, 16, 15)] {
            let (mut s, id) = stretched_avatar(6, [7, 11]);
            unit_mut(&mut s, id).card = card(name);
            for sq in 0..20 {
                site(&mut s, sq, 0, "Valley");
            }
            site(&mut s, start, 0, "Pond");
            site(&mut s, extension, 1, "Pond");
            settle(&mut s);
            let wave = |sq| {
                Action::activate(
                    id,
                    Activation::Printed {
                        slot: 0,
                        target_sq: Some(sq),
                        target_unit: None,
                    },
                )
            };
            let offers = s.actions(Player::P0);
            for sq in 0u8..20 {
                let nearby = [start, extension].into_iter().any(|wet| {
                    let dx = (wet % 5).abs_diff(sq % 5);
                    let dy = (wet / 5).abs_diff(sq / 5);
                    if name == "Waveshaper" {
                        dx <= 1 && dy <= 1
                    } else {
                        dx + dy <= 1
                    }
                });
                assert_eq!(
                    offers.contains(&wave(sq)),
                    nearby,
                    "{name} body {start},{extension} destination {sq}"
                );
            }
            act(&mut s, 0, wave(last));
            assert_ne!(s.terrain_masks().water & (1 << last), 0);
        }
    }
}

// A restriction on "Avatars here" applies to the whole unit when any
// portion is in the affected area. The clipped east arm is at square 7.
#[test]
fn the_sphere_blocks_healing_and_departure_when_it_covers_one_arm() {
    use sorcery_engine::engine::{CastSource, CastTarget};
    for (anchor_sq, covered) in [(6, true), (7, true), (11, true), (13, false)] {
        let (mut s, id) = stretched_avatar(6, [7, 11]);
        let caster_id = put(&mut s, "Apprentice Wizard", 0, surface(19));
        s.players[0].hand = vec![card("Sphere of Animosity"), card("Lifewish")];
        act(
            &mut s,
            0,
            Action::CastSpell {
                source: CastSource::Hand(0),
                caster_id,
                target: CastTarget::Aura { anchor_sq },
            },
        );
        let before = unit(&s, id).life;
        act(
            &mut s,
            0,
            Action::CastMagic {
                hand_idx: 0,
                caster_id,
                target_sq: None,
                target_unit: None,
            },
        );
        assert_eq!(
            unit(&s, id).life,
            if covered {
                before
            } else {
                unit(&s, id).max_life()
            },
            "Sphere at {anchor_sq}"
        );
        let away = Action::MoveUnit {
            unit_id: id,
            dest: surface(5),
        };
        assert_eq!(s.actions(Player::P0).contains(&away), !covered);
        assert_eq!(s.apply(Player::P0, away).is_ok(), !covered);
    }
}

// Codex Teleporting Oversized Units.
// The optional ability names one site, so each legal pivot can reach the
// site after the flood. No ally can be chosen in the Avatar's place.
#[test]
fn a_stretched_avatar_chooses_its_orientation_when_teleporting_to_a_flooded_site() {
    let (mut s, id) = stretched_avatar(11, [10, 16]);
    unit_mut(&mut s, id).card = card("Avatar of Water");
    for sq in 0..20 {
        site(&mut s, sq, 0, "Valley");
    }
    for sq in [6, 11] {
        site(&mut s, sq, 0, "Pond");
    }
    let ally = put(&mut s, "Foot Soldier", 0, surface(3));
    settle(&mut s);
    for landing in [7, 11] {
        let mut branch = s.clone();
        act(&mut branch, 0, Action::FloodAndTeleport { sq: landing });
        assert_ne!(branch.terrain_masks().water & (1 << landing), 0);
        assert!(unit(&branch, id).tapped);
        assert_eq!(occupied_squares(unit(&branch, id)), mask(&[10, 11, 16]));
        let offers = branch.actions(Player::P0);
        assert!(offers.iter().all(|offer| matches!(offer,
            Action::Teleport{unit_id,..}|Action::TeleportFootprint{unit_id,..} if *unit_id==id)));
        assert!(
            branch
                .apply(
                    Player::P0,
                    Action::Teleport {
                        unit_id: ally,
                        dest: surface(landing)
                    }
                )
                .is_err()
        );
        assert_eq!(branch.actions(Player::P0), offers);
        let elbow = [
            [landing - 1, landing, landing + 5],
            [landing, landing + 1, landing + 5],
            [landing - 5, landing, landing + 1],
            [landing - 5, landing - 1, landing],
        ];
        assert_eq!(
            blink_outcomes(&branch, id, 11, landing),
            elbow.map(|parts| mask(&parts)).into()
        );
        for action in offers {
            let mut after = branch.clone();
            act(&mut after, 0, action);
            assert_ne!(occupied_squares(unit(&after, id)) & (1 << landing), 0);
            assert_eq!(after.players[0].cemetery, s.players[0].cemetery);
            assert!(after.actions(Player::P0).contains(&Action::EndTurn));
        }
    }
}

fn below_ground(sq: u8) -> Loc {
    Loc { sq, region: Underground }
}

fn parts(s: &GameState, id: u16) -> BTreeSet<(u8, u8)> {
    locations(s, unit(s, id)).map(|at| (at.sq, at.region as u8)).collect()
}

fn body<const N: usize>(at: [(u8, sorcery_engine::grid::Region); N]) -> BTreeSet<(u8, u8)> {
    at.into_iter().map(|(sq, region)| (sq, region as u8)).collect()
}

/// Codex, Oversized Units: "An oversized unit could simultaneously occupy both land and water sites, as well as void
/// squares if it had voidwalk." A buried Giant once couldn't step to where its anchor would be over a void.
#[test]
fn a_buried_giant_can_step_partly_under_the_void_and_back() {
    let mut s = realm();
    for (sq, name) in [(7, "Valley"), (8, "Valley"), (11, "Pond"), (12, "Valley"), (13, "Valley")] { site(&mut s, sq, 0, name); }
    let giant = put(&mut s, "Mountain Giant", 0, surface(7));
    artifact(&mut s, "All-terrain Vestments", 0, below_ground(8), Some(giant));
    let dagger = artifact(&mut s, "Poisonous Dagger", 0, below_ground(12), Some(giant));
    unit_mut(&mut s, giant).region = Underground;
    s.sites[6] = None;
    settle(&mut s);
    let west = body([(6, Void), (7, Underground), (11, Underwater), (12, Underground)]);
    let east = body([(7, Underground), (8, Underground), (12, Underground), (13, Underground)]);
    for (anchor, body, held) in [(6, west, (11, Underwater)), (7, east, (12, Underground))] {
        unit_mut(&mut s, giant).tapped = false;
        act(&mut s, 0, Action::MoveUnit { unit_id: giant, dest: below_ground(anchor) });
        assert!(!s.has_pending_response());
        assert_eq!(parts(&s, giant), body);
        let dagger = s.artifacts.iter().find(|artifact| artifact.id == dagger).unwrap();
        assert_eq!((dagger.carried_by, (dagger.sq, dagger.region)), (Some(giant), held));
    }
}

/// Codex, Oversized Units: it "cannot occupy the surface and subsurface simultaneously". Losing the site over one part of
/// a buried Giant once brought all of it to the surface.
#[test]
fn a_buried_giant_stays_below_when_the_site_over_its_anchor_leaves() {
    for leaves in ["Lord of the Void", "Cloud City", "Polar Shift"] {
        for voidwalk in [true, false] {
            let mut s = realm();
            let caster = s.players[0].avatar_unit_id;
            unit_mut(&mut s, caster).sq = 9;
            let giant = put(&mut s, "Mountain Giant", 1, surface(6));
            unit_mut(&mut s, giant).region = Underground;
            unit_mut(&mut s, giant).extra_keywords.0 |= Keywords::BURROWING | if voidwalk { Keywords::VOIDWALK } else { 0 };
            match leaves {
                "Lord of the Void" => {
                    put(&mut s, leaves, 0, surface(5));
                    act(&mut s, 0, Action::EndTurn);
                    act(&mut s, 0, Action::ChooseSquare { sq: Some(6) });
                }
                "Cloud City" => {
                    site(&mut s, 6, 0, leaves);
                    s.sites[1] = None;
                    act(&mut s, 0, Action::ActivateSite { sq: 6, target: SiteTarget::Destination(1) });
                }
                _ => {
                    // The sites move north one square, and nothing comes from square 1 to fill square 6.
                    s.sites[1] = None;
                    cast_spell(&mut s, leaves);
                    act(&mut s, 0, Action::ChooseDirection { direction: CardinalDirection::North });
                }
            }
            assert!(s.sites[6].is_none(), "{leaves}");
            assert_eq!(s.unit_index(giant).is_some(), voidwalk, "{leaves}: the void banishes a minion without Voidwalk");
            if voidwalk {
                let below = body([(6, Void), (7, Underground), (11, Underground), (12, Underground)]);
                assert_eq!(parts(&s, giant), below, "{leaves}");
            }
        }
    }
}

/// Codex: "forced movement cannot cause a card to change regions". Each part keeps its own here, so the push is legal
/// whichever half is over the void.
#[test]
fn river_rapids_pushes_a_giant_that_is_partly_over_the_void() {
    for (voids, name) in [([6, 7, 8], "southern"), ([11, 12, 13], "northern")] {
        let mut s = realm();
        for sq in 0..20 { site(&mut s, sq, 0, "River Rapids"); }
        let giant = put(&mut s, "Mountain Giant", 1, surface(6));
        unit_mut(&mut s, giant).extra_keywords.0 |= Keywords::VOIDWALK;
        for sq in voids { s.sites[sq] = None; }
        if voids[0] == 6 { unit_mut(&mut s, giant).region = Void; }
        act(&mut s, 0, Action::ActivateSite { sq: 1, target: SiteTarget::Move { unit_id: giant, dest: 7 } });
        let expected = giant_at(7).map(|sq| (sq, if voids.contains(&usize::from(sq)) { Void } else { Surface }));
        assert_eq!(parts(&s, giant), body(expected), "{name} half in the void");
    }
}

/// Ruler of Thul doesn't connect the left and right edges, so the closest place is never counted across those.
#[test]
fn an_avatar_that_falls_from_the_top_edge_does_not_land_on_the_far_side_of_the_realm() {
    // The Avatar flies north-west from squares 6, 11 and 16, and lies across the edge on 10, 15 and 0.
    // It can't fall straight down, because 5 is a void. Column 1 is one step away, and column 4 is four.
    let (mut s, avatar) = stretched_avatar(6, [11, 16]);
    put(&mut s, "Ruler of Thul", 0, surface(8));
    unit_mut(&mut s, avatar).extra_keywords.0 |= Keywords::AIRBORNE;
    s.sites[5] = None;
    act(&mut s, 0, Action::MoveUnit { unit_id: avatar, dest: surface(10) });
    assert!(!s.actions(Player::P0).iter().any(|action| matches!(action, Action::PlaceOversized { .. })));
    assert_eq!(occupied_squares(unit(&s, avatar)), mask(&[6, 11, 16]));
}

/// FAQ, Ruler of Thul: an oversized unit "falls to one side or the other. Its controller places it in the closest legal
/// position, controller's choice if tied."
#[test]
fn a_giant_over_a_void_falls_only_where_it_can_live() {
    // The Giant steps from squares 11, 12, 16 and 17 over the north edge, onto 16, 17, 1 and 2.
    let board = |voids: &[u8], keywords: u32, region| {
        let mut s = realm();
        for sq in 0..20 { site(&mut s, sq, 0, "Valley"); }
        let avatar = s.players[0].avatar_unit_id;
        unit_mut(&mut s, avatar).sq = 9;
        put(&mut s, "Ruler of Thul", 0, surface(8));
        let giant = put(&mut s, "Mountain Giant", 0, surface(11));
        unit_mut(&mut s, giant).extra_keywords.0 |= Keywords::VOIDWALK | keywords;
        for &sq in voids { s.sites[usize::from(sq)] = None; }
        unit_mut(&mut s, giant).region = region;
        (s, giant)
    };
    let sides = [1, 11].map(|anchor_sq| Action::PlaceOversized { anchor_sq });

    // Above, a Voidwalker can stand on any of these squares, whatever its anchor is over.
    for voids in [&[16][..], &[1, 16], &[11, 16], &[1, 11, 16]] {
        let (mut s, giant) = board(voids, 0, if voids.contains(&11) { Void } else { Surface });
        act(&mut s, 0, Action::MoveUnit { unit_id: giant, dest: Loc { sq: 16, region: Void } });
        assert_eq!(s.actions(Player::P0).as_slice(), sides, "{voids:?}");
        for (side, anchor) in sides.into_iter().zip([1, 11]) {
            let mut s = s.clone();
            act(&mut s, 0, side);
            let expected = giant_at(anchor).map(|sq| (sq, if voids.contains(&sq) { Void } else { Surface }));
            assert_eq!(parts(&s, giant), body(expected), "{voids:?}");
        }
    }

    // Below water, this one can't fall to the south side, where it would be under land.
    let (mut s, giant) = board(&[1, 2, 11, 12, 17], Keywords::SUBMERGE, Underground);
    site(&mut s, 16, 0, "Pond");
    settle(&mut s);
    act(&mut s, 0, Action::MoveUnit { unit_id: giant, dest: Loc { sq: 16, region: Underwater } });
    assert!(!s.actions(Player::P0).iter().any(|action| matches!(action, Action::PlaceOversized { .. })));
    assert_eq!(parts(&s, giant), body([(11, Void), (12, Void), (16, Underwater), (17, Void)]));
}
