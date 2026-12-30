use sorcery_engine::session::Player;
use super::*;
use sorcery_engine::cards::Keywords;
use sorcery_engine::effects::conjure_artifact_for;
use sorcery_engine::engine::{Activation, DamagePrevention, LaunchCost};

const LAUNCHERS: [&str; 2] = ["Corpse Catapult", "Payload Trebuchet"];
const LOCAL: [&str; 5] = [
    "Ancient Dragon",
    "Draconian Bonekite",
    "Vikings",
    "Golgor",
    "Ignis Rex",
];

fn location_ability(state: &mut GameState, source: &str, sq: u8) -> (u16, Action) {
    let actor = if LAUNCHERS.contains(&source) {
        "Amazon Warriors"
    } else {
        source
    };
    let id = veteran(state, actor, 0, 6);
    let action = match source {
        "Corpse Catapult" | "Payload Trebuchet" => {
            let helper_id = veteran(state, "Foot Soldier", 0, 6);
            conjure_artifact_for(state, source, 0, 6, Region::Surface, Some(id));
            let cost = if source == "Corpse Catapult" {
                state.players[0].cemetery.push(card("Brother Knight"));
                LaunchCost::Banish { owner: 0 }
            } else {
                state.players[0].hand.push(card("Arc Lightning"));
                LaunchCost::Discard
            };
            Action::activate(
                state.artifacts.last().unwrap().id,
                Activation::LaunchAt {
                    helper_id,
                    sq,
                    cost,
                    index: 0,
                },
            )
        }
        "Ignis Rex" => {
            state.players[0].hand.push(card("Flame Strike"));
            Action::activate(id, Activation::DiscardAt { hand_idx: 0, sq })
        }
        "Stiff-pitch Witch" => {
            state.players[0].cemetery.push(card("Brother Knight"));
            Action::activate(
                id,
                Activation::BanishAt {
                    owner: 0,
                    index: 0,
                    at: surface(sq),
                },
            )
        }
        _ => Action::activate(
            id,
            Activation::Printed {
                slot: 0,
                target_sq: Some(sq),
                target_unit: None,
            },
        ),
    };
    (id, action)
}

// Codex, Step. A gap at 7 cuts off 8 from 6 by increasing its distance
// from two to four. 12 still has a path through 11. Movement abilities
// grant neither shortcuts nor access to the void during a range check.
#[test]
fn three_step_attacks_cannot_measure_across_a_gap_or_land_in_void() {
    for source in LAUNCHERS
        .into_iter()
        .chain(["Midland Army", "Stiff-pitch Witch"])
    {
        for bridge in [None, Some("Stream"), Some("Valley")] {
            for (sq, allowed) in [
                (6, true),
                (7, bridge.is_some()),
                (8, bridge.is_some()),
                (12, true),
                (13, true),
                (14, false),
            ] {
                let mut state = realm();
                state.sites[7] = None;
                if let Some(name) = bridge {
                    site(&mut state, name, 1, 7);
                }
                let (id, action) = location_ability(&mut state, source, sq);
                unit_mut(&mut state, id).extra_keywords.0 |=
                    Keywords::AIRBORNE | Keywords::VOIDWALK;
                assert_eq!(
                    state.actions(Player::P0).contains(&action),
                    allowed,
                    "{source} {bridge:?} {sq}"
                );
                let before = state.players[0].clone();
                assert_eq!(
                    state.apply(Player::P0, action).is_ok(),
                    allowed,
                    "{source} {bridge:?} {sq}"
                );
                assert_eq!(unit(&state, id).tapped, allowed);
                if !allowed {
                    assert_eq!(state.players[0].cemetery, before.cemetery);
                    assert_eq!(state.players[0].hand, before.hand);
                }
            }
        }
    }
}

#[test]
fn sleep_counts_cardinal_steps_even_for_a_flying_voidwalker() {
    for bridge in [false, true] {
        for (sq, allowed) in [(8, bridge), (12, true), (13, false), (18, false)] {
            let mut state = realm();
            if !bridge {
                state.sites[7] = None;
            }
            let caster_id = veteran(&mut state, "Apprentice Wizard", 0, 6);
            unit_mut(&mut state, caster_id).extra_keywords.0 |=
                Keywords::AIRBORNE | Keywords::VOIDWALK;
            let victim = veteran(&mut state, "Bosk Troll", 1, sq);
            state.players[0].hand.push(card("Sleep"));
            let action = Action::CastMagic {
                hand_idx: 0,
                caster_id,
                target_sq: None,
                target_unit: Some(victim),
            };
            assert_eq!(state.actions(Player::P0).contains(&action), allowed);
            assert_eq!(state.apply(Player::P0, action).is_ok(), allowed);
            assert_eq!(unit(&state, victim).is_disabled(), allowed);
        }
    }
}

#[test]
fn nearby_and_adjacent_target_locations_must_exist_in_the_sources_region() {
    for source in LOCAL {
        for void in [false, true] {
            let mut state = realm();
            if void {
                state.sites[7] = None;
            }
            let (_, action) = location_ability(&mut state, source, 7);
            assert_eq!(state.actions(Player::P0).contains(&action), !void, "{source} {void}");
            assert_eq!(state.apply(Player::P0, action).is_ok(), !void, "{source} {void}");
        }
    }
}

