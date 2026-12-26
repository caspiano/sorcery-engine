use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::card_by_name;
use sorcery_engine::engine::{Action, DeckSpec, apply_action_with, create_game_in_format};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn setup(card: &str) -> GameState {
    setup_with_driver(card)
}

fn setup_with_driver(card: &str) -> GameState {
    let deck = || DeckSpec { collection: vec![], avatar: card_by_name("Avatar of Earth").unwrap(), spellbook: vec![], atlas: vec![] };
    let mut state = create_game_in_format(
        [deck(), deck()], 1, 0, GameFormat::Constructed,     );
    state.phase = Phase::Main;
    state.turn = 3;
    for sq in 0..5 { state.sites[sq] = Some(Site::played(card_by_name("Valley").unwrap(), if sq == 4 { 1 } else { 0 }, sq as u8)); }
    state.players[0].hand.push(card_by_name(card).unwrap());
    state
}
fn cast(state: &mut GameState, action: Action) -> Result<(), &'static str> {
    apply_action_with::<false, _>(state, 0, action, &StaticScriptRegistry::build(), &mut vec![])
}
#[test]
fn artifact_site_placement_is_generated_and_rejected_elsewhere() {
    let state = setup("Toolbox");
    let offered = expand_actions_with(&state, 0, &StaticScriptRegistry::build());
    for sq in 0..20 {
        for region in [Region::Surface, Region::Underground, Region::Underwater, Region::Void] {
            let action = Action::CastArtifact { hand_idx: 0, sq, region };
            let should_work = sq < 4 && region == Region::Surface;
            assert_eq!(offered.contains(&action), should_work, "offer {action:?}");
            assert_eq!(cast(&mut state.clone(), action).is_ok(), should_work, "apply {action:?}");
        }
    }
}

#[test]
fn carriable_artifacts_can_be_conjured_on_an_allied_unit() {
    let first = conjure_carried_artifact();
    let replay = conjure_carried_artifact();
    #[cfg(feature = "ecs-replay")]
    assert_eq!(
        sorcery_engine::ecs::snapshot::capture_death_parity(&first),
        sorcery_engine::ecs::snapshot::capture_death_parity(&replay),
    );
    #[cfg(not(feature = "ecs-replay"))]
    assert_eq!(first.next_id, replay.next_id);
}

fn conjure_carried_artifact() -> GameState {
    use sorcery_engine::effects::summon_token_at;
    let mut state = setup_with_driver("Toolbox");
    let ally = summon_token_at(&mut state, "Bosk Troll", 0, 4, Region::Surface).unwrap();
    let enemy = state.players[1].avatar_unit_id;
    let chosen = Action::CastCarriedArtifact { hand_idx: 0, unit_id: ally };
    let forbidden = Action::CastCarriedArtifact { hand_idx: 0, unit_id: enemy };
    let offered = expand_actions_with(&state, 0, &StaticScriptRegistry::build());
    assert!(offered.contains(&chosen));
    assert!(!offered.contains(&forbidden));
    assert!(cast(&mut state.clone(), forbidden).is_err());
    let id = state.next_id;
    cast(&mut state, chosen).unwrap();
    let artifact = state.artifacts.last().unwrap();
    assert_eq!((artifact.sq, artifact.region, artifact.carried_by), (4, Region::Surface, Some(ally)));
    assert_eq!(artifact.id, id);
    assert_eq!(state.next_id, id + 1);
    state
}

#[test]
fn monuments_cannot_be_conjured_carried() {
    let mut state = setup("The Immortal Throne");
    let ally = state.players[0].avatar_unit_id;
    let action = Action::CastCarriedArtifact { hand_idx: 0, unit_id: ally };
    assert!(!expand_actions_with(&state, 0, &StaticScriptRegistry::build()).contains(&action));
    assert!(cast(&mut state, action).is_err());
}
