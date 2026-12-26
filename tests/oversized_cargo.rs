use sorcery_engine::engine::Placement;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, Keywords, card_by_name};
use sorcery_engine::ecs::{
    geometry::occupied_squares,
    query::{View, validate_world},
};
use sorcery_engine::effects::{HookKind, TraceHit, summon_token_at};
use sorcery_engine::engine::{
    Action, CastSource, CastTarget, DeckChoice, DeckSpec, DisplaceTarget, FootprintRotation,
    SwapTarget, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{Border, CardinalDirection, Loc, Region, bit};
use sorcery_engine::state::{Artifact, Aura, GameFormat, GameState, Phase, Site, Unit};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn surface(sq: u8) -> Loc {
    Loc {
        sq,
        region: Region::Surface,
    }
}

fn unit(state: &GameState, id: u16) -> &Unit {
    &state.units[state.unit_index(id).unwrap()]
}

fn act(state: &mut GameState, action: Action) -> Vec<TraceHit> {
    let registry = StaticScriptRegistry::build();
    assert!(
        expand_actions_with(state, 0, &registry).contains(&action),
        "{action:?}"
    );
    let mut trace = Vec::new();
    apply_action_with::<true, _>(state, 0, action, &registry, &mut trace).unwrap();
    trace
}

fn realm(bearer_sq: u8) -> (GameState, u16, u16, u16) {
    realm_with_carrier(bearer_sq, "Beast of Burden")
}

fn realm_with_carrier(
    bearer_sq: u8,
    carrier_name: &str,
) -> (GameState, u16, u16, u16) {
    let deck = || DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![],
        spellbook: vec![],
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
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(
            card(if sq == 0 { "Spire" } else { "Valley" }),
            0,
            sq as u8,
        ));
    }
    let carrier = summon_token_at(&mut state, carrier_name, 0, bearer_sq, Region::Surface).unwrap();
    let slot = state.unit_index(carrier).unwrap();
    state.units[slot].entered_turn = 0;
    let giant = summon_token_at(&mut state, "Mountain Giant", 0, 6, Region::Surface).unwrap();
    let bow = state.alloc_id();
    state.artifacts.push(Artifact {
        id: bow,
        card: card("Fail-not Bow"),
        owner: 0,
        controller: 0,
        sq: 11,
        region: Region::Surface,
        carried_by: Some(giant),
        tapped: false,
        facing: 0,
    });
    (state, carrier, giant, bow)
}

fn pick_up(state: &mut GameState, carrier: u16, rider: u16) {
    let units = 1 << state.unit_index(rider).unwrap();
    act(
        state,
        Action::PickUpCargo {
            unit_id: carrier,
            artifacts: 0,
            units,
        },
    );
    assert_eq!(unit(state, rider).carried_by, Some(carrier));
    assert!(validate_world(View::new(state)).is_ok());
}

#[test]
fn beast_of_burden_picks_up_a_giant_on_a_shared_portion_and_translates_its_cargo() {
    let (mut state, carrier, giant, bow) = realm(7);
    pick_up(&mut state, carrier, giant);
    let mut blink = state.clone();
    act(
        &mut state,
        Action::MoveUnit {
            unit_id: carrier,
            dest: surface(8),
        },
    );

    let caster_id = blink.players[0].avatar_unit_id;
    blink.players[0].hand.push(card("Blink"));
    blink.players[0].spellbook.push(card("Zap!"));
    act(
        &mut blink,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: None,
            target_unit: None,
        },
    );
    act(
        &mut blink,
        Action::Teleport {
            unit_id: carrier,
            dest: surface(8),
        },
    );
    act(
        &mut blink,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
    );
    for branch in [state, blink] {
        assert_eq!(unit(&branch, carrier).sq, 8);
        assert_eq!(
            occupied_squares(unit(&branch, giant)),
            bit(7) | bit(8) | bit(12) | bit(13)
        );
        assert_eq!(unit(&branch, giant).carried_by, Some(carrier));
        let item = branch.artifacts.iter().find(|item| item.id == bow).unwrap();
        assert_eq!((item.sq, item.carried_by), (12, Some(giant)));
        assert!(validate_world(View::new(&branch)).is_ok());
    }
}