// Codex, Ward. A location remains a legal declaration. Its opposing
// site's Ward breaks after the costs have been paid, before any hits.
#[test]
fn each_targeted_location_ability_honors_the_site_controllers_ward() {
    for name in LAUNCHERS
        .into_iter()
        .chain(["Midland Army", "Stiff-pitch Witch"])
        .chain(LOCAL)
    {
        for owner in [0, 1] {
            let mut state = realm();
            let (source, action) = location_ability(&mut state, name, 7);
            site(&mut state, "Valley", owner, 7);
            state.sites[7].as_mut().unwrap().ward = true;
            let target = veteran(&mut state, "Foot Soldier", 1, 7);
            play(&mut state, action);
            assert_eq!(state.sites[7].unwrap().ward, owner == 0, "{name} {owner}");
            assert_eq!(
                state.unit_index(target).is_some(),
                owner == 1,
                "{name} {owner}"
            );
            assert_eq!(
                unit(&state, source).tapped,
                !matches!(name, "Ignis Rex" | "Golgor")
            );
            assert!(state.players[0].hand.is_empty());
            if matches!(name, "Stiff-pitch Witch" | "Corpse Catapult") {
                assert_eq!(
                    state.players[0].banished.as_slice(),
                    &[card("Brother Knight")]
                );
            }
        }
    }
}

// Codex, Split Power. Golgor uses power averaged across both sides.
#[test]
fn golgor_uses_the_rounded_average_for_both_unequal_power_orders() {
    let mut state = realm();
    let (_, action) = location_ability(&mut state, "Golgor", 7);
    let weak = veteran(&mut state, "Blue Knight", 1, 7); // 3/2
    let strong = veteran(&mut state, "Sir Tristan", 1, 7); // 2/4
    play(&mut state, action);
    assert!(state.unit_index(weak).is_none());
    assert!(state.unit_index(strong).is_some());
}

// The artifact deals damage. The two units paying to activate it keep
// their Stealth until the ability finishes, including prevention replies.
#[test]
fn both_launcher_activators_lose_stealth_after_the_prevention_reply() {
    for name in LAUNCHERS {
        let mut state = realm();
        let (bearer, action) = location_ability(&mut state, name, 7);
        let Action::ActivateAbility {
            ability: Activation::LaunchAt { helper_id, .. },
            ..
        } = action
        else {
            unreachable!()
        };
        for id in [bearer, helper_id] {
            unit_mut(&mut state, id).stealth = true;
        }
        let target = veteran(&mut state, "Tufted Turtles", 1, 7);
        unit_mut(&mut state, target).ward = true;
        play(&mut state, action);
        for id in [bearer, helper_id] {
            assert!(unit(&state, id).tapped);
            assert!(unit(&state, id).stealth, "{name}");
        }
        play(
            &mut state,
            Action::ChooseDamagePrevention {
                unit_id: target,
                effect: DamagePrevention::Ward,
            },
        );
        for id in [bearer, helper_id] {
            assert!(!unit(&state, id).stealth);
        }
    }
}

#[test]
fn a_launcher_uses_the_artifacts_corner_for_helpers_and_distance() {
    for giant_holds in [false, true] {
        let mut state = realm();
        let giant = veteran(&mut state, "Mountain Giant", 0, 6);
        let at_launcher = veteran(&mut state, "Foot Soldier", 0, 12);
        let distant = veteran(&mut state, "Foot Soldier", 0, 6);
        let (bearer, helper_id) = if giant_holds {
            (giant, at_launcher)
        } else {
            (at_launcher, giant)
        };
        conjure_artifact_for(
            &mut state,
            "Payload Trebuchet",
            0,
            12,
            Region::Surface,
            Some(bearer),
        );
        let source = state.artifacts.last().unwrap().id;
        state.players[0].hand.push(card("Arc Lightning"));
        let victim = veteran(&mut state, "Foot Soldier", 1, 19);
        let fire = |helper_id, sq| {
            Action::activate(
                source,
                Activation::LaunchAt {
                    helper_id,
                    sq,
                    cost: LaunchCost::Discard,
                    index: 0,
                },
            )
        };
        let offers = state.actions(Player::P0);
        for invalid in [fire(distant, 12), fire(helper_id, 0)] {
            assert!(!offers.contains(&invalid));
            assert!(state.clone().apply(Player::P0, invalid).is_err());
        }
        play(&mut state, fire(helper_id, 19));
        assert!(state.unit_index(victim).is_none());
    }
}

