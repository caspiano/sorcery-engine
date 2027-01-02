//! A move is offered without its route only if the route makes no difference.
//!
//! `movement::route_choice` checks that in whole games. Here is one scene for each kind of reaction.
use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, Keywords, card_by_name};
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{Action, DeckSpec, apply_action_with, create_game_in_format};
use sorcery_engine::grid::{Border, CardinalDirection, Loc, Region};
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
fn a_mover_that_is_silenced_only_at_first_still_chooses_its_route() {
    for (site, matters) in [("Valley", false), ("Troll Bridge", true)] {
        let mut state = realm();
        put_site(&mut state, site, 12);
        let scout = put(&mut state, "Swiven Scout", 0, 6, Region::Surface);
        let id = state.alloc_id();
        state.auras.push(Aura {
            id, card: card("Silence"), owner: 1, controller: 1, sq_mask: 1 << 6, entered_turn: 1,
            entered_at: 1, animation: None, copied_from: None, mesmerism: None, border: None,
        });
        assert_eq!(chooses_route(&state, scout, 12), matters, "{site}");
    }
}

// Highgate Guide protects nearby allies from sites, and Old Mortimer's Den kills a minion that enters.
#[test]
fn a_mover_that_leaves_its_guide_before_a_deadly_site_chooses_its_route() {
    for (site, matters) in [("Valley", false), ("Old Mortimer's Den", true)] {
        let mut state = realm();
        put_site(&mut state, site, 8);
        put(&mut state, "Highgate Guide", 0, 6, Region::Surface);
        let mover = put(&mut state, "Snallygaster", 0, 7, Region::Surface);
        assert_eq!(chooses_route(&state, mover, 13), matters, "{site}");
    }
}

// Khamaseen Mummy: "Whenever this unburrows, you may trigger the Genesis of a nearby Desert."
#[test]
fn a_minion_that_acts_when_it_unburrows_chooses_where_it_does() {
    for (site, matters) in [("Valley", false), ("Remote Desert", true)] {
        let mut state = realm();
        put_site(&mut state, site, 1);
        let minion = put(&mut state, "Khamaseen Mummy", 0, 6, Region::Underground);
        let id = state.alloc_id();
        state.artifacts.push(Artifact {
            id, card: card("Seven-League Boots"), owner: 0, controller: 0, sq: 6, region: Region::Underground,
            carried_by: Some(minion), tapped: false, facing: 0,
        });
        assert_eq!(chooses_route(&state, minion, 7), matters, "{site}");
    }
}

// Blightstone: "This site is disabled." Kingdom of Agartha lets all minions live underground.
#[test]
fn an_artifact_that_acts_where_it_goes_makes_the_route_a_choice() {
    for (artifact, matters) in [("Ring of Morrigan", false), ("Blightstone", true)] {
        let mut state = realm();
        put_site(&mut state, "Kingdom of Agartha", 7);
        put(&mut state, "Frog", 1, 12, Region::Underground);
        let mover = put(&mut state, "Snallygaster", 0, 6, Region::Surface);
        let id = state.alloc_id();
        state.artifacts.push(Artifact {
            id, card: card(artifact), owner: 0, controller: 0, sq: 6, region: Region::Surface,
            carried_by: Some(mover), tapped: false, facing: 0,
        });
        assert_eq!(chooses_route(&state, mover, 12), matters, "{artifact}");
    }
}

// Wicked Witch: "Other nearby minions have -2 power."
#[test]
fn a_rider_that_weakens_a_wounded_minion_makes_the_route_a_choice() {
    for (damage, matters) in [(0, false), (1, true)] {
        let mut state = realm();
        let mount = put(&mut state, "Phantom Steed", 0, 5, Region::Surface);
        let witch = put(&mut state, "Wicked Witch", 0, 5, Region::Surface);
        let slot = state.unit_index(witch).unwrap();
        state.units[slot].carried_by = Some(mount);
        let wounded = put(&mut state, "Bosk Troll", 1, 12, Region::Surface);
        let slot = state.unit_index(wounded).unwrap();
        state.units[slot].damage = damage;
        assert_eq!(chooses_route(&state, mount, 1), matters, "{damage}");
    }
}

