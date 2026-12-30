//! Intersections between movement, continuous restrictions and combat.
use sorcery_engine::session::Player;
use super::passives::{bust, reaches};
use super::*;
use sorcery_engine::abilities_layer::{GrantDuration, grant_abilities};
use sorcery_engine::cards::Keywords;
use sorcery_engine::engine::{CardinalDirection, DamageOrigin};
use sorcery_engine::grid::Region::{Underground, Underwater, Void};

// §§173.9 and 159. A Giant on 5,6,10,11 needs both 7 and 12 to step east.
// Move the blocker across the leading edge and test the submitted move too.
#[test]
fn a_ground_step_checks_both_leading_portions_against_entry_restrictions() {
    let mut violations = vec![];
    for blocker in ["Bailey", "Undesirables", "Mountain Pass"] {
        for sq in [7, 12] {
            for occupied in [false, true] {
                let mut s = realm();
                let id = put(&mut s, "Mountain Giant", 0, surface(5));
                match blocker {
                    "Bailey" if occupied => {
                        artifact(&mut s, blocker, 1, surface(sq), None);
                    }
                    "Undesirables" if occupied => {
                        put(&mut s, blocker, 0, surface(sq));
                    }
                    "Mountain Pass" => {
                        site(&mut s, sq, 1, blocker);
                        if occupied {
                            put(&mut s, "Foot Soldier", 1, surface(sq));
                        }
                    }
                    _ => {}
                }
                settle(&mut s);
                let offered = reaches(&s, id, 6);
                let accepted = s
                    .apply(
                        Player::P0,
                        Action::MoveUnit {
                            unit_id: id,
                            dest: surface(6),
                        },
                    )
                    .is_ok();
                if offered == occupied || accepted == occupied {
                    violations.push((blocker, sq, occupied, offered, accepted));
                }
                if !accepted {
                    assert_eq!(unit(&s, id).sq, 5);
                    assert!(!unit(&s, id).tapped);
                }
            }
        }
    }
    assert!(violations.is_empty(), "{violations:?}");
}

// §§173.9, 176.1. The north step crosses 10→15 and 11→16. It does
// not cross the internal borders 5→10 or 6→11 already straddled.
#[test]
fn great_wall_blocks_each_exposed_border_and_neither_internal_border() {
    for wall in [10, 11, 15, 16] {
        let mut s = realm();
        let id = put(&mut s, "Mountain Giant", 0, surface(5));
        site(&mut s, wall, 1, "Great Wall");
        assert_eq!(reaches(&s, id, 10), wall < 15, "Great Wall at {wall}");
    }
}

// §§159.1 and 176.1. A forced ground step still respects enemy Baileys
// and crosses the same exposed borders as a voluntary step.
#[test]
fn avalanche_moves_a_giant_through_internal_borders_only() {
    for (obstacle, sq, expected) in [
        ("Great Wall", 10, 10),
        ("Great Wall", 11, 10),
        ("Great Wall", 15, 5),
        ("Great Wall", 16, 5),
        ("Bailey", 15, 5),
        ("Bailey", 16, 5),
    ] {
        let mut s = realm();
        site(&mut s, 5, 0, "Avalanche");
        let id = put(&mut s, "Mountain Giant", 0, surface(5));
        if obstacle == "Bailey" {
            artifact(&mut s, obstacle, 1, surface(sq), None);
        } else {
            site(&mut s, sq, 1, obstacle);
        }
        act(&mut s, 0, Action::SpringTrap {
            sq: 5, target_sq: None, target_unit: None,
        });
        assert!(unit(&s, id).is_disabled());
        assert_eq!(unit(&s, id).sq, expected, "{obstacle} at {sq}");
    }
}

// §§159.1, 197.6 and Great Wall FAQ. A linked step crosses no border,
// but still enters the new site on the ground.
#[test]
fn waypoint_portal_skips_a_border_but_not_a_ground_entry_ban() {
    for (obstacle, allowed) in [("Great Wall", true), ("Bailey", false), ("Mountain Pass", false)] {
        let mut s = realm();
        let id = put(&mut s, "Bosk Troll", 0, surface(6));
        if obstacle == "Bailey" {
            artifact(&mut s, obstacle, 1, surface(11), None);
        } else {
            site(&mut s, 11, 1, obstacle);
        }
        put(&mut s, "Foot Soldier", 1, surface(11));
        assert!(!reaches(&s, id, 11));
        cast_spell(&mut s, "Waypoint Portal");
        for sq in [6, 11] {
            act(&mut s, 0, Action::ChooseSquare { sq: Some(sq) });
        }
        assert_eq!(reaches(&s, id, 11), allowed, "{obstacle}");
    }
}

// §§149.1, 173.9. A granted two-square leap still needs a fitting area.
#[test]
fn a_giant_with_felbogs_leap_cannot_extend_past_the_edge() {
    let mut s = realm();
    let id = put(&mut s, "Mountain Giant", 0, surface(7));
    bust(&mut s, id, "Felbog Frog Men");
    assert!(reaches(&s, id, 5));
    assert!(!reaches(&s, id, 9));
}

