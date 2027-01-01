use sorcery_engine::engine::CastDeclaration;
use sorcery_engine::engine::OptionalEffect;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{HookKind, TraceHit, summon_token_at};
use sorcery_engine::engine::{
    Action, CastSource, CastTarget, Picks, Spellcaster, DeckChoice, DeckSpec, apply_action_with,
    create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};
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

fn realm() -> GameState {
    let decks = std::array::from_fn(|_| DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    });
    let mut state =
        create_game_in_format(decks, 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for (sq, name, owner) in [
        (0, "Spire", 0),
        (1, "Spire", 0),
        (2, "Aqueduct", 0),
        (3, "Aqueduct", 0),
        (5, "Valley", 0),
        (6, "Valley", 0),
        (7, "Valley", 0),
        (8, "Valley", 0),
        (10, "Valley", 0),
        (11, "Forge", 0),
        (12, "Forge", 0),
        (13, "Valley", 0),
        (17, "Valley", 1),
        (18, "Valley", 1),
        (19, "Valley", 1),
    ] {
        state.sites[usize::from(sq)] = Some(Site::played(card(name), owner, sq));
    }
    state.gain_mana(0, 20);
    for (player, sq) in [(0, 6), (1, 19)] {
        let avatar = state.players[player].avatar_unit_id;
        let index = state.unit_index(avatar).unwrap();
        state.units[index].sq = sq;
        state.units[index].region = Region::Surface;
    }
    state
}

fn artifact(state: &mut GameState, name: &str, owner: u8, at: Loc, bearer: Option<u16>) -> u16 {
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card(name),
        owner,
        controller: owner,
        sq: at.sq,
        region: at.region,
        carried_by: bearer,
        facing: 0,
        tapped: false,
    });
    id
}

#[track_caller]
fn act(
    state: &mut GameState,
    player: u8,
    action: Action,
    registry: &StaticScriptRegistry,
) -> Vec<TraceHit> {
    assert!(
        expand_actions_with(state, player, registry).contains(&action),
        "{action:?}, phase {:?}, hand {:?}, offers {:?}",
        state.phase,
        state.players[usize::from(player)].hand,
        expand_actions_with(state, player, registry)
    );
    let mut trace = Vec::new();
    apply_action_with::<true, _>(state, player, action, registry, &mut trace).unwrap();
    trace
}

fn life(state: &GameState, player: u8) -> i16 {
    state.avatar_of(player).unwrap().life
}

fn cast_from(caster_id: u16, target: CastTarget) -> Action {
    Action::CastSpell {
        source: CastSource::Hand(0),
        caster_id,
        target,
    }
}

fn avatar_spell(caster_id: u16, target: CastTarget) -> Action {
    match target {
        CastTarget::Magic {
            target_sq,
            target_unit,
        } => Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq,
            target_unit,
        },
        CastTarget::Artifact(Loc { sq, region }) => Action::CastArtifact {
            hand_idx: 0,
            sq,
            region,
        },
        CastTarget::Minion { dest: Loc { sq, region }, .. } => Action::CastMinion {
            hand_idx: 0,
            sq,
            region,
        },
        _ => unreachable!(),
    }
}

fn life_loss(trace: &[TraceHit]) -> Vec<u8> {
    trace
        .iter()
        .filter(|hit| hit.card == card("Thumb Screws") && hit.hook_kind == HookKind::SpellCast)
        .map(|hit| hit.controller)
        .collect()
}

#[test]
fn thumb_screws_counts_only_the_avatar_even_when_earlier_casts_were_outside_range() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let avatar = state.players[0].avatar_unit_id;
    let mage = summon_token_at(&mut state, "Apprentice Wizard", 0, 6, Region::Surface).unwrap();
    let omphalos = artifact(&mut state, "Char Omphalos", 0, surface(6), None);
    artifact(&mut state, "Thumb Screws", 0, surface(13), None);
    artifact(
        &mut state,
        "Thumb Screws",
        0,
        Loc {
            sq: 6,
            region: Region::Underground,
        },
        None,
    );
    state.players[0].hand.extend(
        [
            "Toolbox",
            "Toolbox",
            "Wall of Fire",
            "Common Cottagers",
            "Toolbox",
        ]
        .map(card),
    );
    act(
        &mut state,
        0,
        avatar_spell(avatar, CastTarget::Artifact(surface(6))),
        &registry,
    );

    artifact(&mut state, "Thumb Screws", 1, surface(7), None);
    act(
        &mut state,
        0,
        cast_from(mage, CastTarget::Artifact(surface(6))),
        &registry,
    );
    let border = sorcery_engine::grid::Border {
        square: 6,
        direction: sorcery_engine::grid::CardinalDirection::North,
    };
    act(
        &mut state,
        0,
        cast_from(omphalos, CastTarget::BorderAura(border)),
        &registry,
    );
    assert_eq!(life(&state, 0), 20);
    let index = state.unit_index(avatar).unwrap();
    state.units[index].ward = true;

    act(
        &mut state,
        0,
        avatar_spell(avatar, CastTarget::minion(surface(7))),
        &registry,
    );
    assert_eq!(life(&state, 0), 18);
    act(
        &mut state,
        0,
        avatar_spell(avatar, CastTarget::Artifact(surface(6))),
        &registry,
    );
    assert_eq!(life(&state, 0), 15);
    assert!(state.units[index].ward);

    for seat in &mut state.players {
        seat.spellbook.extend([card("Toolbox"); 4]);
    }
    for player in [0, 1] {
        act(&mut state, player, Action::EndTurn, &registry);
        act(
            &mut state,
            1 - player,
            Action::DrawChoice {
                deck: DeckChoice::Spellbook,
            },
            &registry,
        );
    }
    act(
        &mut state,
        0,
        avatar_spell(avatar, CastTarget::Artifact(surface(6))),
        &registry,
    );
    assert_eq!(life(&state, 0), 14);
}

