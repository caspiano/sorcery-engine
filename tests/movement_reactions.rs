use sorcery_engine::engine::PreventionKind;
use sorcery_engine::engine::MinionCost;
use sorcery_engine::engine::{CastSource, CastTarget, MovementTarget};
use sorcery_engine::engine::ResponseTarget;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{
    Action, DamagePrevention, DamageRedirect, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site, Unit};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    realm_with_avatars(["Sorcerer", "Sorcerer"], Vec::new())
}

fn realm_with_avatars(avatars: [&str; 2], spellbook: Vec<CardId>) -> GameState {
    let decks = avatars.map(|name| DeckSpec {
        avatar: card(name),
        atlas: Vec::new(),
        spellbook: spellbook.clone(),
        collection: Vec::new(),
    });
    let mut state =
        create_game_in_format(decks, 7, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    for (square, slot) in state.sites.iter_mut().enumerate() {
        *slot = Some(Site::played(card("Valley"), 0, square as u8));
    }
    state
}

fn unit(state: &GameState, id: u16) -> &Unit {
    &state.units[state.unit_index(id).unwrap()]
}

fn minion(state: &mut GameState, name: &str, controller: u8, square: u8, region: Region) -> u16 {
    let id = summon_token_at(state, name, controller, square, region).unwrap();
    let index = state.unit_index(id).unwrap();
    state.units[index].entered_turn = 1;
    id
}

fn surface(sq: u8) -> Loc {
    Loc {
        sq,
        region: Region::Surface,
    }
}

#[track_caller]
fn act(state: &mut GameState, player: u8, action: Action, registry: &StaticScriptRegistry) {
    assert!(
        expand_actions_with(state, player, registry).contains(&action),
        "missing {action:?}"
    );
    apply_action_with::<false, _>(state, player, action, registry, &mut Vec::new()).unwrap();
}

#[test]
fn whirlwind_rotates_surface_pieces_without_crossing_into_void_or_depth() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.sites[1] = Some(Site::played(card("Pond"), 0, 1));
    state.sites[10] = Some(Site::played(card("Spire"), 0, 10));
    state.sites[7] = None;
    state.players[0].hand.push(card("Whirlwind"));
    let caster_id = state.players[0].avatar_unit_id;
    let mover = minion(&mut state, "Field Laborers", 1, 1, Region::Surface);
    let at_edge = minion(&mut state, "Field Laborers", 0, 6, Region::Surface);
    let underwater = minion(&mut state, "Coral-Reef Kelpie", 1, 1, Region::Underwater);
    let in_void = minion(&mut state, "Vril Revenant", 0, 7, Region::Void);
    let outside = minion(&mut state, "Field Laborers", 1, 3, Region::Surface);
    for (sq, region, carried_by) in [
        (1, Region::Surface, Some(mover)),
        (2, Region::Surface, None),
        (1, Region::Underwater, None),
        (6, Region::Surface, None),
    ] {
        let id = state.alloc_id();
        state.artifacts.push(Artifact {
            id,
            card: card("Bull Whip"),
            owner: 1,
            controller: 1,
            sq,
            region,
            carried_by,
            tapped: false,
            facing: 0,
        });
    }

    act(
        &mut state,
        0,
        Action::CastSpell {
            source: CastSource::Hand(0),
            caster_id,
            target: CastTarget::Movement(MovementTarget::Rotation { anchor: 1, clockwise: true }),
        },
        &registry,
    );

    assert_eq!(unit(&state, mover).sq, 6);
    assert_eq!(unit(&state, at_edge).sq, 6);
    assert_eq!(
        (unit(&state, underwater).sq, unit(&state, underwater).region),
        (1, Region::Underwater)
    );
    assert_eq!(
        (unit(&state, in_void).sq, unit(&state, in_void).region),
        (7, Region::Void)
    );
    assert_eq!(unit(&state, outside).sq, 3);
    assert_eq!(
        state
            .artifacts
            .iter()
            .map(|art| (art.sq, art.region, art.carried_by))
            .collect::<Vec<_>>(),
        [
            (6, Region::Surface, Some(mover)),
            (1, Region::Surface, None),
            (1, Region::Underwater, None),
            (6, Region::Surface, None),
        ]
    );
}

#[test]
fn briar_patch_damages_the_enemy_crossing_and_spares_the_controllers_ally() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.sites[2] = Some(Site::played(card("Briar Patch"), 0, 2));
    state.sites[10] = Some(Site::played(card("Spire"), 0, 10));
    state.players[0].hand.push(card("Whirlwind"));
    let caster_id = state.players[0].avatar_unit_id;
    let entering = minion(&mut state, "Bosk Troll", 1, 7, Region::Surface);
    let leaving = minion(&mut state, "Bosk Troll", 1, 2, Region::Surface);
    let allied = minion(&mut state, "Bosk Troll", 0, 7, Region::Surface);
    act(
        &mut state,
        0,
        Action::CastSpell {
            source: CastSource::Hand(0),
            caster_id,
            target: CastTarget::Movement(MovementTarget::Rotation { anchor: 1, clockwise: true }),
        },
        &registry,
    );
    assert_eq!(
        (unit(&state, entering).sq, unit(&state, entering).damage),
        (2, 1)
    );
    assert_eq!(
        (unit(&state, leaving).sq, unit(&state, leaving).damage),
        (1, 1)
    );
    assert_eq!(
        (unit(&state, allied).sq, unit(&state, allied).damage),
        (2, 0)
    );
}

