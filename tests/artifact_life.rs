use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::observation::observe_for_policy;
use sorcery_engine::effects::{
    EffectCtx, HookFn, HookKind, ScriptRegistry, TraceHit, summon_token_at,
};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let deck = || DeckSpec {
        avatar: card("Avatar of Fire"),
        spellbook: vec![card("Firebolts"); 8],
        atlas: vec![card("Bonfire"); 8],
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
        *site = Some(Site::played(card("Bonfire"), 0, sq as u8));
    }
    state
}

fn artifact(state: &mut GameState, name: &str, owner: u8, sq: u8, carried_by: Option<u16>) -> u16 {
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card(name),
        sq,
        region: Region::Surface,
        owner,
        controller: owner,
        carried_by,
        tapped: false,
        facing: 0,
    });
    id
}

fn set_life(state: &mut GameState, player: usize, life: i16) {
    let index = state
        .unit_index(state.players[player].avatar_unit_id)
        .unwrap();
    state.units[index].life = life;
}

fn act(
    state: &mut GameState,
    registry: &impl ScriptRegistry,
    player: u8,
    action: Action,
) -> Vec<TraceHit> {
    let mut trace = Vec::new();
    apply_action_with::<true, _>(state, player, action, registry, &mut trace)
        .unwrap_or_else(|reason| panic!("{action:?}: {reason}"));
    trace
}

fn heal(artifact_id: u16, victim_id: u16) -> Action {
    Action::OrderArtifactDeathTrigger {
        artifact_id,
        victim_id,
    }
}

#[test]
fn alabaster_box_heals_its_bearers_controller_for_each_nearby_death() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    set_life(&mut state, 0, 15);
    set_life(&mut state, 1, 15);
    let bearer = summon_token_at(&mut state, "Bosk Troll", 1, 6, Region::Surface).unwrap();
    let box_id = artifact(&mut state, "Alabaster Box", 0, 6, Some(bearer));
    artifact(&mut state, "Alabaster Box", 0, 6, None);
    let far = summon_token_at(&mut state, "Bosk Troll", 0, 17, Region::Surface).unwrap();
    artifact(&mut state, "Alabaster Box", 0, 17, Some(far));
    let first = summon_token_at(&mut state, "Skeleton", 0, 7, Region::Surface).unwrap();
    let second = summon_token_at(&mut state, "Skeleton", 1, 7, Region::Surface).unwrap();
    state.players[0].hand = vec![card("Minor Explosion")];
    let cast = Action::CastMagic {
        hand_idx: 0,
        caster_id: state.players[0].avatar_unit_id,
        target_sq: Some(7),
        target_unit: None,
    };
    act(&mut state, &registry, 0, cast);
    assert_eq!(state.avatar_of(1).unwrap().life, 15);
    assert!(state.players[0].cemetery.is_empty());
    let options = [heal(box_id, first), heal(box_id, second)];
    assert_eq!(expand_actions_with(&state, 1, &registry), options);
    assert!(expand_actions_with(&state, 0, &registry).is_empty());
    assert_eq!(
        observe_for_policy(&state, 1u8.try_into().unwrap(), &registry).visible_choices,
        options,
    );

    let trace = act(&mut state, &registry, 1, options[1]);
    let order: Vec<_> = trace
        .iter()
        .filter_map(|event| match event.hook_kind {
            HookKind::ArtifactDeathTrigger { victim_id, .. } => Some(victim_id),
            _ => None,
        })
        .collect();
    assert_eq!(order, [second, first]);
    assert!(state.unit_index(first).is_none() && state.unit_index(second).is_none());
    assert_eq!(state.avatar_of(0).unwrap().life, 15);
    assert_eq!(state.avatar_of(1).unwrap().life, 17);
    assert_eq!(
        state.players[0].cemetery.as_slice(),
        &[card("Minor Explosion")]
    );
}

