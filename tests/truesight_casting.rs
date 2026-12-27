use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::{observation::observe_for_policy};
use sorcery_engine::effects::{NoopRegistry, summon_token_at};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_without_hooks, create_game_in_format,
};
use sorcery_engine::grid::{Region, bit};
use sorcery_engine::state::{Artifact, Aura, GameFormat, GameState, Phase, Site};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm(spell: &str) -> GameState {
    let deck = || DeckSpec {
        avatar: card("Avatar of Earth"),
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
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, slot) in state.sites.iter_mut().enumerate() {
        let name = if sq == 0 { "Spire" } else { "Valley" };
        *slot = Some(Site::played(card(name), 0, sq as u8));
    }
    state.players[0].hand.push(card(spell));
    state
}

fn equip(state: &mut GameState, name: &str, bearer: u16) -> u16 {
    let unit = state.units[state.unit_index(bearer).unwrap()];
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card(name),
        owner: unit.owner,
        controller: unit.controller,
        sq: unit.sq,
        region: unit.region,
        carried_by: Some(bearer),
        tapped: false,
        facing: 0,
    });
    id
}

fn hidden(state: &mut GameState, name: &str, sq: u8, region: Region) -> u16 {
    let id = summon_token_at(state, name, 1, sq, region).unwrap();
    let index = state.unit_index(id).unwrap();
    state.units[index].stealth = true;
    id
}

fn cast(caster_id: u16, target_unit: u16, target_sq: Option<u8>) -> Action {
    Action::CastMagic {
        hand_idx: 0,
        caster_id,
        target_sq,
        target_unit: Some(target_unit),
    }
}

fn assert_refused(state: &mut GameState, action: Action) {
    assert!(!expand_actions_with(state, 0, &NoopRegistry).contains(&action));
    let before = format!("{state:?}");
    assert!(apply_action_without_hooks(state, 0, action).is_err());
    assert_eq!(before, format!("{state:?}"));
}

#[test]
fn truesight_crossbow_opens_the_bearers_spell_target_and_respects_ward() {
    let mut state = realm("Zap!");
    let bearer =
        summon_token_at(&mut state, "Apprentice Wizard", 0, 5, Region::Surface).unwrap();
    let avatar = state.players[0].avatar_unit_id;
    let target = hidden(&mut state, "Atlas Wanderers", 6, Region::Surface);
    let zap = cast(bearer, target, Some(6));
    assert_refused(&mut state, zap);
    equip(&mut state, "Truesight Crossbow", bearer);
    assert_refused(&mut state, cast(avatar, target, Some(6)));
    assert!(expand_actions_with(&state, 0, &NoopRegistry).contains(&zap));
    let observed = observe_for_policy(&state, 0u8.try_into().unwrap(), &NoopRegistry);
    assert!(observed.visible_choices.contains(&zap));
    assert!(
        !observed
            .visible_choices
            .contains(&cast(avatar, target, Some(6)))
    );

    let warded_index = state.unit_index(target).unwrap();
    let mut warded = state.clone();
    warded.units[warded_index].ward = true;
    apply_action_without_hooks(&mut warded, 0, zap).unwrap();
    assert!(!warded.units[warded_index].ward);
    assert_eq!(warded.units[warded_index].damage, 0);
    apply_action_without_hooks(&mut state, 0, zap).unwrap();
    assert_eq!(state.units[state.unit_index(target).unwrap()].damage, 1);
    assert_eq!(state.players[0].cemetery.as_slice(), &[card("Zap!")]);
}

#[test]
fn truesight_crossbow_respects_region_magic_protection_and_acid_rain() {
    let mut state = realm("Zap!");
    let bearer =
        summon_token_at(&mut state, "Apprentice Wizard", 0, 5, Region::Surface).unwrap();
    let other_region = hidden(&mut state, "Cave Trolls", 6, Region::Underground);
    let protected = hidden(&mut state, "Atlas Wanderers", 7, Region::Surface);
    let surface = hidden(&mut state, "Atlas Wanderers", 8, Region::Surface);
    let crossbow = equip(&mut state, "Truesight Crossbow", bearer);
    equip(&mut state, "Amulet of Niniane", protected);
    assert_refused(&mut state, cast(bearer, other_region, Some(6)));
    assert_refused(&mut state, cast(bearer, protected, Some(7)));
    let zap = cast(bearer, surface, Some(8));
    assert!(expand_actions_with(&state, 0, &NoopRegistry).contains(&zap));

    let id = state.alloc_id();
    state.auras.push(Aura {
        mesmerism: None,
        animation: None,
        copied_from: None,
        owner: 1,
        id,
        card: card("Acid Rain"),
        controller: 1,
        sq_mask: bit(5) | bit(6) | bit(10) | bit(11),
        entered_turn: 1,
        entered_at: 0,
        border: None,
    });
    assert_refused(&mut state, zap);
    let gear = sorcery_engine::ecs::query::View::new(&state)
        .carried_artifacts(bearer.try_into().unwrap());
    assert_eq!(gear.map(|item| item.id).collect::<Vec<_>>(), [crossbow]);
    state.auras.pop();
    assert!(expand_actions_with(&state, 0, &NoopRegistry).contains(&zap));
}

#[test]
fn truesight_crossbow_can_target_an_artifact_carried_by_a_stealthed_enemy() {
    let mut state = realm("Bury");
    let bearer =
        summon_token_at(&mut state, "Apprentice Wizard", 0, 5, Region::Surface).unwrap();
    let hidden_carrier = hidden(&mut state, "Cave Trolls", 6, Region::Surface);
    let artifact = equip(&mut state, "Bull Whip", hidden_carrier);
    let bury = cast(bearer, artifact, None);
    assert_refused(&mut state, bury);
    equip(&mut state, "Truesight Crossbow", bearer);
    assert!(expand_actions_with(&state, 0, &NoopRegistry).contains(&bury));
    apply_action_without_hooks(&mut state, 0, bury).unwrap();
    assert_eq!(
        state.units[state.unit_index(hidden_carrier).unwrap()].region,
        Region::Underground
    );
    let buried = state
        .artifacts
        .iter()
        .find(|item| item.id == artifact)
        .unwrap();
    assert_eq!(
        (buried.region, buried.carried_by),
        (Region::Underground, Some(hidden_carrier))
    );
}
