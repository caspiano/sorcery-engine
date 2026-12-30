use sorcery_engine::session::Player;
use super::*;
use sorcery_engine::cards::Keywords;
use sorcery_engine::effects::{conjure_artifact_for, deal_damage_to_unit_id};
use sorcery_engine::engine::{Activation, DeckChoice};

// Codex, Ward. Repeated grants still protect against exactly one event.
#[test]
fn blessing_the_same_minion_twice_only_prevents_the_first_damage() {
    let mut state = realm();
    let id = veteran(&mut state, "Brown Bears", 0, 7);
    for _ in 0..2 {
        cast(&mut state, "Bless", None, Some(id));
        assert!(unit(&state, id).ward);
    }
    for damage in [0, 1] {
        deal_damage_to_unit_id(&mut state, id, 1);
        assert_eq!(
            (unit(&state, id).ward, unit(&state, id).damage),
            (false, damage)
        );
    }
}

// The first hostile effect to resolve breaks Ward. With the Ring, its
// optional damage can consume the mark before Bury resolves.
#[test]
fn bury_rechecks_ward_after_the_ring_of_morrigan_trigger() {
    for shoot in [false, true] {
        let mut state = realm();
        let caster = state.players[0].avatar_unit_id;
        avatar_mut(&mut state, 0).life = 10;
        conjure_artifact_for(
            &mut state,
            "Ring of Morrigan",
            0,
            2,
            Region::Surface,
            Some(caster),
        );
        let id = veteran(&mut state, "Cave Trolls", 1, 6);
        unit_mut(&mut state, id).ward = true;
        cast(&mut state, "Bury", None, Some(id));
        assert!(unit(&state, id).ward);
        assert!(state.players[0].cemetery.is_empty());
        play(
            &mut state,
            Action::ChooseTarget {
                target_id: shoot.then_some(id),
            },
        );
        let troll = unit(&state, id);
        assert_eq!(
            troll.region,
            if shoot {
                Region::Underground
            } else {
                Region::Surface
            }
        );
        assert!(!troll.ward);
        assert_eq!(troll.damage, 0);
        assert_eq!(state.avatar_of(0).unwrap().life, 10);
        assert!(state.players[0].cemetery.contains(&card("Bury")));
    }
}

// "There" requires the original site. The independent draw still happens.
#[test]
fn geyser_only_floods_and_grants_flight_when_the_site_is_not_protected() {
    for seat in 0..2 {
        let mut state = realm();
        site(&mut state, "Valley", seat, 6);
        state.sites[6].as_mut().unwrap().ward = true;
        let ids = [0, 1].map(|player| veteran(&mut state, "Bosk Troll", player, 6));
        cast(&mut state, "Geyser", Some(6), None);
        play(&mut state, Action::DeclareDrawSplit { sites: 0 });
        play(
            &mut state,
            Action::DrawChoice {
                deck: DeckChoice::Spellbook,
            },
        );
        let site = state.sites[6].unwrap();
        assert_eq!(site.ward, seat == 0);
        assert_eq!(site.temporary_flood_at.is_some(), seat == 0);
        for id in ids {
            assert_eq!(
                state
                    .unit_keywords(unit(&state, id))
                    .has(Keywords::AIRBORNE),
                seat == 0
            );
        }
        assert_eq!(state.players[0].hand.len(), 1);
    }
}

// The FAQ allows healing even if damage on arrival is prevented. Ward
// instead blocks the initial targeting and there is no arrival.
#[test]
fn ward_stops_the_entire_lure_but_damage_prevention_allows_healing() {
    for ward in [false, true] {
        let mut state = realm();
        avatar_mut(&mut state, 0).life = 10;
        let source_id = veteran(&mut state, "Abaddon Succubus", 0, 6);
        let enemy = veteran(&mut state, "Brown Bears", 1, 7);
        unit_mut(&mut state, enemy).ward = ward;
        for sq in [5, 10] {
            veteran(&mut state, "Shield Maidens", 1, sq);
        }
        let ability = Activation::Printed {
            slot: 0,
            target_sq: None,
            target_unit: Some(enemy),
        };
        play(&mut state, Action::ActivateAbility { source_id, ability });
        let target = unit(&state, enemy);
        assert_eq!((target.ward, target.damage), (false, 0));
        assert_eq!(target.sq, if ward { 7 } else { 6 });
        assert_eq!(state.avatar_of(0).unwrap().life, if ward { 10 } else { 12 });
    }
}

