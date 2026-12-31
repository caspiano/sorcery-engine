use sorcery_engine::session::Player;
use sorcery_engine::engine::SlotOrder;
use sorcery_engine::engine::SiteSelection;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::{
    geometry::occupied_squares,
    observation::observe_for_policy,
    query::{View, validate_world},
    relocate::{Relocation, plan_move},
    world::Location,
};
use sorcery_engine::effects::{HookKind, TraceHit, summon_token_at};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{Region, bit};
use sorcery_engine::state::{Artifact, Aura, GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let deck = || DeckSpec {
        avatar: card("Sorcerer"),
        spellbook: vec![],
        atlas: vec![],
        collection: vec![],
    };
    let mut state = create_game_in_format(
        [deck(), deck()],
        1,
        0,
        GameFormat::Constructed,
    );
    state.turn = 3;
    state.phase = Phase::Main;
    for (square, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Valley"), 0, square as u8));
    }
    state.gain_mana(0, 10);
    state.players[0].hand.push(card("Earthquake"));
    state
}

fn cast(state: &GameState) -> Action {
    Action::CastMagic {
        hand_idx: 0,
        caster_id: state.players[0].avatar_unit_id,
        target_sq: None,
        target_unit: None,
    }
}

fn move_square<const N: usize>(order: [u8; N]) -> Action {
    Action::ChooseSites { sites: SiteSelection::Permutation { anchor: 6, order: SlotOrder::new(&order).unwrap() } }
}

fn act(state: &mut GameState, action: Action) -> Vec<TraceHit> {
    let mut trace = Vec::new();
    apply_action_with::<true, _>(state, 0, action, &StaticScriptRegistry::build(), &mut trace)
        .unwrap();
    trace
}

fn add_minion(state: &mut GameState, name: &str, player: u8, square: u8) -> u16 {
    summon_token_at(state, name, player, square, Region::Surface).unwrap()
}

