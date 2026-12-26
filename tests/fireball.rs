use sorcery_engine::engine::PreventionKind;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{
    Action, DamagePrevention, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{CardinalDirection, Region};
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site, Unit};
use sorcery_engine::StaticScriptRegistry;

const EAST: Action = Action::ChooseDirection {
    direction: CardinalDirection::East,
};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm(caster_sq: u8) -> GameState {
    let deck = || DeckSpec {
        avatar: card("Avatar of Fire"),
        collection: vec![],
        spellbook: vec![],
        atlas: vec![],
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
        *site = Some(Site::played(card("Bonfire"), 0, sq as u8));
    }
    for (player, sq) in [(0, caster_sq), (1, 19)] {
        let slot = state
            .unit_index(state.players[player].avatar_unit_id)
            .unwrap();
        state.units[slot].sq = sq;
    }
    state.players[0].hand.push(card("Fireball"));
    state
}

fn summon(state: &mut GameState, name: &str, player: u8, at: u8, region: Region) -> u16 {
    summon_token_at(state, name, player, at, region)
        .unwrap_or_else(|| panic!("failed to place {name} at {at} {region:?}"))
}

fn unit(state: &GameState, id: u16) -> &Unit {
    &state.units[state.unit_index(id).unwrap()]
}

fn act(state: &mut GameState, registry: &StaticScriptRegistry, player: u8, action: Action) {
    let offers = expand_actions_with(state, player, registry);
    assert!(offers.contains(&action), "missing {action:?} in {offers:?}");
    apply_action_with::<false, _>(state, player, action, registry, &mut vec![]).unwrap();
}

fn cast(state: &GameState) -> Action {
    Action::CastMagic {
        hand_idx: 0,
        caster_id: state.players[0].avatar_unit_id,
        target_sq: None,
        target_unit: None,
    }
}

#[test]
fn fireball_uses_first_impact_location_and_adds_oversized_portions() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm(10);
    let giant = summon(&mut state, "Mountain Giant", 1, 6, Region::Surface);
    let giant_slot = state.unit_index(giant).unwrap();
    state.units[giant_slot].power_mod = 2;
    let other_hit = summon(&mut state, "Bosk Troll", 1, 11, Region::Surface);
    let anchor_adjacent = summon(&mut state, "Bosk Troll", 1, 1, Region::Surface);
    let impact_adjacent = summon(&mut state, "Bosk Troll", 1, 16, Region::Surface);
    let further_down_flight = summon(&mut state, "Bosk Troll", 1, 13, Region::Surface);
    let avatar = state.players[0].avatar_unit_id;
    let life = unit(&state, avatar).life;
    let fireball = cast(&state);

    act(&mut state, &registry, 0, fireball);
    assert!(state.players[0].cemetery.is_empty());
    act(&mut state, &registry, 0, EAST);
    assert!(state.players[0].cemetery.is_empty());
    assert_eq!(
        expand_actions_with(&state, 0, &registry),
        [giant, other_hit].map(|unit_id| Action::ChooseProjectileHit { unit_id }),
    );
    act(
        &mut state,
        &registry,
        0,
        Action::ChooseProjectileHit { unit_id: giant },
    );

    assert_eq!(unit(&state, giant).damage, 4 + 2 + 2);
    assert!(state.unit_index(other_hit).is_none());
    assert_eq!(unit(&state, impact_adjacent).damage, 2);
    assert_eq!(unit(&state, anchor_adjacent).damage, 0);
    assert_eq!(unit(&state, further_down_flight).damage, 0);
    assert_eq!(unit(&state, avatar).life, life - 2);
    assert_eq!(state.players[0].cemetery.as_slice(), &[card("Fireball")]);
    assert!(!state.has_pending_response());
}

#[test]
fn fireball_miss_does_not_explode_and_transfers_its_card_once() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm(10);
    let adjacent_to_origin = summon(&mut state, "Bosk Troll", 1, 16, Region::Surface);
    let stealth = summon(&mut state, "Bosk Troll", 1, 11, Region::Surface);
    let stealth_slot = state.unit_index(stealth).unwrap();
    state.units[stealth_slot].stealth = true;
    let fireball = cast(&state);

    act(&mut state, &registry, 0, fireball);
    act(&mut state, &registry, 0, EAST);
    assert_eq!(unit(&state, stealth).damage, 0);
    assert_eq!(unit(&state, adjacent_to_origin).damage, 0);
    assert_eq!(state.players[0].cemetery.as_slice(), &[card("Fireball")]);
    assert!(!state.has_pending_response());
}