#[test]
fn a_friendly_targeted_special_ability_does_not_consume_ward() {
    let mut state = realm();
    let source_id = veteran(&mut state, "Queen Guinevere", 0, 6);
    let id = veteran(&mut state, "Bosk Troll", 0, 7);
    unit_mut(&mut state, id).tapped = true;
    unit_mut(&mut state, id).ward = true;
    let ability = Activation::Printed {
        slot: 0,
        target_sq: None,
        target_unit: Some(id),
    };
    play(&mut state, Action::ActivateAbility { source_id, ability });
    assert_eq!(
        (unit(&state, id).ward, unit(&state, id).tapped),
        (true, false)
    );
}

// The first destruction effect, friendly or hostile, consumes the only
// Ward on both the site and the minion. The second destroys each.
#[test]
fn repeated_grants_still_protect_a_site_and_minion_from_only_one_destruction() {
    for controller in 0..2 {
        let mut state = realm();
        site(&mut state, "Valley", controller, 6);
        let id = veteran(&mut state, "Bosk Troll", controller, 6);
        for _ in 0..2 {
            cast(&mut state, "Bless", Some(6), None);
            cast(&mut state, "Bless", None, Some(id));
        }
        assert!(state.sites[6].unwrap().ward);
        assert!(unit(&state, id).ward);
        for second in [false, true] {
            let source_id = veteran(&mut state, "Asmodeus", 0, 6);
            play(
                &mut state,
                Action::ActivateAbility {
                    source_id,
                    ability: Activation::BreakStealth,
                },
            );
            let site = state.sites[6].unwrap();
            assert_eq!(site.is_rubble, second);
            assert!(!site.ward);
            assert_eq!(state.unit_index(id).is_none(), second);
            if !second {
                assert!(!unit(&state, id).ward);
            }
        }
    }
}

// Codex, Ward. A site protects either a site target or a location target.
// It does not make the cast illegal or refund it, and it cuts off every
// dependent resolution step, including prompts to spend optional resources.
fn cast_at_warded_ground(spell: &str, controller: u8) -> (GameState, u16) {
    let mut state = realm();
    site(&mut state, "Valley", controller, 7);
    state.sites[7].as_mut().unwrap().ward = true;
    let id = veteran(&mut state, "Brown Bears", 1, 7);
    if matches!(spell, "Dispel" | "Disenchant") {
        conjure_artifact_for(&mut state, "Amulet of Niniane", 1, 7, Region::Surface, None);
    }
    if matches!(spell, "Major Explosion" | "Wreathed in Righteousness") {
        veteran(&mut state, "Ten-tonne Slug", 1, 8);
    }
    if spell == "Divine Lance" {
        avatar_mut(&mut state, 0).ward = true;
    }
    let mana = state.available_mana(0);
    cast(&mut state, spell, Some(7), None);
    assert!(state.available_mana(0) < mana, "{spell}");
    assert_eq!(state.sites[7].unwrap().ward, controller == 0, "{spell}");
    if controller == 1 {
        assert!(!state.has_pending_response(), "{spell}");
        assert!(state.players[0].cemetery.contains(&card(spell)), "{spell}");
        let target = unit(&state, id);
        assert_eq!(
            (target.sq, target.damage, target.ward),
            (7, 0, false),
            "{spell}"
        );
    }
    (state, id)
}

#[test]
fn dispelling_a_location_only_removes_its_contents_past_a_friendly_site_ward() {
    for name in ["Dispel", "Disenchant"] {
        for seat in 0..2 {
            let (state, _) = cast_at_warded_ground(name, seat);
            assert_eq!(state.artifacts.is_empty(), seat == 0, "{name}");
        }
    }
}