#[test]
fn earthquake_rotates_sites_simultaneously_then_buries_only_legal_occupants() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.sites[6] = Some(Site::played(card("Bottomless Pit"), 0, 6));
    state.sites[7] = Some(Site::played(card("Pond"), 1, 7));
    state.sites[11] = Some(Site::played(card("Spire"), 0, 11));
    state.units[0].sq = 6;
    let avatar = state.units[0].id;
    let laborer = add_minion(&mut state, "Cave Trolls", 1, 6);
    let trapped = add_minion(&mut state, "Field Laborers", 1, 6);
    let warded = state.unit_index(laborer).unwrap();
    state.units[warded].ward = true;
    let water = add_minion(&mut state, "Foot Soldier", 0, 7);
    let giant = add_minion(&mut state, "Mountain Giant", 0, 6);
    let cargo = state.alloc_id();
    state.artifacts.push(Artifact {
        id: cargo,
        card: card("Bull Whip"),
        owner: 0,
        controller: 0,
        sq: 6,
        region: Region::Surface,
        carried_by: Some(avatar),
        facing: 0,
        tapped: false,
    });
    let aura = state.alloc_id();
    let footprint = bit(5) | bit(6) | bit(10) | bit(11);
    state.auras.push(Aura {
        id: aura,
        card: card("Silence"),
        owner: 0,
        controller: 0,
        sq_mask: footprint,
        entered_turn: 1,
        entered_at: 1,
        animation: None,
        copied_from: None,
        mesmerism: None,
        border: None,
    });
    let spell = cast(&state);
    assert!(expand_actions_with(&state, 0, &registry).contains(&spell));
    act(&mut state, spell);
    assert!(state.players[0].hand.is_empty());
    assert!(state.players[0].cemetery.is_empty());

    let choice = move_square([1, 2, 0, 3]);
    let choices = expand_actions_with(&state, 0, &registry);
    assert!(choices.contains(&choice));
    assert_eq!(state.pending_choice_source(Player::P0, choice), Some(card("Earthquake")));
    assert_eq!(state.pending_choice_source(Player::P1, choice), None);
    assert_eq!(
        observe_for_policy(&state, 0u8.try_into().unwrap(), &registry).visible_choices,
        choices
    );
    assert!(expand_actions_with(&state, 1, &registry).is_empty());
    let before = format!("{state:?}");
    for (player, invalid) in [
        (1, choice),
        (0, move_square([1, 0, 2])),
        (0, Action::ChooseSites { sites: SiteSelection::Subset(1 << 6) }),
        (
            0,
            Action::ChooseSites {
                sites: SiteSelection::Permutation {
                    anchor: 19,
                    order: SlotOrder::new(&[0, 1, 2, 3]).unwrap(),
                },
            },
        ),
    ] {
        assert!(
            apply_action_with::<true, _>(&mut state, player, invalid, &registry, &mut vec![])
                .is_err()
        );
        assert_eq!(format!("{state:?}"), before);
    }

    let trace = act(&mut state, choice);
    assert_eq!(state.sites[6].unwrap().card, card("Spire"));
    assert_eq!(state.sites[7].unwrap().card, card("Bottomless Pit"));
    let pond = state.sites[11].unwrap();
    assert_eq!(
        (pond.card, pond.owner, pond.controller),
        (card("Pond"), 1, 1)
    );
    let unit = |id| &state.units[state.unit_index(id).unwrap()];
    assert_eq!((unit(avatar).sq, unit(avatar).region), (7, Region::Surface));
    assert_eq!(
        (unit(laborer).sq, unit(laborer).region, unit(laborer).ward),
        (7, Region::Underground, true)
    );
    assert!(state.unit_index(trapped).is_none());
    assert_eq!(
        state.players[1].cemetery.as_slice(),
        [card("Field Laborers")]
    );
    assert_eq!((unit(water).sq, unit(water).region), (11, Region::Surface));
    assert_eq!(unit(giant).region, Region::Surface);
    assert_eq!(
        occupied_squares(unit(giant)),
        bit(6) | bit(7) | bit(11) | bit(12)
    );
    assert_eq!(state.auras[0].sq_mask, footprint);
    let cargo = state
        .artifacts
        .iter()
        .find(|artifact| artifact.id == cargo)
        .unwrap();
    assert_eq!(
        (cargo.sq, cargo.region, cargo.carried_by),
        (7, Region::Underground, None)
    );
    assert_eq!(
        trace
            .iter()
            .filter(|event| matches!(event.hook_kind, HookKind::SiteShift { .. }))
            .count(),
        3
    );
    assert!(
        !trace
            .iter()
            .any(|event| event.hook_kind == HookKind::SiteMovement)
    );
    assert_eq!(state.players[0].cemetery.as_slice(), [card("Earthquake")]);
    assert!(!state.has_pending_response());
    assert!(validate_world(View::new(&state)).is_ok());
    assert!(
        apply_action_with::<true, _>(&mut state, 0, choice, &registry, &mut vec![]).is_err()
    );
}

#[test]
fn earthquake_can_bury_without_moving_sites_and_preserves_void_and_anchored_sites() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.sites[6] = Some(Site::played(card("Bedrock"), 0, 6));
    state.sites[7] = None;
    state.sites[11] = Some(Site::played(card("Valley"), 1, 11));
    state.sites[12] = Some(Site::played(card("Edge of the World"), 0, 12));
    let minion = add_minion(&mut state, "Cave Trolls", 0, 6);
    let spell = cast(&state);
    act(&mut state, spell);
    let identity = move_square([0, 1, 2, 3]);
    let choices = expand_actions_with(&state, 0, &registry);
    assert!(choices.contains(&identity));
    // Swapping Bedrock, Void, or stranding Edge of the World is unavailable.
    for invalid in [[2, 1, 0, 3], [0, 3, 2, 1], [0, 1, 3, 2]] {
        assert!(!choices.contains(&move_square(invalid)));
    }
    let trace = act(&mut state, identity);
    assert_eq!(state.sites[6].unwrap().card, card("Bedrock"));
    assert!(state.sites[7].is_none());
    assert_eq!(state.sites[12].unwrap().card, card("Edge of the World"));
    let unit = state.units[state.unit_index(minion).unwrap()];
    assert_eq!((unit.sq, unit.region), (6, Region::Underground));
    assert!(
        !trace
            .iter()
            .any(|event| matches!(event.hook_kind, HookKind::SiteShift { .. }))
    );
    assert_eq!(state.players[0].cemetery.as_slice(), [card("Earthquake")]);
}