// §§173.7, 179.1. Two portions can have the same square and distinct
// regions. The controller sees distinct choices and only the chosen
// level supplies the origin of the shot.
#[test]
fn a_megamoeba_can_shoot_from_either_level_of_one_square() {
    use sorcery_engine::ecs::{geometry::locations, observation::{observe, observe_for_policy}};
    let mut s = realm();
    for sq in [6, 7] {
        site(&mut s, sq, 0, "Valley");
    }
    let id = put(&mut s, "Megamoeba", 0, surface(6));
    artifact(&mut s, "All-terrain Vestments", 0, surface(6), Some(id));
    let beneath = Loc {
        sq: 6,
        region: Underground,
    };
    act(
        &mut s,
        0,
        Action::MoveUnit {
            unit_id: id,
            dest: beneath,
        },
    );
    assert!(locations(&s, unit(&s, id)).any(|l| l == surface(6)));
    assert!(locations(&s, unit(&s, id)).any(|l| l == beneath));
    unit_mut(&mut s, id).tapped = false;
    artifact(&mut s, "Fail-not Bow", 0, beneath, Some(id));
    let targets =
        [Surface, Underground].map(|region| put(&mut s, "Cave Trolls", 1, Loc { sq: 7, region }));
    for t in targets {
        unit_mut(&mut s, t).power_mod = 10;
    }
    act(
        &mut s,
        0,
        Action::ShootRanged {
            unit_id: id,
            direction: CardinalDirection::East,
        },
    );
    let choose = |at| Action::ChooseEntityAt { entity_id: id, at };
    let registry = sorcery_engine::StaticScriptRegistry::build();
    let choices = s.actions(Player::P0);
    assert_eq!(choices.len(), 2);
    for &choice in &choices {
        assert_eq!(s.pending_choice_source(Player::P0, choice), Some(card("Megamoeba")));
        assert_eq!(s.pending_choice_source(Player::P1, choice), None);
        assert_eq!(s.choice_purpose(choice), Some(sorcery_engine::engine::ChoicePurpose::ProjectileOrigin));
    }
    for seat in [0u8, 1] {
        let visible = observe_for_policy(&s, seat.try_into().unwrap(), &registry).visible_choices;
        assert_eq!(visible, if seat == 0 { choices.clone() } else { vec![] });
        assert_eq!(observe(&s, seat.try_into().unwrap(), &registry).visible_choices, visible);
    }
    for bad in [
        Action::ChooseProjectileOrigin { sq: 6 },
        choose(surface(7)),
        Action::ChooseEntityAt {
            entity_id: targets[0],
            at: surface(6),
        },
    ] {
        assert_eq!(s.pending_choice_source(Player::P0, bad), None);
        assert!(s.apply(Player::P0, bad).is_err(), "{bad:?}");
        assert_eq!(s.actions(Player::P0), choices);
    }
    for (i, at) in [surface(6), beneath].into_iter().enumerate() {
        let mut w = s.clone();
        act(&mut w, 0, choose(at));
        assert!(unit(&w, targets[i]).damage > 0);
        assert_eq!(unit(&w, targets[1 - i]).damage, 0);
        assert!(!w.has_pending_response());
        assert_eq!(w.pending_choice_source(Player::P0, choose(at)), None);
    }
}

// §§172.1 and 197.2. Reaching 6 disables the Yeti before a second
// step to 7. A route through a square edge would take more than two steps.
#[test]
fn outerbound_prevents_defending_beyond_the_square_that_disables_the_mover() {
    for outer in [false, true] {
        let mut s = realm();
        let id = put(
            &mut s,
            if outer { "A Yeti So Shy" } else { "Bosk Troll" },
            1,
            surface(5),
        );
        grant_abilities(&mut s, id, card("Rimland Nomads"), GrantDuration::Mask);
        let attacker_id = put(&mut s, "Foot Soldier", 0, surface(7));
        let target_id = put(&mut s, "Foot Soldier", 1, surface(7));
        settle(&mut s);
        assert!(!unit(&s, id).is_disabled());
        assert_eq!(s.movement_range(unit(&s, id)), 2);
        let units = 1 << s.unit_index(id).unwrap();
        act(
            &mut s,
            0,
            Action::AttackUnit {
                attacker_id,
                target_id,
            },
        );
        assert_eq!(
            s.actions(Player::P1).contains(&Action::Defend { units }),
            !outer,
            "outer {outer}"
        );
    }
}

