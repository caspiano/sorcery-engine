use sorcery_engine::engine::PreventionKind;
use sorcery_engine::engine::Activation;
use sorcery_engine::engine::PullApartSource;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{
    Action, DamagePrevention, DeckSpec, RiftDirection, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let decks = ["Lavamancer", "Sorcerer"].map(|avatar| DeckSpec {
        avatar: card(avatar),
        spellbook: vec![card("Zap!"); 8],
        atlas: vec![],
        collection: vec![],
    });
    let mut state = create_game_in_format(decks, 3, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    state.sites.fill(None);
    for (sq, name, player) in [
        (0, "Active Volcano", 0),
        (6, "Fertile Earth", 0),
        (7, "Valley", 1),
        (8, "Spire", 1),
        (12, "Valley", 0),
    ] {
        state.sites[sq as usize] = Some(Site::played(card(name), player, sq));
    }
    for (player, sq) in [(0, 0), (1, 6)] {
        let id = state.players[player].avatar_unit_id;
        let index = state.unit_index(id).unwrap();
        state.units[index].sq = sq;
        state.units[index].region = Region::Surface;
    }
    state
}

fn east_rift() -> Action {
    Action::PullApart { source: PullApartSource::Avatar, sq: 7, direction: RiftDirection::East }
}

#[track_caller]
fn act(state: &mut GameState, player: u8, action: Action, registry: &StaticScriptRegistry) {
    assert!(expand_actions_with(state, player, registry).contains(&action));
    apply_action_with::<false, _>(state, player, action, registry, &mut Vec::new()).unwrap();
}

#[test]
fn lavamancer_rejects_illegal_rifts_before_payment() {
    let registry = StaticScriptRegistry::build();
    let state = realm();
    let action = east_rift();
    assert!(expand_actions_with(&state, 0, &registry).contains(&action));

    let mut wrong_ability = state.clone();
    let index = wrong_ability.unit_index(wrong_ability.players[0].avatar_unit_id).unwrap();
    wrong_ability.units[index].card = card("Sorcerer");
    wrong_ability.players[0].hand.clear();
    wrong_ability.players[0].hand.push(card("Rift Valley"));
    // The very same shift is legal as a site play but cannot be charged
    // as an activation, even with enough mana and threshold.
    let site_play = Action::PullApart {
        source: PullApartSource::Site { hand_idx: Some(0), copy_from: None },
        sq: 7,
        direction: RiftDirection::East,
    };
    assert!(expand_actions_with(&wrong_ability, 0, &registry).contains(&site_play));
    let mut missing_fire = state.clone();
    missing_fire.sites[0] = Some(Site::played(card("Valley"), 0, 0));
    let mut missing_earth = state.clone();
    missing_earth.sites[6] = Some(Site::played(card("Valley"), 1, 6));
    missing_earth.gain_mana(0, 1);
    let mut missing_mana = state.clone();
    missing_mana.sites[12] = None;
    let mut cannot_shift = state.clone();
    cannot_shift.sites[7] = Some(Site::played(card("Bedrock"), 1, 7));
    let mut too_early = state.clone();
    too_early.phase = Phase::Start;
    let mut silenced = state.clone();
    let index = silenced.unit_index(silenced.players[0].avatar_unit_id).unwrap();
    silenced.units[index].silenced = true;
    for mut invalid in [wrong_ability, missing_fire, missing_earth, missing_mana, cannot_shift, too_early, silenced] {
        let before = format!("{invalid:?}");
        assert!(!expand_actions_with(&invalid, 0, &registry).contains(&action));
        assert!(apply_action_with::<false, _>(&mut invalid, 0, action, &registry, &mut Vec::new()).is_err());
        assert_eq!(format!("{invalid:?}"), before);
    }
}

#[test]
fn lavamancer_rejects_legacy_nondirectional_activation() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let action = Action::ActivateAbility {
        source_id: state.players[0].avatar_unit_id,
        ability: Activation::Printed { slot: 0, target_sq: None, target_unit: None },
    };
    assert!(!expand_actions_with(&state, 0, &registry).contains(&action));
    let before = format!("{state:?}");
    assert!(apply_action_with::<false, _>(&mut state, 0, action, &registry, &mut Vec::new()).is_err());
    assert_eq!(format!("{state:?}"), before);
}

