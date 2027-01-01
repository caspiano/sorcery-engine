use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::observation::observe_for_policy;
use sorcery_engine::effects::{EffectCtx, HookFn, NoopRegistry, ScriptRegistry, move_unit_during_effect, summon_token_at};
use sorcery_engine::engine::{
    Action, DeckChoice, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site, Unit};

fn realm() -> GameState {
    let deck = || DeckSpec {
        avatar: card_by_name("Avatar of Air").unwrap(),
        spellbook: vec![],
        atlas: vec![],
        collection: vec![],
    };
    let mut state = create_game_in_format(
        [deck(), deck()],
        17,
        0,
        GameFormat::Constructed,
    );
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card_by_name("Valley").unwrap(), 1, sq as u8));
    }
    for (player, square) in [(0, 19), (1, 18)] {
        let index = state
            .unit_index(state.players[player].avatar_unit_id)
            .unwrap();
        state.units[index].sq = square;
    }
    state
}

fn unit(state: &GameState, id: u16) -> &Unit {
    &state.units[state.unit_index(id).unwrap()]
}

fn declare(source_id: u16, target_id: u16) -> Action {
    Action::OrderStartTargetedTrigger {
        source_id,
        target_id,
    }
}

fn act(state: &mut GameState, player: u8, action: Action, registry: &impl ScriptRegistry) {
    apply_action_with::<false, _>(state, player, action, registry, &mut vec![]).unwrap();
}

#[test]
fn tooth_faeries_offer_visible_nearby_enemies_and_ward_breaks_without_tapping() {
    let mut state = realm();
    let faeries = summon_token_at(&mut state, "Tooth Faeries", 1, 6, Region::Surface).unwrap();
    let warded =
        summon_token_at(&mut state, "Apprentice Wizard", 0, 7, Region::Surface).unwrap();
    let plain = summon_token_at(&mut state, "Bosk Troll", 0, 11, Region::Surface).unwrap();
    let hidden = summon_token_at(&mut state, "Foot Soldier", 0, 12, Region::Surface).unwrap();
    let below =
        summon_token_at(&mut state, "Foot Soldier", 0, 11, Region::Underground).unwrap();
    let index = state.unit_index(hidden).unwrap();
    state.units[index].stealth = true;
    let index = state.unit_index(warded).unwrap();
    state.units[index].ward = true;
    act(&mut state, 0, Action::EndTurn, &NoopRegistry);
    let offers = [declare(faeries, warded), declare(faeries, plain)];
    assert_eq!(expand_actions_with(&state, 1, &NoopRegistry), offers);
    assert_eq!(
        observe_for_policy(&state, 1u8.try_into().unwrap(), &NoopRegistry).visible_choices,
        offers
    );
    assert!(expand_actions_with(&state, 0, &NoopRegistry).is_empty());
    for (seat, forged) in [
        (0, offers[0]),
        (1, declare(faeries, hidden)),
        (1, declare(faeries, below)),
    ] {
        assert!(
            apply_action_with::<false, _>(&mut state, seat, forged, &NoopRegistry, &mut vec![])
                .is_err()
        );
        assert_eq!(expand_actions_with(&state, 1, &NoopRegistry), offers);
    }

    let mut branch = state.clone();
    act(&mut branch, 1, offers[1], &NoopRegistry);
    assert!(unit(&branch, plain).tapped);
    assert!(unit(&branch, warded).ward);

    act(&mut state, 1, offers[0], &NoopRegistry);
    assert!(!unit(&state, warded).ward);
    assert!(!unit(&state, warded).tapped);
    assert!(!unit(&state, plain).tapped);
    assert!(
        expand_actions_with(&state, 1, &NoopRegistry).contains(&Action::DrawChoice {
            deck: DeckChoice::Atlas,
        })
    );
}

#[test]
fn tooth_faeries_bind_before_other_start_triggers_and_never_retarget() {
    struct Registry;
    impl ScriptRegistry for Registry {
        fn start_of_turn(&self, card: CardId) -> Option<HookFn> {
            fn move_wizard(state: &mut GameState, _: &EffectCtx) {
                let wizard = *state
                    .units
                    .iter()
                    .find(|unit| unit.card.def().name == "Apprentice Wizard")
                    .unwrap();
                move_unit_during_effect(state, wizard.id, 17, wizard.region);
            }
            (card.def().name == "Bosk Troll").then_some(move_wizard)
        }
    }

    let mut state = realm();
    let earlier = summon_token_at(&mut state, "Bosk Troll", 1, 0, Region::Surface).unwrap();
    let faeries = summon_token_at(&mut state, "Tooth Faeries", 1, 6, Region::Surface).unwrap();
    let wizard =
        summon_token_at(&mut state, "Apprentice Wizard", 0, 7, Region::Surface).unwrap();
    let other = summon_token_at(&mut state, "Foot Soldier", 0, 11, Region::Surface).unwrap();
    act(&mut state, 0, Action::EndTurn, &Registry);
    act(
        &mut state,
        1,
        Action::OrderStartTrigger { unit_id: earlier },
        &Registry,
    );
    assert_eq!(
        unit(&state, wizard).sq,
        7,
        "declarations precede resolution"
    );
    assert_eq!(
        expand_actions_with(&state, 1, &Registry),
        [declare(faeries, wizard), declare(faeries, other),]
    );
    act(&mut state, 1, declare(faeries, wizard), &Registry);
    assert_eq!(unit(&state, wizard).sq, 17);
    assert!(!unit(&state, wizard).tapped);
    assert!(!unit(&state, other).tapped);
    assert_eq!(state.phase, Phase::Start);
}