#[test]
fn an_illegal_new_portion_leaves_the_giant_behind_and_preserves_only_shared_attachments() {
    for carrier_start in [6, 7] {
        let (mut state, carrier, giant, bow) = realm(carrier_start);
        state.sites[13] = Some(Site::played(card("Gnome Hollows"), 0, 13));
        pick_up(&mut state, carrier, giant);
        act(
            &mut state,
            Action::MoveUnit {
                unit_id: carrier,
                dest: surface(carrier_start + 1),
            },
        );
        assert_eq!(unit(&state, carrier).sq, carrier_start + 1);
        assert_eq!(
            occupied_squares(unit(&state, giant)),
            bit(6) | bit(7) | bit(11) | bit(12)
        );
        assert_eq!(
            unit(&state, giant).carried_by,
            (carrier_start == 6).then_some(carrier)
        );
        let item = state.artifacts.iter().find(|item| item.id == bow).unwrap();
        assert_eq!((item.sq, item.carried_by), (11, Some(giant)));
        assert!(validate_world(View::new(&state)).is_ok());
    }
}

#[test]
fn a_carried_giant_checks_borders_crossed_by_its_other_portions() {
    let (mut state, carrier, giant, _) = realm(7);
    let id = state.alloc_id();
    state.auras.push(Aura {
        id,
        card: card("Wall of Ice"),
        owner: 1,
        controller: 1,
        sq_mask: bit(12) | bit(13),
        entered_turn: 1,
        entered_at: 1,
        animation: None,
        copied_from: None,
        mesmerism: None,
        border: Some(Border {
            square: 12,
            direction: CardinalDirection::East,
        }),
    });
    pick_up(&mut state, carrier, giant);
    act(
        &mut state,
        Action::MoveUnit {
            unit_id: carrier,
            dest: surface(8),
        },
    );
    assert_eq!(unit(&state, carrier).sq, 8);
    assert_eq!(unit(&state, giant).sq, 6);
    assert!(unit(&state, giant).carried_by.is_none());
    assert!(validate_world(View::new(&state)).is_ok());
}

#[derive(Clone, Copy)]
enum Teleport {
    Blink,
    Displace,
    Swap,
}

fn rotate_carrier(state: &mut GameState, carrier: u16, spell: Teleport) {
    let caster_id = state.players[0].avatar_unit_id;
    let rotation = FootprintRotation::Clockwise;
    let from = surface(7);
    let dest = surface(3);
    match spell {
        Teleport::Blink => {
            state.players[0].hand.push(card("Blink"));
            state.players[0].spellbook.push(card("Zap!"));
            act(
                state,
                Action::CastMagic {
                    hand_idx: 0,
                    caster_id,
                    target_sq: None,
                    target_unit: None,
                },
            );
            act(
                state,
                Action::TeleportFootprint {
                    unit_id: carrier,
                    from,
                    dest,
                    rotation,
                },
            );
            act(
                state,
                Action::DrawChoice {
                    deck: DeckChoice::Spellbook,
                },
            );
        }
        Teleport::Displace => {
            state.players[0].hand.push(card("Displace"));
            act(
                state,
                Action::CastSpell {
                    source: CastSource::Hand(0),
                    caster_id,
                    target: CastTarget::Displace(DisplaceTarget::Minion {
                        unit_id: carrier,
                        at: from,
                    }),
                },
            );
            act(state, Action::ChoosePlacement { placement: Some(Placement::Footprint { dest, rotation }) });
        }
        Teleport::Swap => {
            state.players[0].hand.push(card("Swap"));
            let other = summon_token_at(state, "Foot Soldier", 1, dest.sq, dest.region).unwrap();
            act(
                state,
                Action::CastSpell {
                    source: CastSource::Hand(0),
                    caster_id,
                    target: CastTarget::Swap {
                        first: SwapTarget::RotatedMinion {
                            unit_id: carrier,
                            at: from,
                            placement: dest,
                            rotation,
                        },
                        second: SwapTarget::Minion {
                            unit_id: other,
                            at: dest,
                            placement: None,
                        },
                    },
                },
            );
            assert_eq!(unit(state, other).sq, from.sq);
        }
    }
}

