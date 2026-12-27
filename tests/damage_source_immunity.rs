use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, Keywords, card_by_name};
use sorcery_engine::ecs::{query::View, world::UnitId};
use sorcery_engine::effects::{NoopRegistry, summon_token_at};
use sorcery_engine::engine::{
    Action, DamagePrevention, DeckSpec, apply_action_without_hooks, create_game_in_format,
};
use sorcery_engine::grid::{CardinalDirection, Region};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let deck = || DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![card("Valley"); 8],
        spellbook: vec![card("Zap!"); 8],
        collection: vec![],
    };
    let mut state = create_game_in_format(
        [deck(), deck()],
        1,
        0,
        GameFormat::Constructed,
    );
    state.phase = Phase::Main;
    state.turn = 5;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        let name = match sq {
            0 => "Spire",
            1 => "Bonfire",
            _ => "Valley",
        };
        *site = Some(Site::played(card(name), 0, sq as u8));
    }
    for (player, square) in [(0, 12), (1, 19)] {
        let slot = state
            .unit_index(state.players[player].avatar_unit_id)
            .unwrap();
        state.units[slot].sq = square;
    }
    state
}

fn spawn(state: &mut GameState, name: &str, owner: u8, square: u8) -> u16 {
    let id = summon_token_at(state, name, owner, square, Region::Surface).unwrap();
    let slot = state.unit_index(id).unwrap();
    state.units[slot].entered_turn = state.turn - 1;
    id
}

fn act(state: &mut GameState, action: Action) {
    let player = state.action_player();
    assert!(
        expand_actions_with(state, player, &NoopRegistry).contains(&action),
        "{action:?}"
    );
    apply_action_without_hooks(state, player, action).unwrap_or_else(|error| panic!("{action:?}: {error}"));
}

fn attack(state: &mut GameState, attacker_id: u16, target_id: u16) {
    act(
        state,
        Action::AttackUnit {
            attacker_id,
            target_id,
        },
    );
}

fn damage(state: &GameState, unit: u16) -> i16 {
    state.units[state.unit_index(unit).unwrap()].damage
}

#[test]
fn galahad_protects_nearby_allies_including_the_avatar_and_preserves_ward() {
    let mut state = realm();
    let source = spawn(&mut state, "Daperyll Vampire", 0, 7);
    let galahad = spawn(&mut state, "Sir Galahad", 1, 6);
    let galahad_slot = state.unit_index(galahad).unwrap();
    state.units[galahad_slot].tapped = true;
    let target = state.players[1].avatar_unit_id;
    let target_slot = state.unit_index(target).unwrap();
    state.units[target_slot].sq = 7;
    state.units[target_slot].ward = true;

    let mut distant = state.clone();
    distant.units[galahad_slot].sq = 4;
    distant.units[target_slot].ward = false;
    attack(&mut distant, source, target);
    assert_eq!(distant.avatar_of(1).unwrap().life, 16);

    let mut silenced = state.clone();
    silenced.units[galahad_slot].silenced = true;
    silenced.units[target_slot].ward = false;
    attack(&mut silenced, source, target);
    assert_eq!(silenced.avatar_of(1).unwrap().life, 16);

    let mut monster = state.clone();
    let source_slot = monster.unit_index(source).unwrap();
    monster.units[source_slot].card = card("Barging Barghest");
    monster.units[target_slot].ward = false;
    attack(&mut monster, source, target);
    assert_eq!(monster.avatar_of(1).unwrap().life, 17);

    attack(&mut state, source, target);
    act(
        &mut state,
        Action::ChooseDamagePrevention {
            unit_id: target,
            effect: DamagePrevention::Immunity,
        },
    );
    assert_eq!(state.avatar_of(1).unwrap().life, 20);
    assert!(state.avatar_of(1).unwrap().ward);
}

#[test]
fn sirian_templar_distinguishes_undead_strikes_from_magic_cast_by_undead() {
    let mut state = realm();
    let source = spawn(&mut state, "Daperyll Vampire", 0, 7);
    let target = spawn(&mut state, "Sirian Templar", 1, 7);
    let slot = state.unit_index(source).unwrap();
    state.units[slot].extra_keywords.0 |= Keywords::SPELLCASTER;
    let mut fight = state.clone();
    attack(&mut fight, source, target);
    assert_eq!(damage(&fight, target), 0);

    state.players[0].hand = vec![card("Zap!")];
    act(
        &mut state,
        Action::CastMagic {
            hand_idx: 0,
            caster_id: source,
            target_sq: Some(7),
            target_unit: Some(target),
        },
    );
    assert_eq!(damage(&state, target), 1);
}