// Codex, Target. An underwater caster can target the site above submerged
// terrain and can choose an ally on the surface, even on some other site.
#[test]
fn teleport_shares_the_casters_region_with_the_target_site_only() {
    for (sq, allowed) in [(7, true), (8, false)] {
        let mut state = realm();
        let caster_id = summon_token_at(&mut state, "Sea Witch", 0, 3, Region::Underwater).unwrap();
        let ally = veteran(&mut state, "Foot Soldier", 0, 6);
        state.players[0].hand.push(card("Teleport"));
        let action = Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: Some(sq),
            target_unit: None,
        };
        let mana = state.available_mana(0);
        assert_eq!(state.actions(Player::P0).contains(&action), allowed, "site {sq}");
        assert_eq!(state.apply(Player::P0, action).is_ok(), allowed, "site {sq}");
        if allowed {
            play(
                &mut state,
                Action::Teleport {
                    unit_id: ally,
                    dest: surface(sq),
                },
            );
        }
        let moved = unit(&state, ally);
        assert_eq!(
            (moved.sq, moved.region),
            (if allowed { sq } else { 6 }, Region::Surface)
        );
        assert_eq!(state.available_mana(0) < mana, allowed);
        assert_eq!(state.players[0].hand.is_empty(), allowed);
    }
}

// "Teleport an ally to the surface of target site." The site is declared
// first. The ally is chosen once all cast reactions have resolved.
#[test]
fn teleport_chooses_an_ally_after_the_ring_while_the_site_is_already_fixed() {
    let mut state = realm();
    let caster_id = state.players[0].avatar_unit_id;
    for name in ["Ring of Morrigan", "Book of Blessings"] {
        conjure_artifact_for(&mut state, name, 0, 2, Region::Surface, Some(caster_id));
    }
    let victim = veteran(&mut state, "Foot Soldier", 0, 7);
    let unit_id = veteran(&mut state, "Brown Bears", 0, 6);
    state.players[0].hand.push(card("Teleport"));
    let declare = |target_unit| Action::CastMagic {
        hand_idx: 0,
        caster_id,
        target_sq: Some(8),
        target_unit,
    };
    assert!(!state.actions(Player::P0).contains(&declare(Some(victim))));
    assert!(state.apply(Player::P0, declare(Some(unit_id))).is_err());
    play(&mut state, declare(None));
    play(
        &mut state,
        Action::ChooseTarget {
            target_id: Some(victim),
        },
    );
    assert!(state.unit_index(victim).is_none());
    assert!(!state.actions(Player::P0).contains(&Action::Teleport {
        unit_id: victim,
        dest: surface(8)
    }));
    assert!(!state.actions(Player::P0).contains(&Action::Teleport {
        unit_id,
        dest: surface(9)
    }));
    assert!(!unit(&state, unit_id).ward);
    assert!(state.players[0].cemetery.is_empty());
    let choice = Action::Teleport {
        unit_id,
        dest: surface(8),
    };
    for seat in 0u8..2 {
        let policy = sorcery_engine::ecs::observation::observe_for_policy(
            &state,
            seat.try_into().unwrap(),
            &sorcery_engine::StaticScriptRegistry::build(),
        );
        assert_eq!(policy.visible_choices.contains(&choice), seat == 0);
        assert_eq!(
            state.pending_choice_source(Player::try_from(seat).unwrap(), choice),
            (seat == 0).then(|| card("Teleport"))
        );
    }
    play(&mut state, choice);
    assert_eq!(state.pending_choice_source(Player::P0, choice), None);
    let moved = unit(&state, unit_id);
    assert_eq!((moved.sq, moved.ward), (8, true));
    assert_eq!(state.players[0].cemetery.as_slice(), [card("Teleport")]);
    assert!(!state.has_pending_response());
}

// Codex, Teleporting Oversized Units. All four corners and all four
// orientations must reach a central destination. The chosen physical part
// carries its artifact with it even when a rotation changes the anchor.
#[test]
fn teleport_offers_every_orientation_that_places_the_chosen_corner_on_the_target_site() {
    use sorcery_engine::engine::FootprintRotation;
    let mut state = realm();
    let unit_id = veteran(&mut state, "Mountain Giant", 0, 6);
    conjure_artifact_for(
        &mut state,
        "Amulet of Niniane",
        0,
        6,
        Region::Surface,
        Some(unit_id),
    );
    cast(&mut state, "Teleport", Some(13), None);
    let dest = surface(13);
    let offers = state.actions(Player::P0);
    let mut anchors: Vec<_> = offers
        .iter()
        .filter_map(|a| match a {
            Action::Teleport { unit_id: id, dest } if *id == unit_id => Some(dest.sq),
            _ => None,
        })
        .collect();
    anchors.sort_unstable();
    assert_eq!(anchors, [7, 8, 12, 13]);
    for part in [6, 7, 11, 12] {
        for rotation in FootprintRotation::ALL {
            let action = Action::TeleportFootprint {
                unit_id,
                from: surface(part),
                dest,
                rotation,
            };
            let mut branch = state.clone();
            play(&mut branch, action);
            assert!(anchors.contains(&unit(&branch, unit_id).sq));
            assert_eq!(
                branch.artifacts[0].sq == 13,
                part == 6,
                "{part} {rotation:?}"
            );
            assert_eq!(branch.artifacts[0].carried_by, Some(unit_id));
            assert!(!branch.has_pending_response());
        }
    }
}
