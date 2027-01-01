//! A move is offered without its route only if the route makes no difference.
//!
//! `movement::route_choice` checks that in whole games. Here is one scene for each kind of reaction.
use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, Keywords, card_by_name};
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{Action, DeckSpec, create_game_in_format};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{Artifact, Aura, GameFormat, GameState, Phase, Site};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap_or_else(|| panic!("unknown card: {name}"))
}

/// A Valley on every square, which player 1 controls. It's player 0's turn.
fn realm() -> GameState {
    let deck = || DeckSpec { avatar: card("Sorcerer"), atlas: vec![], spellbook: vec![], collection: vec![] };
    let mut state = create_game_in_format([deck(), deck()], 7, 0, GameFormat::Constructed);
    (state.phase, state.turn) = (Phase::Main, 3);
    for sq in 0..20 {
        put_site(&mut state, "Valley", sq);
    }
    state
}

fn put_site(state: &mut GameState, name: &str, sq: u8) {
    state.sites[usize::from(sq)] = Some(Site::played(card(name), 1, sq));
}

fn put(state: &mut GameState, name: &str, player: u8, sq: u8, region: Region) -> u16 {
    let id = summon_token_at(state, name, player, sq, region).unwrap();
    let index = state.unit_index(id).unwrap();
    state.units[index].entered_turn = 1;
    id
}

/// Whether the player chooses how the unit gets to this square.
#[track_caller]
fn chooses_route(state: &GameState, unit: u16, sq: u8) -> bool {
    chooses_route_to(state, unit, Loc { sq, region: Region::Surface })
}

#[track_caller]
fn chooses_route_to(state: &GameState, unit: u16, dest: Loc) -> bool {
    let offered = expand_actions_with(state, 0, &StaticScriptRegistry::build());
    let routes = offered.iter().filter(|action| matches!(action,
        Action::MoveByPath { unit_id, path, .. } if *unit_id == unit && path.steps().last() == Some(dest)
    )).count();
    let plain = offered.contains(&Action::MoveUnit { unit_id: unit, dest });
    assert_ne!(plain, routes > 0, "it can get there, in one way or the other");
    routes > 1
}

#[test]
fn a_site_that_acts_on_passers_by_makes_the_route_a_choice() {
    for (site, matters) in [
        ("Valley", false), ("Troll Bridge", true), ("Old Mortimer's Den", true), ("Dark Alley", true),
        ("Bottomless Pit", true), ("The Void", true), ("Pilgrim's Shrine", true), ("Dread Thicket", true),
    ] {
        let mut state = realm();
        put_site(&mut state, site, 7);
        if site == "Pilgrim's Shrine" {
            state.sites[7].as_mut().unwrap().ward = true;
        }
        let rider = put(&mut state, "Snallygaster", 0, 6, Region::Surface);
        assert_eq!(chooses_route(&state, rider, 12), matters, "{site}");
    }
}

#[test]
fn a_minion_that_waits_below_makes_the_route_a_choice() {
    for waiting in ["Awakened Mummies", "Pass-plug Serpent"] {
        let mut state = realm();
        let rider = put(&mut state, "Snallygaster", 0, 6, Region::Surface);
        assert!(!chooses_route(&state, rider, 12));
        put(&mut state, waiting, 1, 7, Region::Underground);
        assert!(chooses_route(&state, rider, 12), "{waiting}");
    }
}

#[test]
fn an_undead_that_enters_the_arcades_row_moves_freely_from_there() {
    let mut state = realm();
    put_site(&mut state, "Bottomless Pit", 5);
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id, card: card("Arcade of Bones"), owner: 0, controller: 0, sq: 9, region: Region::Surface,
        carried_by: None, tapped: false, facing: 0,
    });
    let skeleton = put(&mut state, "Skeleton", 0, 12, Region::Surface);
    assert!(chooses_route(&state, skeleton, 7), "it can look into the Pit on the way");
}

#[test]
fn a_bearer_that_passes_an_infusion_factory_chooses_its_route() {
    let mut state = realm();
    put_site(&mut state, "Infusion Factory", 0);
    let rider = put(&mut state, "Snallygaster", 0, 10, Region::Surface);
    assert!(!chooses_route(&state, rider, 6));
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id, card: card("Lance"), owner: 0, controller: 0, sq: 10, region: Region::Surface,
        carried_by: Some(rider), tapped: false, facing: 0,
    });
    assert!(chooses_route(&state, rider, 6), "its Lance wakes up at 5, but not at 11");

    // It carries a Foot Soldier that holds the Lance.
    let soldier = put(&mut state, "Foot Soldier", 0, 10, Region::Surface);
    let slot = state.unit_index(soldier).unwrap();
    state.units[slot].carried_by = Some(rider);
    state.artifacts[0].carried_by = Some(soldier);
    assert!(chooses_route(&state, rider, 6));
}