#[test]
fn alabaster_box_uses_actual_death_and_regions_and_skips_a_departed_source() {
    struct DeathriteRemovesArtifact;
    impl ScriptRegistry for DeathriteRemovesArtifact {
        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            (card.def().name == "Skeleton").then_some(|state: &mut GameState, _: &EffectCtx| {
                let index = state
                    .artifacts
                    .iter()
                    .position(|artifact| artifact.card.def().name == "Alabaster Box")
                    .unwrap();
                state.artifacts.remove(index);
            })
        }
    }
    let mut state = realm();
    let registry = DeathriteRemovesArtifact;
    set_life(&mut state, 1, 15);
    let bearer = summon_token_at(&mut state, "Bosk Troll", 1, 6, Region::Surface).unwrap();
    let artifact = artifact(&mut state, "Alabaster Box", 0, 6, Some(bearer));
    let dead = summon_token_at(&mut state, "Skeleton", 1, 7, Region::Surface).unwrap();
    let nearby_below =
        summon_token_at(&mut state, "Hounds of Ondaros", 1, 7, Region::Underground).unwrap();
    let below_slot = state.unit_index(nearby_below).unwrap();
    state.units[below_slot].damage = 5;
    let cat = summon_token_at(&mut state, "Black Cat", 1, 6, Region::Surface).unwrap();
    let cat_slot = state.unit_index(cat).unwrap();
    state.units[cat_slot].damage = 5;
    state.sites[2] = Some(Site::played(card("Spire"), 0, 2));
    state.players[0].hand = vec![card("Zap!")];
    let zap = Action::CastMagic {
        hand_idx: 0,
        caster_id: state.players[0].avatar_unit_id,
        target_sq: Some(7),
        target_unit: Some(dead),
    };
    act(&mut state, &registry, 0, zap);
    let deathrite = Action::OrderDeathrite { unit_id: dead };
    assert_eq!(
        expand_actions_with(&state, 1, &registry),
        [deathrite, heal(artifact, dead)]
    );
    let event = HookKind::ArtifactDeathTrigger {
        artifact_id: artifact,
        victim_id: dead,
    };
    for (choice, life, fired) in [(deathrite, 15, false), (heal(artifact, dead), 16, true)] {
        let mut branch = state.clone();
        let trace = act(&mut branch, &registry, 1, choice);
        assert!(branch.artifacts.is_empty());
        assert!(branch.unit_index(nearby_below).is_none());
        let cat_slot = branch.unit_index(cat).unwrap();
        assert_eq!(branch.units[cat_slot].lives_spent(), 1);
        assert_eq!(branch.avatar_of(1).unwrap().life, life);
        assert_eq!(trace.iter().any(|hit| hit.hook_kind == event), fired);
    }
}

#[test]
fn uncontrolled_eggs_are_ordered_by_the_owner_and_change_the_live_site_controllers_life() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    set_life(&mut state, 0, 1);
    set_life(&mut state, 1, 15);
    let angel = artifact(&mut state, "Angel's Egg", 1, 7, None);
    let devil = artifact(&mut state, "Devil's Egg", 1, 7, None);
    act(&mut state, &registry, 0, Action::EndTurn);
    let select = |source_id| Action::OrderEndTrigger { source_id };
    let offers = [select(angel), select(devil)];
    assert_eq!(expand_actions_with(&state, 1, &registry), offers);
    assert!(expand_actions_with(&state, 0, &registry).is_empty());
    for (action, life, at_door) in [(offers[0], 1, false), (offers[1], 0, true)] {
        let mut branch = state.clone();
        act(&mut branch, &registry, 1, action);
        assert_eq!(branch.avatar_of(0).unwrap().life, life);
        assert_eq!(branch.avatar_of(0).unwrap().deaths_door, at_door);
        assert_eq!(branch.avatar_of(1).unwrap().life, 15);
        assert_ne!(branch.phase, Phase::Over);
        assert_eq!(branch.turn, 6);
    }
}

#[test]
fn a_carried_egg_still_affects_the_site_and_an_egg_in_the_void_has_no_recipient() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    set_life(&mut state, 0, 12);
    set_life(&mut state, 1, 12);
    state.sites[7].as_mut().unwrap().controller = 1;
    let bearer = summon_token_at(&mut state, "Bosk Troll", 0, 7, Region::Surface).unwrap();
    artifact(&mut state, "Angel's Egg", 0, 7, Some(bearer));
    state.sites[8] = None;
    let void = artifact(&mut state, "Devil's Egg", 0, 8, None);
    state
        .artifacts
        .iter_mut()
        .find(|artifact| artifact.id == void)
        .unwrap()
        .region = Region::Void;
    act(&mut state, &registry, 0, Action::EndTurn);
    let order = expand_actions_with(&state, 0, &registry);
    assert_eq!(order.len(), 2);
    act(&mut state, &registry, 0, order[0]);
    assert_eq!(state.avatar_of(0).unwrap().life, 12);
    assert_eq!(state.avatar_of(1).unwrap().life, 13);
}