// Pristine Paradise is a water site only while it's empty.
#[test]
fn a_swimmer_chooses_how_it_enters_a_site_that_dries_up_around_it() {
    for (site, matters) in [("Pond", false), ("Pristine Paradise", true)] {
        let mut state = realm();
        put_site(&mut state, "Pond", 6);
        put_site(&mut state, site, 7);
        let knight = put(&mut state, "Sir Pelleas", 0, 6, Region::Surface);
        let below = Loc { sq: 7, region: Region::Underwater };
        assert_eq!(chooses_route_to(&state, knight, below), matters, "{site}");
    }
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

#[test]
fn a_mount_chooses_a_way_that_its_rider_can_follow() {
    let scene = |rider: &str| {
        let mut state = realm();
        let mount = put(&mut state, "Snallygaster", 0, 6, Region::Surface);
        let rider = put(&mut state, rider, 0, 6, Region::Surface);
        let slot = state.unit_index(rider).unwrap();
        state.units[slot].carried_by = Some(mount);
        (state, mount)
    };
    for (rider, matters) in [("Foot Soldier", false), ("Skeleton", true)] {
        let (mut state, mount) = scene(rider);
        assert!(!chooses_route(&state, mount, 12));
        let id = state.alloc_id();
        state.artifacts.push(Artifact {
            id, card: card("Crucifix"), owner: 1, controller: 1, sq: 7, region: Region::Surface,
            carried_by: None, tapped: false, facing: 0,
        });
        assert_eq!(chooses_route(&state, mount, 12), matters, "no Evil minion can enter 7: {rider}");
    }
    for (rider, matters) in [("Foot Soldier", true), ("Bosk Troll", false)] {
        let (mut state, mount) = scene(rider);
        let id = state.alloc_id();
        let border = Border { square: 6, direction: CardinalDirection::East };
        state.auras.push(Aura {
            id, card: card("Wall of Air"), owner: 1, controller: 1, sq_mask: 1 << 6 | 1 << 7, entered_turn: 1,
            entered_at: 1, animation: None, copied_from: None, mesmerism: None, border: Some(border),
        });
        assert_eq!(chooses_route(&state, mount, 12), matters, "the Wall only stops the weak: {rider}");
    }
}

/// A mount at 6 with its rider, which both belong to player 0.
fn ridden(mount: &str, rider: &str) -> (GameState, u16, u16) {
    let mut state = realm();
    let [mount, rider] = [mount, rider].map(|name| put(&mut state, name, 0, 6, Region::Surface));
    let slot = state.unit_index(rider).unwrap();
    state.units[slot].carried_by = Some(mount);
    (state, mount, rider)
}

// What a rider does or loses on the way counts as much as what happens to its mount.
#[test]
fn a_rider_that_changes_on_the_way_makes_the_route_a_choice() {
    for (rider, matters) in [("Foot Soldier", false), ("Aethermoeba", true)] {
        let (state, mount, _) = ridden("Snallygaster", rider);
        assert_eq!(chooses_route(&state, mount, 12), matters, "it grows over the sites that it passes: {rider}");
    }
    for (rider, matters) in [("Foot Soldier", false), ("Scent Hounds", true)] {
        let (mut state, mount, _) = ridden("Snallygaster", rider);
        let hidden = put(&mut state, "Foot Soldier", 1, 3, Region::Surface);
        let slot = state.unit_index(hidden).unwrap();
        state.units[slot].stealth = true;
        assert_eq!(chooses_route(&state, mount, 12), matters, "only 7 is near the hidden enemy: {rider}");
    }
    for (rider, matters) in [("Foot Soldier", false), ("Giant Shark", true)] {
        let (mut state, mount, _) = ridden("Snallygaster", rider);
        for sq in [6, 7, 12] { put_site(&mut state, "Stream", sq); }
        assert_eq!(chooses_route(&state, mount, 12), matters, "its mount moves in the Shark's water: {rider}");
    }
}

// Humming Hummocks: "Until your next turn, nearby allies are Protected from all but units." Boots don't help there.
#[test]
fn a_place_that_ends_a_movement_bonus_makes_the_route_a_choice() {
    let registry = StaticScriptRegistry::build();
    for (site, matters) in [("Valley", false), ("Humming Hummocks", true)] {
        let mut state = realm();
        state.sites[3].as_mut().unwrap().controller = 0;
        state.sites[8] = None;
        state.players[0].hand = vec![card(site)];
        apply_action_with::<false, _>(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 8 }, &registry, &mut vec![]).unwrap();
        let bearer = put(&mut state, "Foot Soldier", 0, 10, Region::Surface);
        let id = state.alloc_id();
        state.artifacts.push(Artifact {
            id, card: card("Seven-League Boots"), owner: 0, controller: 0, sq: 10, region: Region::Surface,
            carried_by: Some(bearer), tapped: false, facing: 0,
        });
        assert_eq!(chooses_route(&state, bearer, 16), matters, "the bearer may pass 12: {site}");
    }
}