fn verify_rotated_rider(spell: Teleport) {
    let (mut state, carrier, giant, bow) = realm_with_carrier(6, "Mountain Giant");
    state.sites[1] = Some(Site::played(card("Spire"), 0, 1));
    for sq in [2, 3] {
        state.sites[sq] = Some(Site::played(card("Pond"), 0, sq as u8));
    }
    state.gain_mana(0, 4);
    // Supply the oversized carrier characteristic independently of its
    // printed carrying permission. Its rider's anchor is outside it.
    let slot = state.unit_index(carrier).unwrap();
    state.units[slot].card = card("Beast of Burden");
    let slot = state.unit_index(giant).unwrap();
    state.units[slot].sq = 5;
    pick_up(&mut state, carrier, giant);

    let mut blocked = state.clone();
    blocked.sites[13] = Some(Site::played(card("Gnome Hollows"), 0, 13));
    for (mut branch, can_enter) in [(state, true), (blocked, false)] {
        rotate_carrier(&mut branch, carrier, spell);
        assert_eq!(
            occupied_squares(unit(&branch, carrier)),
            bit(3) | bit(4) | bit(8) | bit(9)
        );
        let item = branch.artifacts.iter().find(|item| item.id == bow).unwrap();
        if can_enter {
            assert_eq!(
                occupied_squares(unit(&branch, giant)),
                bit(8) | bit(9) | bit(13) | bit(14)
            );
            assert_eq!(unit(&branch, giant).carried_by, Some(carrier));
            assert_eq!((item.sq, item.carried_by), (9, Some(giant)));
        } else {
            assert_eq!(
                occupied_squares(unit(&branch, giant)),
                bit(5) | bit(6) | bit(10) | bit(11)
            );
            assert_eq!(unit(&branch, giant).carried_by, None);
            assert_eq!((item.sq, item.carried_by), (11, Some(giant)));
        }
        assert!(validate_world(View::new(&branch)).is_ok());
    }
}

#[test]
fn blink_rotates_carried_giant_and_its_artifact_through_a_shared_portion() {
    verify_rotated_rider(Teleport::Blink);
}

#[test]
fn displace_rotates_carried_giant_and_its_artifact_through_a_shared_portion() {
    verify_rotated_rider(Teleport::Displace);
}

#[test]
fn swap_rotates_carried_giant_and_its_artifact_through_a_shared_portion() {
    verify_rotated_rider(Teleport::Swap);
}

fn depth_fixture(
    site: &str,
    mixed_site: Option<&str>,
) -> (GameState, u16, u16, u16) {
    let (mut state, carrier, giant, bow) = realm(7);
    for square in [6, 7, 11, 12] {
        state.sites[square] = Some(Site::played(card(site), 0, square as u8));
    }
    if let Some(other) = mixed_site {
        state.sites[12] = Some(Site::played(card(other), 0, 12));
    }
    state.gain_mana(0, 6);
    state.players[0].hand.push(card("All-terrain Vestments"));
    act(
        &mut state,
        Action::CastCarriedArtifact {
            hand_idx: 0,
            unit_id: carrier,
        },
    );
    pick_up(&mut state, carrier, giant);
    (state, carrier, giant, bow)
}

fn cast_depth(state: &mut GameState, spell: &str, target: u16) -> Vec<TraceHit> {
    state.players[0].hand.push(card(spell));
    let caster_id = state.players[0].avatar_unit_id;
    act(
        state,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: None,
            target_unit: Some(target),
        },
    )
}