/// A Keening Banshee and a Mountain Giant at the same site, one of them carrying the other and one holding Blightstone.
fn blighted_pair(giant_rides: bool, giant_holds: bool) -> (GameState, [u16; 2]) {
    let mut state = realm();
    state.sites[12] = Some(Site::played(card("Pond"), 0, 12));
    let banshee = add_minion(&mut state, "Keening Banshee", 0, 11);
    let giant = add_minion(&mut state, "Mountain Giant", 0, 11);
    let (rider, carrier) = if giant_rides { (giant, banshee) } else { (banshee, giant) };
    let slot = state.unit_index(rider).unwrap();
    state.units[slot].carried_by = Some(carrier);
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card("Blightstone"),
        owner: 0,
        controller: 0,
        sq: 11,
        region: Region::Surface,
        carried_by: Some(if giant_holds { giant } else { banshee }),
        facing: 0,
        tapped: false,
    });
    assert_eq!(validate_world(View::new(&state)), Ok(()));
    (state, [banshee, giant])
}

/// Blightstone stops disabling its site once it's below the surface. A pond moved there is water again as soon as the
/// stone is buried, and everything buried with a large minion must follow.
#[test]
fn burying_blightstone_with_a_large_minion_uncovers_the_water() {
    let registry = StaticScriptRegistry::build();
    for (giant_rides, giant_holds) in [(true, true), (true, false), (false, true), (false, false)] {
        let (mut state, _) = blighted_pair(giant_rides, giant_holds);
        let spell = cast(&state);
        act(&mut state, spell);
        let mut drowned = 0;
        for reply in expand_actions_with(&state, 0, &registry) {
            let mut next = state.clone();
            act(&mut next, reply);
            assert_eq!(validate_world(View::new(&next)), Ok(()), "{reply:?}");
            let stone = next.artifacts[0];
            // Neither minion can live underwater, so the stone is left there.
            if stone.region == Region::Underwater {
                assert_eq!((next.units.len(), stone.carried_by), (2, None), "{reply:?}");
                drowned += 1;
            }
        }
        // Large minions stay where they are with everything they carry. A Banshee on its own feet moves with
        // its site, and takes the stone it holds away from the pond.
        assert_eq!(drowned > 0, giant_holds || !giant_rides, "giant rides {giant_rides}, holds {giant_holds}");
    }
}

/// The same holds when a minion goes below on its own instead of with everything else at the site.
#[test]
fn a_large_minion_and_its_cargo_reach_the_same_side_of_the_waterline() {
    for (giant_rides, giant_holds) in [(true, true), (true, false), (false, true), (false, false)] {
        for alone in [false, true] {
            let (mut state, [banshee, giant]) = blighted_pair(giant_rides, giant_holds);
            state.sites.swap(11, 12);
            for sq in [11, 12] { state.sites[sq].as_mut().unwrap().sq = sq as u8; }
            let mover = if giant_rides { banshee } else { giant };
            if alone {
                // Without a rider the move takes a shorter path.
                for unit in state.units.iter_mut() { unit.carried_by = None; }
                state.artifacts[0].carried_by = Some(giant);
            }
            let mover = if alone { giant } else { mover };
            let below = Location { square: 11.try_into().unwrap(), region: Region::Underground };
            plan_move(&mut state, mover.try_into().unwrap(), below, Relocation::Forced).unwrap().commit();
            assert_eq!(validate_world(View::new(&state)), Ok(()));
            assert_eq!((state.artifacts[0].region, state.artifacts[0].carried_by.is_some()), (Region::Underwater, true));
        }
    }
}