#[test]
fn an_army_that_leaves_skeletons_behind_chooses_where_it_goes() {
    let mut state = realm();
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id, card: card("Arcade of Bones"), owner: 0, controller: 0, sq: 9, region: Region::Surface,
        carried_by: None, tapped: false, facing: 0,
    });
    let skeleton = put(&mut state, "Skeleton", 0, 12, Region::Surface);
    assert!(!chooses_route(&state, skeleton, 7));
    let army = put(&mut state, "Army of the Dead", 0, 12, Region::Surface);
    assert!(chooses_route(&state, army, 7), "it may go on to 8 and come back");
}

#[test]
fn rest_in_peace_makes_a_passing_spirits_route_a_choice() {
    let mut state = realm();
    let spirit = put(&mut state, "Cloud Spirit", 0, 2, Region::Surface);
    assert!(!chooses_route(&state, spirit, 12));
    let id = state.alloc_id();
    state.auras.push(Aura {
        id, card: card("Rest in Peace"), owner: 1, controller: 1, sq_mask: 1 << 7, entered_turn: 1,
        entered_at: 1, animation: None, copied_from: None, mesmerism: None, border: None,
    });
    assert!(chooses_route(&state, spirit, 12));
}

#[test]
fn a_peace_offering_on_board_makes_the_route_a_choice() {
    let mut state = realm();
    let airship = put(&mut state, "Zephyranne Airship", 0, 6, Region::Surface);
    assert!(!chooses_route(&state, airship, 12));
    let offering = put(&mut state, "Peace Offering", 0, 6, Region::Surface);
    let index = state.unit_index(offering).unwrap();
    state.units[index].carried_by = Some(airship);
    assert!(chooses_route(&state, airship, 12), "each site it enters may be given the Offering");
}

#[test]
fn a_place_that_strips_a_mark_or_silences_equipment_makes_the_route_a_choice() {
    // Each of them reaches square 11, on one of the shortest routes, but not square 7.
    for (mark, source, matters) in [
        ("", "Order of the Pale Worm", false), ("Ward", "Order of the Pale Worm", true), ("Stealth", "Order of the Pale Worm", false),
        ("", "Watchtower", false), ("Ward", "Watchtower", false), ("Stealth", "Watchtower", true),
        ("Stealth", "Hunting Party", true),
    ] {
        let mut state = realm();
        let mover = put(&mut state, "Snallygaster", 0, 6, Region::Surface);
        let slot = state.unit_index(mover).unwrap();
        (state.units[slot].ward, state.units[slot].stealth) = (mark == "Ward", mark == "Stealth");
        if source == "Watchtower" {
            put_site(&mut state, source, 15);
        } else {
            put(&mut state, source, 1, 15, Region::Surface);
        }
        assert_eq!(chooses_route(&state, mover, 12), matters, "{mark}, {source}");
    }

    let mut state = realm();
    let walker = put(&mut state, "Foot Soldier", 0, 6, Region::Surface);
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id, card: card("Seven-League Boots"), owner: 0, controller: 0, sq: 6, region: Region::Surface,
        carried_by: Some(walker), tapped: false, facing: 0,
    });
    assert!(!chooses_route(&state, walker, 12));
    let id = state.alloc_id();
    state.auras.push(Aura {
        id, card: card("Acid Rain"), owner: 1, controller: 1, sq_mask: 1 << 2 | 1 << 3 | 1 << 7 | 1 << 8, entered_turn: 1,
        entered_at: 1, animation: None, copied_from: None, mesmerism: None, border: None,
    });
    assert!(chooses_route(&state, walker, 12), "the Boots stop working at 7");
}

#[test]
fn a_minion_that_dries_up_sites_chooses_which_ones_it_crosses() {
    let mut state = realm();
    put_site(&mut state, "Pond", 7);
    let rats = put(&mut state, "Granary Rats", 0, 6, Region::Surface);
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id, card: card("Seven-League Boots"), owner: 0, controller: 0, sq: 6, region: Region::Surface,
        carried_by: Some(rats), tapped: false, facing: 0,
    });
    assert!(!chooses_route(&state, rats, 12));
    put(&mut state, "Frog", 1, 7, Region::Underwater);
    assert!(chooses_route(&state, rats, 12), "the Frog dies if they cross 7, but not if they go round");
}

#[test]
fn a_burrowing_mount_chooses_where_it_leaves_its_avatar() {
    let mut state = realm();
    let mount = put(&mut state, "Snallygaster", 0, 6, Region::Surface);
    let slot = state.unit_index(mount).unwrap();
    state.units[slot].extra_keywords.0 |= Keywords::BURROWING;
    let below = Loc { sq: 7, region: Region::Underground };
    assert!(!chooses_route_to(&state, mount, below));
    let avatar = state.players[0].avatar_unit_id;
    let slot = state.unit_index(avatar).unwrap();
    (state.units[slot].sq, state.units[slot].carried_by) = (6, Some(mount));
    assert!(chooses_route_to(&state, mount, below), "the Avatar stays at 6 or at 7");
}