#[test]
fn chaoswish_casts_a_copy_that_counts_for_thumb_screws() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let avatar = state.players[0].avatar_unit_id;
    artifact(&mut state, "Thumb Screws", 1, surface(7), None);
    let minion = card("Common Cottagers");
    artifact(&mut state, "Kythera Mechanism", 0, surface(6), Some(avatar));
    state.players[0].hand.push(card("Chaoswish"));
    act(
        &mut state,
        0,
        avatar_spell(
            avatar,
            CastTarget::Magic {
                target_sq: None,
                target_unit: None,
            },
        ),
        &registry,
    );
    assert_eq!(life(&state, 0), 19);
    act(
        &mut state,
        0,
        Action::ChooseCaster {
            caster: Spellcaster::Entity(avatar),
        },
        &registry,
    );
    act(
        &mut state,
        0,
        Action::ChooseRandomOutcome { outcome: minion.0 },
        &registry,
    );
    let mana = state.available_mana(0);
    act(
        &mut state,
        0,
        Action::ChooseCast {
            declaration: CastDeclaration::New {
                origin: None,
                target: CastTarget::minion(surface(6)),
            },
        },
        &registry,
    );
    assert_eq!(life(&state, 0), 17);
    assert_eq!(state.available_mana(0), mana);
    assert!(state.units.iter().any(|unit| unit.card == minion));
    act(
        &mut state,
        1,
        Action::ChooseOptional { effect: OptionalEffect::CopySpell, accept: false },
        &registry,
    );
    assert_eq!(state.players[0].cemetery.as_slice(), &[card("Chaoswish")]);
}

#[test]
fn orb_copy_can_remove_a_declared_thumb_screws_before_resolution() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let avatar = state.players[0].avatar_unit_id;
    let orb = artifact(&mut state, "Orb of Ba'al Berith", 0, surface(6), None);
    let removed = artifact(&mut state, "Thumb Screws", 0, surface(7), None);
    let surviving = artifact(&mut state, "Thumb Screws", 0, surface(6), None);
    let bearer = summon_token_at(&mut state, "Bosk Troll", 1, 5, Region::Surface).unwrap();
    artifact(&mut state, "Thumb Screws", 0, surface(5), Some(bearer));
    state.players[0]
        .hand
        .extend([card("Dispel"), card("Toolbox")]);
    let order = |source_id| Action::OrderCastReaction { source_id };
    let magic = |sq| CastTarget::Magic {
        target_sq: Some(sq),
        target_unit: None,
    };

    act(&mut state, 0, avatar_spell(avatar, magic(10)), &registry);
    assert!(expand_actions_with(&state, 1, &registry).is_empty());
    assert_eq!(life(&state, 0), 20);
    assert_eq!(
        expand_actions_with(&state, 0, &registry),
        [order(removed), order(surviving), order(orb)]
    );
    act(&mut state, 0, order(orb), &registry);
    let trace = act(&mut state, 0, order(removed), &registry);
    assert_eq!(life_loss(&trace), [1]);
    assert_eq!(life(&state, 0), 19);
    assert!(state.players[0].cemetery.is_empty());
    let trace = act(
        &mut state,
        0,
        Action::ChooseCast { declaration: CastDeclaration::New { origin: None, target: magic(7) } },
        &registry,
    );
    assert_eq!(life_loss(&trace), [0]);
    assert_eq!(life(&state, 0), 18);
    assert_eq!(
        state.players[0].cemetery.as_slice(),
        &[card("Thumb Screws"), card("Dispel")]
    );
    assert!(!state.artifacts.iter().any(|row| row.id == removed));
    assert!(!state.has_pending_response());
    assert!(
        apply_action_with::<false, _>(
            &mut state,
            0,
            order(removed),
            &registry,
            &mut Vec::new()
        )
        .is_err()
    );

    act(
        &mut state,
        0,
        avatar_spell(avatar, CastTarget::Artifact(surface(6))),
        &registry,
    );
    assert_eq!(life(&state, 0), 14);
}