// Bower of Bliss: "Mortals in the realm become Beasts and are silenced." Highgate Guide protects nearby allies from sites.
#[test]
fn a_mover_that_leaves_its_protection_is_offered_only_what_it_can_reach() {
    for (bower, reaches) in [(false, true), (true, false)] {
        let mut state = realm();
        if bower { put_site(&mut state, "Bower of Bliss", 4); }
        put(&mut state, "Highgate Guide", 0, 5, Region::Surface);
        let ship = put(&mut state, "Zephyranne Airship", 0, 5, Region::Surface);
        let offered = expand_actions_with(&state, 0, &StaticScriptRegistry::build());
        let goes = |sq| offered.iter().any(|action| match *action {
            Action::MoveUnit { unit_id, dest } => (unit_id, dest.sq) == (ship, sq),
            Action::MoveByPath { unit_id, path, .. } => unit_id == ship && path.steps().last().is_some_and(|to| to.sq == sq),
            _ => false,
        });
        assert!(goes(7), "the Guide protects it until its second step");
        assert_eq!(goes(8), reaches, "silenced at 7, it has no Movement left: {bower}");
    }
}

// A Midsummer Night's Dream: "Dispel if there are no Faeries here."
#[test]
fn a_carrier_that_can_take_the_last_faerie_out_of_the_dream_chooses_its_route() {
    for other_faerie in [true, false] {
        let mut state = realm();
        let id = state.alloc_id();
        state.auras.push(Aura {
            id, card: card("A Midsummer Night's Dream"), owner: 0, controller: 0, sq_mask: 1 << 6 | 1 << 7 | 1 << 11 | 1 << 12,
            entered_turn: 1, entered_at: 1, animation: None, copied_from: None, mesmerism: None, border: None,
        });
        if other_faerie { put(&mut state, "Ribble Boggart", 0, 11, Region::Surface); }
        let steed = put(&mut state, "Phantom Steed", 0, 7, Region::Surface);
        let boggart = put(&mut state, "Ribble Boggart", 0, 7, Region::Surface);
        let index = state.unit_index(boggart).unwrap();
        state.units[index].carried_by = Some(steed);
        assert_eq!(chooses_route(&state, steed, 6), !other_faerie, "{other_faerie}");
    }
}

// Skirmishers of Mu: "may perform a ranged strike from any location along their path."
#[test]
fn skirmishers_that_move_2_steps_choose_where_they_can_shoot_from() {
    let mut state = realm();
    let skirmishers = put(&mut state, "Skirmishers of Mu", 0, 9, Region::Surface);
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id, card: card("Wings of Invention"), owner: 0, controller: 0, sq: 9, region: Region::Surface,
        carried_by: Some(skirmishers), tapped: false, facing: 0,
    });
    assert!(chooses_route(&state, skirmishers, 3));
}

// Updraft Ridge: "Airborne minions atop Updraft Ridge move freely away." Highgate Guide protects allies from sites.
#[test]
fn an_airship_that_carries_a_guide_gets_no_free_step_from_updraft_ridge() {
    for guided in [false, true] {
        let mut state = realm();
        put_site(&mut state, "Updraft Ridge", 1);
        let ship = put(&mut state, "Zephyranne Airship", 0, 4, Region::Surface);
        let rider = put(&mut state, if guided { "Highgate Guide" } else { "Foot Soldier" }, 0, 4, Region::Surface);
        let index = state.unit_index(rider).unwrap();
        state.units[index].carried_by = Some(ship);
        let far = Loc { sq: 0, region: Region::Surface };
        let reaches = expand_actions_with(&state, 0, &StaticScriptRegistry::build()).iter().any(|action| match *action {
            Action::MoveUnit { unit_id, dest } => unit_id == ship && dest == far,
            Action::MoveByPath { unit_id, path, .. } => unit_id == ship && path.steps().last() == Some(far),
            _ => false,
        });
        assert_eq!(reaches, !guided, "the fourth step: {guided}");
    }
}