#[test]
fn forced_depth_moves_an_oversized_rider_and_nested_cargo_with_its_bearer() {
    for (spell, site, region, keyword) in [
        ("Bury", "Valley", Region::Underground, Keywords::BURROWING),
        ("Drown", "Pond", Region::Underwater, Keywords::SUBMERGE),
    ] {
        let (mut state, carrier, giant, bow) = depth_fixture(site, None);
        assert!(state.unit_keywords(unit(&state, giant)).has(keyword));
        let trace = cast_depth(&mut state, spell, carrier);
        assert_eq!(
            (unit(&state, carrier).sq, unit(&state, carrier).region),
            (7, region)
        );
        let rider = unit(&state, giant);
        assert_eq!(
            (rider.sq, rider.region, rider.carried_by),
            (6, region, Some(carrier))
        );
        assert_eq!(occupied_squares(rider), bit(6) | bit(7) | bit(11) | bit(12));
        assert!(state.unit_keywords(rider).has(keyword));
        let item = state.artifacts.iter().find(|item| item.id == bow).unwrap();
        assert_eq!(
            (item.sq, item.region, item.carried_by),
            (11, region, Some(giant))
        );
        assert_eq!(
            trace
                .iter()
                .filter_map(|hit| match hit.hook_kind {
                    HookKind::ForcedMove { mover, to } => Some((mover, to)),
                    _ => None,
                })
                .collect::<Vec<_>>(),
            [
                (carrier, Loc { sq: 7, region }),
                (giant, Loc { sq: 6, region }),
            ],
        );
        assert!(validate_world(View::new(&state)).is_ok());
    }
}

#[test]
fn forced_depth_leaves_a_mixed_site_oversized_rider_and_its_artifact_behind() {
    for (spell, site, other, region) in [
        ("Bury", "Valley", "Pond", Region::Underground),
        ("Drown", "Pond", "Valley", Region::Underwater),
    ] {
        let (mut state, carrier, giant, bow) = depth_fixture(site, Some(other));
        let trace = cast_depth(&mut state, spell, carrier);
        assert_eq!(
            (unit(&state, carrier).sq, unit(&state, carrier).region),
            (7, region)
        );
        let rider = unit(&state, giant);
        assert_eq!(
            (rider.sq, rider.region, rider.carried_by),
            (6, Region::Surface, None)
        );
        let item = state.artifacts.iter().find(|item| item.id == bow).unwrap();
        assert_eq!(
            (item.sq, item.region, item.carried_by),
            (11, Region::Surface, Some(giant))
        );
        assert!(!trace.iter().any(
            |hit| matches!(hit.hook_kind, HookKind::ForcedMove { mover, .. } if mover == giant)
        ));
        assert!(validate_world(View::new(&state)).is_ok());
    }
}

#[test]
fn blink_resolves_an_oversized_riders_non_anchor_site_entry() {
    let (mut state, carrier, giant, bow) = realm(7);
    state.sites[13] = Some(Site::played(card("Bottomless Pit"), 1, 13));
    pick_up(&mut state, carrier, giant);
    state.players[0].hand.push(card("Blink"));
    state.players[0].spellbook.push(card("Zap!"));
    let caster_id = state.players[0].avatar_unit_id;
    act(
        &mut state,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: None,
            target_unit: None,
        },
    );
    let trace = act(
        &mut state,
        Action::Teleport {
            unit_id: carrier,
            dest: surface(8),
        },
    );
    assert_eq!(unit(&state, carrier).sq, 8);
    assert!(state.unit_index(giant).is_none());
    assert!(trace.iter().any(
        |hit| matches!(hit.hook_kind, HookKind::Teleport { mover, .. } if mover == giant)
    ));
    assert!(trace.iter().any(
        |hit| hit.card == card("Bottomless Pit") && hit.hook_kind == HookKind::SiteMovement
    ));
    let item = state.artifacts.iter().find(|item| item.id == bow).unwrap();
    assert_eq!((item.sq, item.carried_by), (12, None));
    act(
        &mut state,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
    );
    assert!(validate_world(View::new(&state)).is_ok());
}

#[test]
fn equipment_follows_current_control_on_an_oversized_bearer() {
    use sorcery_engine::ecs::world::EntityId;
    let (mut state, _, giant, bow) = realm(6);
    let bearer = EntityId::try_from(giant).unwrap();
    let item = EntityId::try_from(bow).unwrap();
    let gear = state.realm.entity(item).unwrap();
    assert_eq!(gear.carrier(), Some(giant));
    assert_eq!(gear.squares() & state.realm.entity(bearer).unwrap().squares(), gear.squares());
    assert_eq!(state.realm.controller(item), Some(0));
    let slot = state.unit_index(giant).unwrap();
    state.units[slot].controller = 1;
    assert_eq!(state.realm.controller(item), Some(1));
    assert_eq!(state.realm.entity(bearer).unwrap().owner(), 0);
}