#[test]
fn briar_patch_offers_ward_or_shell_on_entry_and_departure() {
    let registry = StaticScriptRegistry::build();
    for (start, dest) in [(1, 2), (2, 1)] {
        let mut state = realm();
        let patch = card("Briar Patch");
        state.sites[2] = Some(Site::played(patch, 1, 2));
        let turtle = minion(&mut state, "Tufted Turtles", 0, start, Region::Surface);
        let index = state.unit_index(turtle).unwrap();
        state.units[index].ward = true;
        act(&mut state, 0, Action::MoveUnit { unit_id: turtle, dest: surface(dest) }, &registry);

        let ward = Action::ChooseDamagePrevention { unit_id: turtle, effect: DamagePrevention::Ward };
        let shell = Action::ChooseDamagePrevention { unit_id: turtle, effect: DamagePrevention::Spend(PreventionKind::Printed) };
        let offers = expand_actions_with(&state, 0, &registry);
        assert_eq!(offers.len(), 2);
        assert!(offers.contains(&ward) && offers.contains(&shell));
        assert_eq!(state.pending_spell_damage_source(), Some(patch));
        assert_eq!((unit(&state, turtle).sq, unit(&state, turtle).damage), (dest, 0));
        assert!(expand_actions_with(&state, 1, &registry).is_empty());

        let mut with_ward = state.clone();
        act(&mut with_ward, 0, ward, &registry);
        assert!(!unit(&with_ward, turtle).ward);

        act(&mut state, 0, shell, &registry);
        assert!(unit(&state, turtle).ward);
        for settled in [&mut state, &mut with_ward] {
            assert_eq!(unit(settled, turtle).damage, 0);
            if dest == 2 {
                let decline = Action::ChooseMoveAttack { attacker_id: turtle, target: None };
                act(settled, 0, decline, &registry);
            }
            assert!(!settled.has_pending_response());
        }
    }
}

#[test]
fn briar_patch_opens_redirection_before_a_simultaneous_genesis_resolves() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm_with_avatars(["Sorcerer", "Harbinger"], vec![card("Firebolts"); 8]);
    state.active_player = 1;
    let patch = card("Briar Patch");
    state.sites[7] = Some(Site::played(patch, 0, 7));
    for sq in [17, 18, 19] {
        state.sites[sq as usize] = Some(Site::played(card("Spire"), 1, sq));
    }
    let goat = minion(&mut state, "Goat for Azazel", 1, 8, Region::Surface);
    let gawain = minion(&mut state, "Sir Gawain", 1, 6, Region::Surface);
    let wizard = card("Apprentice Wizard");
    state.players[1].hand = vec![wizard];
    state.harbinger_squares[1] = 1 << 7;
    let spells = state.players[1].spellbook.len();
    let caster_id = state.players[1].avatar_unit_id;
    act(&mut state, 1, Action::CastSpell { source: CastSource::Hand(0), caster_id, target: CastTarget::Minion { dest: Loc { sq: 7, region: Region::Surface }, cost: MinionCost::MARKED } }, &registry);

    let entrant = state.units.iter().find(|unit| unit.card == wizard).unwrap().id;
    let offers = expand_actions_with(&state, 1, &registry);
    let redirect = Action::ChooseDamageRedirect {
        from: entrant,
        choice: Some(DamageRedirect::Printed { unit_id: goat }),
    };
    assert_eq!(offers.len(), 2);
    assert!(offers.contains(&redirect));
    assert_eq!(state.pending_spell_damage_source(), Some(patch));
    assert_eq!(state.players[1].spellbook.len(), spells);
    assert!(state.players[1].hand.is_empty());

    act(&mut state, 1, redirect, &registry);
    assert!(state.unit_index(goat).is_none());
    assert_eq!(unit(&state, gawain).damage, 0);
    assert_eq!(unit(&state, entrant).damage, 0);
    assert_eq!(state.players[1].spellbook.len(), spells - 1);
    assert_eq!(state.players[1].hand.as_slice(), &[card("Firebolts")]);
    assert!(!state.has_pending_response());
}

#[test]
fn dodge_roll_preserves_the_attack_if_an_oversized_ally_still_occupies_the_location() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    for square in [10, 11] {
        state.sites[square] = Some(Site::played(card("Pond"), 1, square as u8));
    }
    let roll = card("Dodge Roll");
    state.players[1].hand.push(roll);
    let caster_id = state.players[1].avatar_unit_id;
    let giant = minion(&mut state, "Mountain Giant", 1, 6, Region::Surface);
    let attacker = minion(&mut state, "Foot Soldier", 0, 7, Region::Surface);

    act(
        &mut state,
        0,
        Action::AttackUnit {
            attacker_id: attacker,
            target_id: giant,
        },
        &registry,
    );
    act(
        &mut state,
        1,
        Action::CastResponse { source: CastSource::Hand(0), caster_id, target: ResponseTarget::AttackedAlly },
        &registry,
    );
    act(
        &mut state,
        1,
        Action::Evade {
            dest: Some(surface(7)),
        },
        &registry,
    );

    assert_eq!(unit(&state, giant).sq, 7);
    assert_eq!(unit(&state, giant).damage, 1);
    assert!(state.unit_index(attacker).is_none());
    assert_eq!(state.players[1].cemetery.as_slice(), &[roll]);
    assert!(!state.is_combat_pending());
}