#[test]
fn lavamancer_creates_rubble_then_waits_for_damage_prevention() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    for sq in [1, 11, 13, 16, 17] {
        state.sites[sq] = Some(Site::played(card("Valley"), 1, sq as u8));
    }
    let avatar_index = state.unit_index(state.players[0].avatar_unit_id).unwrap();
    state.units[avatar_index].tapped = true;
    let turtle = summon_token_at(&mut state, "Tufted Turtles", 1, 7, Region::Surface).unwrap();
    let turtle_index = state.unit_index(turtle).unwrap();
    state.units[turtle_index].ward = true;
    let shifted_out = summon_token_at(&mut state, "Bosk Troll", 1, 8, Region::Surface).unwrap();
    let diagonal_ally = summon_token_at(&mut state, "Bosk Troll", 0, 1, Region::Surface).unwrap();
    let underground = summon_token_at(&mut state, "Awakened Mummies", 1, 6, Region::Underground).unwrap();
    let giant = summon_token_at(&mut state, "Mountain Giant", 1, 11, Region::Surface).unwrap();
    let leprechaun = summon_token_at(&mut state, "Kettletop Leprechaun", 1, 13, Region::Surface).unwrap();
    let leprechaun_index = state.unit_index(leprechaun).unwrap();
    state.units[leprechaun_index].damage = 1;
    state.players[1].atlas.push(card("Valley"));
    let opposing_hand = state.players[1].hand.len();
    let opponent = state.players[1].avatar_unit_id;
    let life = state.avatar_of(1).unwrap().life;
    let mana = state.available_mana(0);

    let action = east_rift();
    #[cfg(feature = "ecs-replay")]
    {
        let viewer = 0_u8.try_into().unwrap();
        let view = sorcery_engine::ecs::observation::observe_for_policy(&state, viewer, &registry);
        assert!(view.visible_choices.contains(&action));
    }
    act(&mut state, 0, action, &registry);
    assert!(state.units[avatar_index].tapped);
    assert_eq!(state.available_mana(0), mana - 3);
    let rubble = state.sites[7].unwrap();
    assert!(rubble.is_rubble);
    assert_eq!(rubble.card, card("Rubble"));
    assert_eq!(state.sites[8].unwrap().card, card("Valley"));
    assert_eq!(state.sites[9].unwrap().card, card("Spire"));
    assert_eq!(state.pending_spell_damage_source(), Some(rubble.card));
    assert_eq!(state.units[turtle_index].sq, 8);
    assert_eq!(state.units[state.unit_index(shifted_out).unwrap()].sq, 9);
    for id in [turtle, shifted_out, diagonal_ally, underground, giant] {
        assert_eq!(state.units[state.unit_index(id).unwrap()].damage, 0);
    }

    let ward = Action::ChooseDamagePrevention { unit_id: turtle, effect: DamagePrevention::Ward };
    let shell = Action::ChooseDamagePrevention { unit_id: turtle, effect: DamagePrevention::Spend(PreventionKind::Printed) };
    assert!(state.unit_index(leprechaun).is_some());
    assert_eq!(state.players[1].hand.len(), opposing_hand);
    let offers = expand_actions_with(&state, 1, &registry);
    assert_eq!(offers.len(), 2);
    assert!(offers.contains(&ward) && offers.contains(&shell));
    assert!(expand_actions_with(&state, 0, &registry).is_empty());
    act(&mut state, 1, shell, &registry);
    assert!(state.units[state.unit_index(turtle).unwrap()].ward);
    assert_eq!(state.available_mana(0), mana - 3);
    assert_eq!(state.units[state.unit_index(opponent).unwrap()].life, life);
    for (id, damage) in [(turtle, 0), (shifted_out, 0), (diagonal_ally, 1), (underground, 0), (giant, 1)] {
        assert_eq!(state.units[state.unit_index(id).unwrap()].damage, damage);
    }
    assert!(state.unit_index(leprechaun).is_none());
    assert_eq!(state.players[1].hand.len(), opposing_hand + 1);
    assert!(state.players[1].atlas.is_empty());
    assert!(!state.has_pending_response());
}

#[test]
fn lavamancer_can_split_a_column_and_shift_its_existing_occupants() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.sites[2] = Some(Site::played(card("Spire"), 1, 2));
    state.sites[17] = None;
    let occupant = summon_token_at(&mut state, "Bosk Troll", 1, 12, Region::Surface).unwrap();
    let mana = state.available_mana(0);
    act(&mut state, 0, Action::PullApart { source: PullApartSource::Avatar, sq: 7, direction: RiftDirection::North }, &registry);
    assert_eq!(state.available_mana(0), mana - 3);
    assert!(state.sites[7].unwrap().is_rubble);
    assert_eq!(state.sites[12].unwrap().card, card("Valley"));
    assert_eq!(state.sites[17].unwrap().card, card("Valley"));
    let unit = &state.units[state.unit_index(occupant).unwrap()];
    assert_eq!(Loc { sq: unit.sq, region: unit.region }, Loc { sq: 17, region: Region::Surface });
    assert_eq!(unit.damage, 0);
    assert!(!state.has_pending_response());
}

#[test]
fn pull_apart_moves_one_location_units_and_hits_the_stationary_giant_once() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    state.sites[13] = Some(Site::played(card("Valley"), 1, 13));
    let giant = summon_token_at(&mut state, "Mountain Giant", 1, 7, Region::Surface).unwrap();
    let troll = summon_token_at(&mut state, "Bosk Troll", 1, 7, Region::Surface).unwrap();
    act(&mut state, 0, east_rift(), &registry);
    let giant = &state.units[state.unit_index(giant).unwrap()];
    let troll = &state.units[state.unit_index(troll).unwrap()];
    assert_eq!((giant.sq, giant.damage), (7, 1));
    assert_eq!((troll.sq, troll.damage), (8, 1));
    assert!(state.sites[7].unwrap().is_rubble);
}
