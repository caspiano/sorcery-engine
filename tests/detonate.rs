use sorcery_engine::session::Player;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, Keywords, card_by_name};
use sorcery_engine::ecs::{observation::observe_for_policy};
use sorcery_engine::effects::{TraceHit, summon_token_at};
use sorcery_engine::engine::{
    Action, DamagePrevention, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site, Unit};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let decks = std::array::from_fn(|_| DeckSpec {
        avatar: card("Avatar of Fire"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    });
    let mut state =
        create_game_in_format(decks, 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    state.players[0].hand = vec![card("Detonate")];
    for (sq, site) in state.sites.iter_mut().enumerate() {
        let name = if sq == 0 { "Active Volcano" } else { "Valley" };
        *site = Some(Site::played(card(name), 0, sq as u8));
    }
    state
}

fn act(state: &mut GameState, player: u8, action: Action) -> Result<Vec<TraceHit>, &'static str> {
    let mut trace = vec![];
    apply_action_with::<true, _>(
        state,
        player,
        action,
        &StaticScriptRegistry::build(),
        &mut trace,
    )?;
    Ok(trace)
}

fn offers(state: &GameState, player: u8) -> Vec<Action> {
    expand_actions_with(state, player, &StaticScriptRegistry::build())
}

fn cast(state: &mut GameState) {
    let action = Action::CastMagic {
        hand_idx: 0,
        caster_id: state.players[0].avatar_unit_id,
        target_sq: None,
        target_unit: None,
    };
    assert!(offers(state, 0).contains(&action));
    let mana = state.available_mana(0);
    act(state, 0, action).unwrap();
    assert_eq!(state.available_mana(0), mana - 1);
    assert!(state.players[0].hand.is_empty());
}

fn detonation(entity_id: u16, sq: u8) -> Action {
    Action::ChooseEntityAt {
        entity_id,
        at: Loc {
            sq,
            region: Region::Surface,
        },
    }
}

fn unit(state: &GameState, id: u16) -> &Unit {
    &state.units[state.unit_index(id).unwrap()]
}

fn spawn(state: &mut GameState, name: &str, player: u8, sq: u8) -> u16 {
    summon_token_at(state, name, player, sq, Region::Surface).unwrap()
}

fn artifact(state: &mut GameState, name: &str, owner: u8, sq: u8, bearer: Option<u16>) -> u16 {
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card(name),
        owner,
        controller: owner,
        sq,
        region: Region::Surface,
        carried_by: bearer,
        facing: 0,
        tapped: false,
    });
    id
}

#[test]
fn detonate_breaks_ward_then_damages_the_survivor_without_its_lethal() {
    let mut state = realm();
    let source = spawn(&mut state, "Amazon Warriors", 1, 8);
    let slot = state.unit_index(source).unwrap();
    state.units[slot].owner = 0;
    state.units[slot].ward = true;
    state.units[slot].stealth = true;
    artifact(&mut state, "Poisonous Dagger", 1, 8, Some(source));
    assert!(
        state
            .unit_keywords(unit(&state, source))
            .has(Keywords::LETHAL)
    );
    let enemy = spawn(&mut state, "Greater Blood Demon", 1, 8);
    let far = spawn(&mut state, "Bosk Troll", 1, 7);
    let buried =
        summon_token_at(&mut state, "Hounds of Ondaros", 1, 8, Region::Underground).unwrap();
    let false_target = Action::CastMagic {
        hand_idx: 0,
        caster_id: state.players[0].avatar_unit_id,
        target_sq: None,
        target_unit: Some(source),
    };
    assert!(act(&mut state, 0, false_target).is_err());
    cast(&mut state);

    let choice = detonation(source, 8);
    assert_eq!(offers(&state, 0), [choice]);
    assert!(offers(&state, 1).is_empty());
    assert!(act(&mut state, 1, choice).is_err());
    assert!(act(&mut state, 0, detonation(enemy, 8)).is_err());
    assert!(act(&mut state, 0, detonation(source, 7)).is_err());
    assert!(state.players[0].cemetery.is_empty());
    assert!(unit(&state, source).ward);
    act(&mut state, 0, choice).unwrap();

    assert!(!unit(&state, source).ward);
    assert_eq!(unit(&state, source).damage, 3);
    assert_eq!(unit(&state, enemy).damage, 3);
    assert_eq!(unit(&state, buried).damage, 0);
    assert_eq!(unit(&state, far).damage, 0);
    assert_eq!(state.players[0].cemetery.as_slice(), [card("Detonate")]);
}

#[test]
fn river_of_flame_casts_detonate_without_restricting_the_later_destruction_choice() {
    let mut state = realm();
    state.sites[7] = Some(Site::played(card("River of Flame"), 0, 7));
    let target = spawn(&mut state, "Bosk Troll", 1, 8);
    let source = artifact(&mut state, "Poisonous Dagger", 0, 8, None);
    let cast_river = Action::CastSiteMagic {
        hand_idx: 0,
        sq: 7,
        region: Region::Underground,
        target_sq: None,
    };
    assert!(offers(&state, 0).contains(&cast_river));
    let mana = state.available_mana(0);

    let mut empty = state.clone();
    empty.artifacts.clear();
    act(&mut empty, 0, cast_river).unwrap();
    assert!(!empty.has_pending_response());
    assert_eq!(unit(&empty, target).damage, 0);
    assert_eq!(empty.players[0].cemetery.as_slice(), [card("Detonate")]);

    act(&mut state, 0, cast_river).unwrap();
    assert_eq!(state.available_mana(0), mana - 1);
    assert_eq!(offers(&state, 0), [detonation(source, 8)]);
    act(&mut state, 0, detonation(source, 8)).unwrap();
    assert!(state.unit_index(target).is_none());
    assert_eq!(
        state.players[0].cemetery.as_slice(),
        [card("Poisonous Dagger"), card("Detonate")]
    );
}