#[test]
fn thumb_screws_counts_a_collection_cast_as_a_spell_but_site_play_is_uncharged() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let avatar = state.players[0].avatar_unit_id;
    artifact(&mut state, "Thumb Screws", 1, surface(7), None);
    state.sites[4] = None;
    state.players[0].hand.push(card("Molten Maar"));
    let hounds = card("Hellhounds");
    state.players[0].collection.push(hounds);
    act(
        &mut state,
        0,
        Action::AvatarPlaySite { hand_idx: 0, sq: 4 },
        &registry,
    );
    assert_eq!(life(&state, 0), 20);
    assert!(state.has_pending_response());
    act(
        &mut state,
        0,
        Action::CastSpell { source: CastSource::Collection(hounds), caster_id: avatar, target: CastTarget::minion(Loc { sq: 4, region: Region::Surface }) },
        &registry,
    );
    assert_eq!(life(&state, 0), 19);
    let hounds = state.units.iter().find(|unit| unit.card == hounds).unwrap();
    assert_eq!(hounds.sq, 4);
    assert!(!state.has_pending_response());
}

#[test]
fn thumb_screws_checks_every_oversized_avatar_portion_regardless_of_cast_origin() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.active_player = 1;
    let avatar = state.players[0].avatar_unit_id;
    let bearer = summon_token_at(&mut state, "Bosk Troll", 1, 6, Region::Surface).unwrap();
    let slot = state.unit_index(bearer).unwrap();
    state.units[slot].entered_turn = 1;
    artifact(&mut state, "The Rack", 1, surface(6), Some(bearer));

    act(
        &mut state,
        1,
        Action::AttackUnit {
            attacker_id: bearer,
            target_id: avatar,
        },
        &registry,
    );
    let pass = Action::Defend { units: Picks::NONE };
    if expand_actions_with(&state, 0, &registry).contains(&pass) {
        act(&mut state, 0, pass, &registry);
    }
    act(
        &mut state,
        1,
        Action::ChooseEntityAt {
            entity_id: avatar,
            at: surface(7),
        },
        &registry,
    );
    state.active_player = 0;
    artifact(&mut state, "Thumb Screws", 1, surface(8), None);
    state.players[0].hand.extend([card("Toolbox"); 2]);
    let before = life(&state, 0);
    for (sq, expected) in [(6, before - 1), (7, before - 3)] {
        act(
            &mut state,
            0,
            Action::CastSpellFrom {
                source: CastSource::Hand(0),
                caster_id: avatar,
                origin: surface(sq),
                target: CastTarget::Artifact(surface(6)),
            },
            &registry,
        );
        assert_eq!(life(&state, 0), expected);
    }
}

#[test]
fn a_fatal_sturmgeist_reaction_cancels_the_paid_cast_and_pending_thumb_screws() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let avatar = state.players[0].avatar_unit_id;
    let avatar_slot = state.unit_index(avatar).unwrap();
    state.units[avatar_slot].life = 0;
    state.units[avatar_slot].deaths_door = true;
    state.units[avatar_slot].door_turn = state.turn - 1;
    let screws = artifact(&mut state, "Thumb Screws", 1, surface(7), None);
    let target = artifact(&mut state, "Toolbox", 1, surface(10), None);
    let ghost = summon_token_at(&mut state, "Sturmgeist", 1, 6, Region::Surface).unwrap();
    let dispel = card("Dispel");
    state.players[0].hand.push(dispel);
    let cast = avatar_spell(
        avatar,
        CastTarget::Magic {
            target_sq: Some(10),
            target_unit: None,
        },
    );

    act(&mut state, 0, cast, &registry);
    let first = Action::OrderCastReaction { source_id: ghost };
    let next = Action::OrderCastReaction { source_id: screws };
    assert_eq!(expand_actions_with(&state, 1, &registry), [first, next]);
    assert!(
        apply_action_with::<false, _>(&mut state, 0, first, &registry, &mut Vec::new())
            .is_err()
    );
    let trace = act(&mut state, 1, first, &registry);
    assert_eq!(state.phase, Phase::Over);
    assert_eq!(state.winner, Some(1));
    assert!(life_loss(&trace).is_empty());
    assert!(state.artifacts.iter().any(|row| row.id == target));
    assert!(state.players[0].hand.is_empty());
    assert_eq!(state.players[0].cemetery.as_slice(), &[dispel]);
    assert!(!state.has_pending_response());
}