// "Dies if it leaves its summoning site." It drops what it carries where its first step takes it.
#[test]
fn a_castle_haunt_chooses_where_it_leaves_its_summoning_site_to() {
    for (name, matters) in [("Foot Soldier", false), ("Castle Haunt", true)] {
        let mut state = realm();
        let unit = put(&mut state, name, 0, 7, Region::Surface);
        sorcery_engine::effects::conjure_artifact_for(&mut state, "Seven-League Boots", 0, 7, Region::Surface, Some(unit));
        assert_eq!(chooses_route(&state, unit, 13), matters, "{name}");
    }
}

// "Moves freely between land sites not occupied by other units." Pristine Paradise is a water site only while it's empty,
// so the Strider leaves it freely and then pays to come back.
#[test]
fn an_outback_strider_finishes_every_route_that_it_is_offered() {
    let mut state = realm();
    put_site(&mut state, "Pristine Paradise", 6);
    // This one makes the route matter.
    put_site(&mut state, "Dread Thicket", 0);
    let strider = put(&mut state, "Outback Strider", 0, 6, Region::Surface);
    put(&mut state, "Foot Soldier", 1, 8, Region::Surface);
    let registry = StaticScriptRegistry::build();
    let routes: Vec<_> = expand_actions_with(&state, 0, &registry).into_iter().filter_map(|action| match action {
        Action::MoveByPath { unit_id, path, .. } if unit_id == strider => path.steps().last().map(|dest| (action, path, dest)),
        _ => None,
    }).collect();
    assert!(routes.iter().any(|(_, _, dest)| dest.sq == 8), "one step onto the occupied site");
    for (action, path, dest) in routes {
        let mut state = state.clone();
        apply_action_with::<false, _>(&mut state, 0, action, &registry, &mut Vec::new()).unwrap();
        let unit = &state.units[state.unit_index(strider).unwrap()];
        assert_eq!((unit.sq, unit.region), (dest.sq, dest.region), "{:?}", path.steps().collect::<Vec<_>>());
    }
}

// Blightstone: "This site is disabled." A site wakes up once its visitor takes the stone away, and falls asleep when the
// stone comes.
#[test]
fn a_unit_that_takes_along_what_silences_a_site_chooses_its_route() {
    for (site, sq) in [("Briar Patch", 6), ("Dread Thicket", 6), ("Infusion Factory", 6), ("Kingdom of Agartha", 7)] {
        for (item, matters) in [("Bull Whip", site == "Infusion Factory"), ("Blightstone", true)] {
            let mut state = realm();
            let unit = put(&mut state, "Zephyranne Airship", 0, 6, Region::Surface);
            sorcery_engine::effects::conjure_artifact_for(&mut state, item, 0, 6, Region::Surface, Some(unit));
            if matters { put_site(&mut state, site, sq); }
            assert_eq!(chooses_route(&state, unit, 7), matters, "{item}, {site}");
        }
    }
}

// Order of the Sacred Oak: "Your opponent can't destroy nearby sites." An Edge of the World with no void beside it stays
// only while the Order is near.
#[test]
fn a_unit_that_protects_a_stranded_site_chooses_whether_it_leaves_it() {
    for (name, matters) in [("Foot Soldier", false), ("Order of the Sacred Oak", true)] {
        let mut state = realm();
        let unit = put(&mut state, name, 0, 7, Region::Surface);
        sorcery_engine::effects::conjure_artifact_for(&mut state, "Seven-League Boots", 0, 7, Region::Surface, Some(unit));
        if matters { put_site(&mut state, "Edge of the World", 2); }
        assert_eq!(chooses_route(&state, unit, 8), matters, "{name}");
    }
}

#[test]
fn a_burrower_in_pristine_paradise_chooses_how_it_goes_below() {
    for (site, matters) in [("Valley", false), ("Pristine Paradise", true)] {
        let mut state = realm();
        put_site(&mut state, site, 6);
        put_site(&mut state, "Pond", 5);
        let unit = put(&mut state, "Putrid Presence", 0, 6, Region::Surface);
        sorcery_engine::effects::conjure_artifact_for(&mut state, "Seven-League Boots", 0, 6, Region::Surface, Some(unit));
        assert_eq!(chooses_route_to(&state, unit, Loc { sq: 6, region: Region::Underground }), matters, "{site}");
    }
}