// §§7.4, 7.7 and 120.9. Check the region at interception time.
#[test]
fn airborne_only_prevents_interception_on_the_surface() {
    for region in [Surface, Underground, Underwater, Void] {
        for airborne in [false, true] {
            let mut s = realm();
            for sq in [6, 7] {
                if region == Void {
                    s.sites[sq as usize] = None;
                } else {
                    site(
                        &mut s,
                        sq,
                        0,
                        if region == Underwater {
                            "Pond"
                        } else {
                            "Valley"
                        },
                    );
                }
            }
            let name = match region {
                Surface => "Bosk Troll",
                Underground => "Cave Trolls",
                Underwater => "Frog",
                Void => "Spectral Stalker",
            };
            let attacker_id = put(&mut s, name, 0, Loc { sq: 6, region });
            let foe = put(&mut s, name, 1, Loc { sq: 7, region });
            if airborne {
                unit_mut(&mut s, attacker_id).extra_keywords.0 |= Keywords::AIRBORNE;
            }
            settle(&mut s);
            act(
                &mut s,
                0,
                Action::MoveUnit {
                    unit_id: attacker_id,
                    dest: Loc { sq: 7, region },
                },
            );
            let pass = Action::ChooseMoveAttack {
                attacker_id,
                target: None,
            };
            if s.actions(Player::P0).contains(&pass) {
                act(&mut s, 0, pass);
            }
            assert_eq!(
                s.actions(Player::P1)
                    .contains(&Action::Intercept { unit_id: Some(foe) }),
                region != Surface || !airborne,
                "{region:?}, airborne {airborne}"
            );
        }
    }
}

// §§76.4–6. The Eel's submerging step occurs before the controller
// decides whether the original target will stay.
#[test]
fn an_eel_submerging_to_defend_can_also_drag() {
    let mut s = realm();
    site(&mut s, 6, 0, "Pond");
    let attacker_id = put(&mut s, "Frog", 0, paths::submerged(6));
    let target_id = put(&mut s, "Frog", 1, paths::submerged(6));
    let eel = put(&mut s, "Unland Eel", 1, surface(6));
    let victim = put(&mut s, "Frog", 0, surface(6));
    let units = 1 << s.unit_index(eel).unwrap();
    act(
        &mut s,
        0,
        Action::AttackUnit {
            attacker_id,
            target_id,
        },
    );
    act(&mut s, 1, Action::Defend { units });
    assert_eq!(unit(&s, eel).region, Underwater);
    act(
        &mut s,
        1,
        Action::ChooseDrag {
            source_id: eel,
            unit_id: Some(victim),
        },
    );
    assert_eq!(unit(&s, victim).region, Underwater);
    assert!(s.actions(Player::P1).contains(&Action::StayInFight { stay: false }));
}

// §76 and the Adtonitum FAQ. Stopping on defense still triggers
// the optional damage before resuming the interrupted attack.
#[test]
fn adtonitum_stopping_to_defend_may_deal_damage() {
    let mut s = realm();
    let id = put(&mut s, "Adtonitum", 1, surface(5));
    let attacker_id = put(&mut s, "Foot Soldier", 0, surface(7));
    let target_id = put(&mut s, "Foot Soldier", 1, surface(7));
    let units = 1 << s.unit_index(id).unwrap();
    act(
        &mut s,
        0,
        Action::AttackUnit {
            attacker_id,
            target_id,
        },
    );
    act(&mut s, 1, Action::Defend { units });
    let route = s
        .actions(Player::P1)
        .into_iter()
        .find(|a| matches!(a, Action::MoveByPath { .. }));
    if let Some(a) = route {
        act(&mut s, 1, a);
    }
    assert_eq!(unit(&s, id).sq, 7);
    act(
        &mut s,
        1,
        Action::ChooseDamage {
            origin: DamageOrigin::Unit(id),
            deal: false,
        },
    );
    assert!(s.actions(Player::P1).contains(&Action::StayInFight { stay: false }));
}

// §§195.2 and 198.4. Site protection also excludes beneficial modifiers.
#[test]
fn vantage_hills_cannot_extend_a_site_protected_archers_range() {
    for protected in [false, true] {
        let mut s = realm();
        let id = put(&mut s, "Skirmishers of Mu", 0, surface(5));
        let victim = put(&mut s, "Foot Soldier", 1, surface(7));
        site(&mut s, 5, 1, "Vantage Hills");
        if protected {
            artifact(&mut s, "Key to the City", 0, surface(5), Some(id));
        }
        settle(&mut s);
        act(
            &mut s,
            0,
            Action::ShootRanged {
                unit_id: id,
                direction: CardinalDirection::East,
            },
        );
        assert_eq!(s.unit_index(victim).is_some(), protected);
    }
}

// §§152.1 and 195.2. The free departure is an ability of the site.
#[test]
fn updraft_ridge_cannot_grant_free_departure_through_site_protection() {
    for protected in [false, true] {
        let mut s = realm();
        let id = put(&mut s, "Grain Sparrow", 0, surface(5));
        site(&mut s, 5, 0, "Updraft Ridge");
        if protected {
            artifact(&mut s, "Key to the City", 0, surface(5), Some(id));
        }
        settle(&mut s);
        assert_eq!(s.movement_range(unit(&s, id)), 1);
        assert!(reaches(&s, id, 6));
        assert_eq!(reaches(&s, id, 7), !protected, "protected {protected}");
    }
}