#[test]
fn powerful_unit_immunity_uses_effective_power_in_strikes_and_scripted_damage() {
    let mut state = realm();
    let source = spawn(&mut state, "Plumed Pegasus", 0, 7);
    let pixies = spawn(&mut state, "Sling Pixies", 1, 7);
    let attacker_slot = state.unit_index(source).unwrap();
    let mut stronger = state.clone();
    stronger.units[attacker_slot].temp_power = 1;
    attack(&mut stronger, source, pixies);
    assert_eq!(damage(&stronger, pixies), 0);
    attack(&mut state, source, pixies);
    assert!(state.unit_index(pixies).is_none());

    let mut state = realm();
    let legion = spawn(&mut state, "Infernal Legion", 0, 6);
    let pixies = spawn(&mut state, "Sling Pixies", 1, 7);
    let templar = spawn(&mut state, "Sirian Templar", 1, 5);
    let mut weakened = state.clone();
    let legion_slot = weakened.unit_index(legion).unwrap();
    weakened.units[legion_slot].temp_power = -3;
    act(&mut weakened, Action::EndTurn);
    assert!(weakened.unit_index(pixies).is_none());
    assert_eq!(damage(&weakened, templar), 0);
    act(&mut state, Action::EndTurn);
    assert_eq!(damage(&state, pixies), 0);
    assert_eq!(damage(&state, templar), 0);
}

#[test]
fn the_faerie_queene_protects_nearby_allied_faeries() {
    let mut state = realm();
    let attacker = spawn(&mut state, "Bosk Troll", 0, 7);
    let attacker_slot = state.unit_index(attacker).unwrap();
    state.units[attacker_slot].power_mod = 1;
    let queen = spawn(&mut state, "The Faerie Queene", 1, 6);
    let queen_slot = state.unit_index(queen).unwrap();
    state.units[queen_slot].tapped = true;
    let faerie = spawn(&mut state, "Shellycoat", 1, 7);
    let mut distant = state.clone();
    distant.units[queen_slot].sq = 4;
    attack(&mut distant, attacker, faerie);
    assert!(distant.unit_index(faerie).is_none());

    let mut non_faerie = state.clone();
    let slot = non_faerie.unit_index(faerie).unwrap();
    non_faerie.units[slot].card = card("Bosk Troll");
    attack(&mut non_faerie, attacker, faerie);
    assert!(non_faerie.unit_index(faerie).is_none());

    attack(&mut state, attacker, faerie);
    assert_eq!(damage(&state, faerie), 0);
}

#[test]
fn fourberie_knot_adds_faerie_and_protects_a_minion_bearer_from_powerful_retaliation() {
    let mut state = realm();
    let bearer = spawn(&mut state, "Bosk Troll", 0, 7);
    let enemy = spawn(&mut state, "Bosk Troll", 1, 7);
    let enemy_slot = state.unit_index(enemy).unwrap();
    state.units[enemy_slot].temp_power = 1;
    let faerie = |state: &GameState| {
        View::new(state)
            .effective_unit(UnitId::try_from(bearer).unwrap())
            .unwrap()
            .minion_types
    };
    let other = faerie(&state);
    let reference = spawn(&mut state, "Sling Pixies", 0, 0);
    let faerie_type = View::new(&state)
        .effective_unit(UnitId::try_from(reference).unwrap())
        .unwrap()
        .minion_types;

    let mut unprotected = state.clone();
    attack(&mut unprotected, bearer, enemy);
    assert!(unprotected.unit_index(bearer).is_none());

    state.players[0].hand = vec![card("Fourberie Knot")];
    act(
        &mut state,
        Action::CastCarriedArtifact {
            hand_idx: 0,
            unit_id: bearer,
        },
    );
    assert_eq!(faerie(&state), other | faerie_type);
    assert!(!state.treats_as_evil(&state.units[state.unit_index(bearer).unwrap()], 1));
    attack(&mut state, bearer, enemy);
    assert_eq!(damage(&state, bearer), 0);
}

#[test]
fn yourke_crossbowmen_stop_ranged_strikes_but_take_melee_and_magic_projectile_damage() {
    let mut state = realm();
    let archer = spawn(&mut state, "Belmotte Longbowmen", 0, 12);
    let target = spawn(&mut state, "Yourke Crossbowmen", 1, 7);

    let mut melee = state.clone();
    let slot = melee.unit_index(archer).unwrap();
    melee.units[slot].sq = 7;
    attack(&mut melee, archer, target);
    assert!(melee.unit_index(target).is_none());

    let mut magic = state.clone();
    magic.players[0].hand = vec![card("Ghostfire")];
    let caster_id = magic.players[0].avatar_unit_id;
    act(
        &mut magic,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: None,
            target_unit: None,
        },
    );
    act(
        &mut magic,
        Action::ChooseDirection {
            direction: CardinalDirection::South,
        },
    );
    assert_eq!(damage(&magic, target), 1);

    act(
        &mut state,
        Action::ShootRanged {
            unit_id: archer,
            direction: CardinalDirection::South,
        },
    );
    assert_eq!(damage(&state, target), 0);
}