#[test]
fn fireball_finishes_all_prevention_choices_before_damage_and_card_transfer() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm(10);
    let giant = summon(&mut state, "Mountain Giant", 1, 6, Region::Surface);
    let giant_slot = state.unit_index(giant).unwrap();
    state.units[giant_slot].ward = true;
    let adjacent = summon(&mut state, "Bosk Troll", 0, 16, Region::Surface);
    let plate = state.alloc_id();
    state.artifacts.push(Artifact {
        id: plate,
        card: card("Plate of the Whale"),
        sq: 6,
        region: Region::Surface,
        owner: 1,
        controller: 1,
        carried_by: Some(giant),
        tapped: false,
        facing: 0,
    });
    let fireball = cast(&state);
    act(&mut state, &registry, 0, fireball);
    act(&mut state, &registry, 0, EAST);

    assert_eq!(state.action_player(), 1);
    assert_eq!(unit(&state, adjacent).damage, 0);
    assert!(state.players[0].cemetery.is_empty());
    let choice = |effect| Action::ChooseDamagePrevention {
        unit_id: giant,
        effect,
    };
    assert_eq!(
        expand_actions_with(&state, 1, &registry),
        [DamagePrevention::Spend(PreventionKind::Bearer), DamagePrevention::Ward].map(choice),
    );
    act(&mut state, &registry, 1, choice(DamagePrevention::Ward));

    assert!(!unit(&state, giant).ward);
    assert_eq!(unit(&state, giant).damage, 0);
    assert_eq!(unit(&state, adjacent).damage, 2);
    assert!(state.artifacts.iter().any(|artifact| artifact.id == plate));
    assert_eq!(state.players[0].cemetery.as_slice(), &[card("Fireball")]);
    assert!(!state.has_pending_response());
}

#[test]
fn fireball_at_the_void_respects_impact_region_overlap() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm(5);
    state.sites[6] = Some(Site::played(card("The Void"), 1, 6));
    state.sites[7] = None;
    let impact = summon(&mut state, "Gibbous Nightgaunts", 1, 6, Region::Surface);
    let below = summon(&mut state, "Hounds of Ondaros", 1, 6, Region::Underground);
    let outside = summon(&mut state, "Gibbous Nightgaunts", 1, 7, Region::Void);
    let surface = summon(&mut state, "Bosk Troll", 1, 11, Region::Surface);
    let below_adjacent = summon(&mut state, "Hounds of Ondaros", 1, 11, Region::Underground);
    let fireball = cast(&state);

    act(&mut state, &registry, 0, fireball);
    act(&mut state, &registry, 0, EAST);

    assert!(state.unit_index(impact).is_none());
    assert!(state.unit_index(below).is_none());
    assert_eq!(unit(&state, outside).damage, 2);
    assert_eq!(unit(&state, surface).damage, 2);
    assert_eq!(unit(&state, below_adjacent).damage, 0);
}

#[cfg(feature = "ecs-replay")]
#[test]
fn fireball_cast_and_impact_replay_deterministically() {
    use sorcery_engine::ecs::snapshot::attempt;
    let registry = StaticScriptRegistry::build();
    let [first, replay] = std::array::from_fn(|_| {
        let mut state = realm(10);
        let victim = summon(&mut state, "Bosk Troll", 1, 12, Region::Surface);
        let fireball = cast(&state);
        let paid = attempt(&mut state, 1, 0, fireball, &registry);
        assert_eq!(paid["clause_routes"][0]["handler"], "projectile::Fireball");
        assert_eq!(paid["result"]["variant"], "Advanced");
        assert_eq!(paid["boundary"], "waiting");
        let impact = attempt(&mut state, 2, 0, EAST, &registry);
        assert_eq!(impact["result"]["variant"], "Advanced");
        assert_eq!(impact["boundary"], "action");
        assert!(state.unit_index(victim).is_none());
        [paid, impact]
    });
    assert_eq!(first, replay);
}