#[test]
fn detonate_waits_for_the_destroyed_minions_deathrite_and_cancels_on_deck_out() {
    let mut state = realm();
    state.players[0].atlas.push(card("Valley"));
    artifact(&mut state, "Chains of Prometheus", 1, 8, None);
    let source = spawn(&mut state, "Kettletop Leprechaun", 0, 8);
    let target = spawn(&mut state, "Bosk Troll", 1, 8);
    let strongest = [10, 11].map(|sq| spawn(&mut state, "Bosk Troll", 0, sq));
    cast(&mut state);

    let mut loses = state.clone();
    loses.players[0].atlas.clear();
    act(&mut loses, 0, detonation(source, 8)).unwrap();
    assert_eq!(loses.winner, Some(1));
    assert_eq!(unit(&loses, target).damage, 0);
    assert_eq!(
        loses.players[0]
            .cemetery
            .iter()
            .filter(|&&id| id == card("Detonate"))
            .count(),
        1
    );

    act(&mut state, 0, detonation(source, 8)).unwrap();
    assert_eq!(unit(&state, target).damage, 0);
    assert!(state.players[0].cemetery.is_empty());
    assert_eq!(state.players[0].hand, [card("Valley")]);
    #[cfg(feature = "serde")]
    {
        let snapshot = sorcery_engine::ecs::snapshot::capture(&state);
        assert_eq!(
            snapshot["death_flow"]["continuation"]["variant"],
            "Detonate"
        );
    }
    let reply = Action::ChooseUnit {
        unit_id: strongest[0],
    };
    assert_eq!(offers(&state, 0).len(), 2);
    assert!(offers(&state, 0).contains(&reply));
    act(&mut state, 0, reply).unwrap();
    assert!(state.unit_index(source).is_none());
    assert!(state.unit_index(target).is_none());
    assert_eq!(
        state.players[0].cemetery.as_slice(),
        [card("Kettletop Leprechaun"), card("Detonate")]
    );
    assert_eq!(state.players[1].cemetery.as_slice(), [card("Bosk Troll")]);
}

#[test]
fn detonate_owns_a_single_oversized_location_and_returns_the_destroyed_artifact_to_its_owner() {
    let mut state = realm();
    let giant = spawn(&mut state, "Mountain Giant", 0, 6);
    let anchor = spawn(&mut state, "Greater Blood Demon", 1, 6);
    let neighbor = spawn(&mut state, "Greater Blood Demon", 1, 7);
    let armor = artifact(&mut state, "Poisonous Dagger", 1, 7, Some(giant));
    let turtle = spawn(&mut state, "Tufted Turtles", 1, 7);
    let slot = state.unit_index(turtle).unwrap();
    state.units[slot].ward = true;
    cast(&mut state);
    let observed = observe_for_policy(
        &state,
        0.try_into().unwrap(),
        &StaticScriptRegistry::build(),
    );
    let choices = offers(&state, 0);
    assert_eq!(observed.visible_choices, choices);
    assert!(choices.contains(&detonation(giant, 7)));
    assert_eq!(observed.choice_purpose, Some(sorcery_engine::engine::ChoicePurpose::DestroyAt));
    assert_eq!(state.pending_choice_source(Player::P0, detonation(armor, 7)), Some(card("Detonate")));
    assert_eq!(state.pending_choice_source(Player::P0, detonation(armor, 6)), None);
    let recorded = sorcery_engine::ecs::observation::observe(
        &state, 0.try_into().unwrap(), &StaticScriptRegistry::build()
    );
    assert_eq!(recorded.visible_choices, choices);
    assert_eq!(recorded.choice_purpose, observed.choice_purpose);
    assert!(choices.contains(&detonation(armor, 7)));
    assert!(!choices.contains(&detonation(armor, 6)));

    let mut other = state.clone();
    act(&mut other, 0, detonation(giant, 6)).unwrap();
    assert!(other.unit_index(giant).is_none());
    assert_eq!(unit(&other, anchor).damage, 3);
    assert_eq!(unit(&other, neighbor).damage, 0);

    act(&mut state, 0, detonation(armor, 7)).unwrap();
    assert_eq!(
        state.players[1].cemetery.as_slice(),
        [card("Poisonous Dagger")]
    );
    assert!(state.players[0].cemetery.is_empty());
    assert_eq!(unit(&state, neighbor).damage, 0);
    let prevent = Action::ChooseDamagePrevention {
        unit_id: turtle,
        effect: DamagePrevention::Ward,
    };
    assert!(offers(&state, 1).contains(&prevent));
    act(&mut state, 1, prevent).unwrap();
    assert_eq!(unit(&state, anchor).damage, 0);
    assert_eq!(unit(&state, neighbor).damage, 3);
    assert_eq!(unit(&state, turtle).damage, 0);
    assert_eq!(state.players[0].cemetery.as_slice(), [card("Detonate")]);
}

#[test]
fn ordinary_explosion_spares_the_earl_and_damages_other_occupants() {
    let mut state = realm();
    let source = spawn(&mut state, "Foot Soldier", 0, 8);
    let earl = spawn(&mut state, "Earl of the Ivory Towers", 1, 8);
    let other = spawn(&mut state, "Greater Blood Demon", 1, 8);
    cast(&mut state);
    act(&mut state, 0, detonation(source, 8)).unwrap();
    assert!(state.unit_index(source).is_none());
    assert_eq!(unit(&state, earl).damage, 0);
    assert_eq!(unit(&state, other).damage, 3);
}
