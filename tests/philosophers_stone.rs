use sorcery_engine::engine::CastDeclaration;
use sorcery_engine::engine::{OptionalEffect, Placement};
use sorcery_engine::actions::expand_actions_without_hooks;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{
    Action, CastTarget, Spellcaster, DeckChoice, DeckSpec, apply_action_without_hooks,
    create_game_in_format,
};
use sorcery_engine::grid::{CardinalDirection, Loc, Region};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let decks = std::array::from_fn(|_| DeckSpec {
        avatar: card("Avatar of Earth"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    });
    let mut state =
        create_game_in_format(decks, 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for (sq, player, name) in [
        (7, 0, "Aqueduct"),
        (8, 0, "Aqueduct"),
        (12, 0, "Spire"),
        (13, 0, "Spire"),
        (14, 0, "Spire"),
        (17, 0, "Forge"),
        (18, 0, "Valley"),
        (19, 1, "Steppe"),
    ] {
        state.sites[sq as usize] = Some(Site::played(card(name), player, sq));
    }
    for (player, sq) in [(0, 12), (1, 19)] {
        let avatar = state.players[player].avatar_unit_id;
        let index = state.unit_index(avatar).unwrap();
        state.units[index].sq = sq;
        state.units[index].region = Region::Surface;
    }
    state
}

fn surface(sq: u8) -> Loc {
    Loc {
        sq,
        region: Region::Surface,
    }
}

fn in_hand(state: &mut GameState, name: &str) -> u8 {
    let slot = state.players[0].hand.len().try_into().unwrap();
    state.players[0].hand.push(card(name));
    slot
}

fn play(state: &mut GameState, player: u8, action: Action) {
    assert!(
        expand_actions_without_hooks(state, player).contains(&action),
        "missing {action:?}"
    );
    apply_action_without_hooks(state, player, action).unwrap();
}

fn equip(state: &mut GameState, name: &str, unit_id: u16) -> u16 {
    let hand_idx = in_hand(state, name);
    play(state, 0, Action::CastCarriedArtifact { hand_idx, unit_id });
    state.artifacts.last().unwrap().id
}

fn magic(state: &mut GameState, name: &str, caster_id: u16) {
    let hand_idx = in_hand(state, name);
    play(
        state,
        0,
        Action::CastMagic {
            hand_idx,
            caster_id,
            target_sq: None,
            target_unit: None,
        },
    );
}

fn max_x(state: &GameState, caster: u16) -> Option<u16> {
    expand_actions_without_hooks(state, 0)
        .into_iter()
        .filter_map(|action| match action {
            Action::CastMagicWithX { caster_id, x, .. } if caster_id == caster => Some(x),
            _ => None,
        })
        .max()
}

#[test]
fn replicated_stones_discount_king_arthur_once_each_and_spend_every_element() {
    let mut state = realm();
    state.gain_mana(0, 4);
    let avatar = state.players[0].avatar_unit_id;
    let original = equip(&mut state, "Philosopher's Stone", avatar);
    magic(&mut state, "Replication", avatar);
    play(
        &mut state,
        0,
        Action::ChoosePlacement {
            placement: Some(Placement::ArtifactCopy {
                artifact_id: original,
                dest: surface(12),
                facing: None,
            }),
        },
    );
    let copy = state.artifacts.last().unwrap().id;
    play(
        &mut state,
        0,
        Action::PickUp {
            unit_id: avatar,
            artifact_id: copy,
        },
    );

    let before = state.available_mana(0);
    let hand_idx = in_hand(&mut state, "King Arthur");
    play(
        &mut state,
        0,
        Action::CastMinion {
            hand_idx,
            sq: 13,
            region: Region::Surface,
        },
    );
    assert_eq!(state.available_mana(0), before - 2);

    in_hand(&mut state, "Arcane Barrage");
    assert_eq!(max_x(&state, avatar), Some(state.available_mana(0)));
    let hand_idx = in_hand(&mut state, "Common Cottagers");
    let before = state.available_mana(0);
    play(
        &mut state,
        0,
        Action::CastMinion {
            hand_idx,
            sq: 13,
            region: Region::Surface,
        },
    );
    assert_eq!(state.available_mana(0), before - 2);
}

#[test]
fn affinity_history_follows_the_caster_and_resets_when_the_next_turn_begins() {
    let mut state = realm();
    let avatar = state.players[0].avatar_unit_id;
    let wizard =
        summon_token_at(&mut state, "Apprentice Wizard", 0, 12, Region::Surface).unwrap();
    let hand_idx = in_hand(&mut state, "Arcane Barrage");
    play(
        &mut state,
        0,
        Action::CastMagicWithX {
            hand_idx,
            caster_id: avatar,
            x: 0,
        },
    );

    let hand_idx = in_hand(&mut state, "Philosopher's Stone");
    play(
        &mut state,
        0,
        Action::CastArtifact {
            hand_idx,
            sq: 12,
            region: Region::Surface,
        },
    );
    let artifact_id = state.artifacts.last().unwrap().id;
    in_hand(&mut state, "Arcane Barrage");
    let remaining = state.available_mana(0);

    let mut wizard_branch = state.clone();
    play(
        &mut wizard_branch,
        0,
        Action::PickUp {
            unit_id: wizard,
            artifact_id,
        },
    );
    assert_eq!(max_x(&wizard_branch, wizard), Some(remaining + 1));
    assert_eq!(max_x(&wizard_branch, avatar), Some(remaining));

    play(
        &mut state,
        0,
        Action::PickUp {
            unit_id: avatar,
            artifact_id,
        },
    );
    assert_eq!(max_x(&state, avatar), Some(remaining));
    for seat in &mut state.players {
        seat.spellbook.push(card("Zap!"));
    }
    play(&mut state, 0, Action::EndTurn);
    play(
        &mut state,
        1,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
    );
    play(&mut state, 1, Action::EndTurn);
    play(
        &mut state,
        0,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
    );
    assert_eq!(max_x(&state, avatar), Some(state.available_mana(0) + 1));
}

#[test]
fn first_arcane_barrage_can_spend_the_discount_on_x_with_no_mana_available() {
    let mut state = realm();
    state.sites[17] = None;
    state.sites[18] = None;
    let avatar = state.players[0].avatar_unit_id;
    equip(&mut state, "Philosopher's Stone", avatar);
    equip(&mut state, "Bull Whip", avatar);
    assert_eq!(state.available_mana(0), 0);
    let hand_idx = in_hand(&mut state, "Arcane Barrage");
    let barrage = |x| Action::CastMagicWithX {
        hand_idx,
        caster_id: avatar,
        x,
    };
    assert_eq!(max_x(&state, avatar), Some(1));
    assert_eq!(
        apply_action_without_hooks(&mut state, 0, barrage(2)),
        Err("not enough mana")
    );
    assert_eq!(max_x(&state, avatar), Some(1));
    play(&mut state, 0, barrage(1));
    play(
        &mut state,
        0,
        Action::ChooseDirection {
            direction: CardinalDirection::North,
        },
    );
    assert_eq!(state.available_mana(0), 0);
    in_hand(&mut state, "Arcane Barrage");
    assert_eq!(max_x(&state, avatar), Some(0));
}

#[test]
fn a_free_copied_spell_counts_as_cast_for_its_bearers_next_spell() {
    let mut state = realm();
    state.gain_mana(0, 4);
    let avatar = state.players[0].avatar_unit_id;
    equip(&mut state, "Philosopher's Stone", avatar);
    equip(&mut state, "Kythera Mechanism", avatar);
    magic(&mut state, "Chaoswish", avatar);
    play(
        &mut state,
        0,
        Action::ChooseCaster {
            caster: Spellcaster::Entity(avatar),
        },
    );
    play(
        &mut state,
        0,
        Action::ChooseRandomOutcome {
            outcome: card("Common Cottagers").0,
        },
    );
    let before = state.available_mana(0);
    play(
        &mut state,
        0,
        Action::ChooseCast {
            declaration: CastDeclaration::New {
                origin: None,
                target: CastTarget::minion(surface(13)),
            },
        },
    );
    play(&mut state, 1, Action::ChooseOptional { effect: OptionalEffect::CopySpell, accept: false });
    assert_eq!(state.available_mana(0), before);

    let hand_idx = in_hand(&mut state, "Common Cottagers");
    play(
        &mut state,
        0,
        Action::CastMinion {
            hand_idx,
            sq: 14,
            region: Region::Surface,
        },
    );
    assert_eq!(state.available_mana(0), before - 2);
}