#[test]
fn site_ward_stops_the_damage_grid_and_its_center_ward() {
    for (name, damage) in [("Major Explosion", 5), ("Wreathed in Righteousness", 2)] {
        for seat in 0..2 {
            let (state, id) = cast_at_warded_ground(name, seat);
            let adjacent = state.units.iter().find(|u| u.sq == 8).unwrap();
            assert_eq!(
                adjacent.damage,
                if seat == 0 { damage } else { 0 },
                "{name}"
            );
            if name == "Wreathed in Righteousness" {
                assert_eq!(unit(&state, id).ward, seat == 0);
            }
        }
    }
}

#[test]
fn blocked_divine_lance_never_offers_to_spend_allied_wards() {
    for seat in 0..2 {
        let (mut state, id) = cast_at_warded_ground("Divine Lance", seat);
        if seat == 0 {
            play(
                &mut state,
                Action::BoostSiteDamage {
                    site: 7,
                    damage: 1,
                    ward: None,
                },
            );
            assert_eq!(unit(&state, id).damage, 1);
        }
        assert!(state.avatar_of(0).unwrap().ward);
    }
}

#[test]
fn only_an_unprotected_location_offers_choices_for_moving_its_occupants() {
    for name in ["Scatter", "Led Astray"] {
        for seat in 0..2 {
            let (state, id) = cast_at_warded_ground(name, seat);
            let action = if name == "Scatter" {
                Action::ChooseGenesisTarget {
                    id: Some(id),
                    at: Some(surface(8)),
                }
            } else {
                Action::ChooseUnit { unit_id: id }
            };
            assert_eq!(state.actions(Player::P0).contains(&action), seat == 0, "{name}");
        }
    }
}

// The printed Unravel instruction chooses a location without targeting it.
// Dispel uses the same range and affects the same artifact, but says "target".
#[test]
fn choosing_a_location_without_targeting_it_leaves_the_enemy_site_ward_intact() {
    let mut state = realm();
    site(&mut state, "Valley", 1, 7);
    state.sites[7].as_mut().unwrap().ward = true;
    conjure_artifact_for(&mut state, "Amulet of Niniane", 1, 7, Region::Surface, None);
    cast(&mut state, "Unravel", Some(7), None);
    assert!(state.sites[7].unwrap().ward);
    assert!(state.artifacts.is_empty());
}

#[test]
fn teleport_targets_the_destination_site_but_only_chooses_the_ally() {
    for seat in 0..2 {
        let mut state = realm();
        site(&mut state, "Valley", seat, 7);
        state.sites[7].as_mut().unwrap().ward = true;
        let id = veteran(&mut state, "Brown Bears", 0, 6);
        unit_mut(&mut state, id).ward = true;
        cast(&mut state, "Teleport", Some(7), None);
        if seat == 0 {
            play(
                &mut state,
                Action::Teleport {
                    unit_id: id,
                    dest: surface(7),
                },
            );
        }
        assert!(!state.has_pending_response());
        assert!(state.players[0].cemetery.contains(&card("Teleport")));
        assert_eq!(state.sites[7].unwrap().ward, seat == 0);
        assert_eq!(unit(&state, id).sq, if seat == 0 { 7 } else { 6 });
        assert!(unit(&state, id).ward);
    }
}

#[test]
fn riptide_still_draws_after_the_water_sites_ward_cancels_the_pull() {
    for seat in 0..2 {
        let mut state = realm();
        site(&mut state, "Stream", seat, 7);
        state.sites[7].as_mut().unwrap().ward = true;
        let id = veteran(&mut state, "Brown Bears", 1, 6);
        cast(&mut state, "Riptide", Some(7), None);
        assert_eq!(state.sites[7].unwrap().ward, seat == 0);
        if seat == 0 {
            play(
                &mut state,
                Action::ChooseGenesisTarget {
                    id: Some(id),
                    at: None,
                },
            );
        }
        assert_eq!(unit(&state, id).sq, if seat == 0 { 7 } else { 6 });
        play(
            &mut state,
            Action::DrawChoice {
                deck: DeckChoice::Spellbook,
            },
        );
        assert_eq!(state.players[0].hand.len(), 1);
        assert!(state.players[0].cemetery.contains(&card("Riptide")));
    }
}
