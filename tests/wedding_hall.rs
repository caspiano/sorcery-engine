use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, Keywords, Thresholds, card_by_name};
use sorcery_engine::ecs::{observation::observe_for_policy};
use sorcery_engine::effects::{
    EffectCtx, HookFn, HookKind, NoopRegistry, ScriptRegistry, TraceHit, move_unit_during_effect, summon_token_at,
};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};

const HALL: u8 = 6;
const NEARBY: u8 = 7;
const ORDER_HALL: Action = Action::OrderStartSiteTrigger { sq: HALL };

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm(hall_controller: u8, seer: bool) -> GameState {
    let decks = std::array::from_fn(|seat| DeckSpec {
        avatar: card(if seat == 1 && seer {
            "Seer"
        } else {
            "Avatar of Earth"
        }),
        atlas: Vec::new(),
        spellbook: Vec::new(),
        collection: Vec::new(),
    });
    let mut state =
        create_game_in_format(decks, 17, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Valley"), 0, sq as u8));
    }
    let mut hall = Site::played(card("Wedding Hall"), hall_controller, HALL);
    hall.entered_at = 1;
    state.sites[HALL as usize] = Some(hall);
    state
}

fn place_royals(state: &mut GameState, queen_sq: u8, queen_region: Region) {
    summon_token_at(state, "King Arthur", 1, HALL, Region::Surface).unwrap();
    let queen = summon_token_at(state, "Queen Guinevere", 0, queen_sq, queen_region).unwrap();
    if queen_region == Region::Underwater {
        let index = state.unit_index(queen).unwrap();
        state.units[index].extra_keywords.0 |= Keywords::SUBMERGE;
    }
}

fn act(
    state: &mut GameState,
    player: u8,
    action: Action,
    registry: &impl ScriptRegistry,
    trace: &mut Vec<TraceHit>,
) -> Result<(), &'static str> {
    apply_action_with::<true, _>(state, player, action, registry, trace)
}

#[test]
fn hall_wins_on_its_controllers_turn_before_the_draw_with_royals_in_both_regions() {
    let mut state = realm(1, false);
    let hall = state.sites[HALL as usize].as_mut().unwrap();
    hall.tapped = true;
    place_royals(&mut state, HALL, Region::Underwater);
    let mut trace = Vec::new();
    act(&mut state, 0, Action::EndTurn, &NoopRegistry, &mut trace).unwrap();
    assert_eq!(state.winner, Some(1));
    assert_eq!(state.phase, Phase::Over);
    assert!(!state.decked_out);
    assert!(!state.has_pending_response());
    assert!(trace.iter().any(|hit| {
        hit.card == card("Wedding Hall")
            && hit.controller == 1
            && hit.hook_kind == HookKind::StartOfTurn
    }));
}

#[test]
fn hall_is_inactive_when_silenced_or_on_another_players_turn() {
    for (controller, silenced) in [(1, true), (0, false)] {
        let mut state = realm(controller, false);
        state.sites[HALL as usize].as_mut().unwrap().silenced = silenced;
        place_royals(&mut state, HALL, Region::Surface);
        let mut trace = Vec::new();
        act(&mut state, 0, Action::EndTurn, &NoopRegistry, &mut trace).unwrap();
        assert_eq!(state.phase, Phase::Start);
        assert_eq!(state.winner, None);
        assert!(!trace.iter().any(|hit| hit.card == card("Wedding Hall")));
    }
}

#[test]
fn hall_supplies_all_affinities_and_zero_mana_until_silenced() {
    let mut state = realm(1, false);
    assert_eq!(
        state.thresholds_of(1),
        Thresholds {
            air: 1,
            earth: 1,
            fire: 1,
            water: 1
        },
    );
    assert_eq!(state.source_mana(1), 0);
    state.sites[HALL as usize].as_mut().unwrap().silenced = true;
    assert_eq!(state.source_mana(1), 1);
}

#[test]
fn hall_and_seer_share_start_order_and_hall_resumes_after_seers_choice() {
    let mut state = realm(1, true);
    place_royals(&mut state, HALL, Region::Surface);
    state.players[1].spellbook.push(card("Bone Spear"));
    let seer = state
        .units
        .iter()
        .find(|unit| unit.card == card("Seer"))
        .unwrap();
    let order_seer = Action::OrderStartTrigger { unit_id: seer.id };
    let mut trace = Vec::new();
    act(&mut state, 0, Action::EndTurn, &NoopRegistry, &mut trace).unwrap();
    let offers = expand_actions_with(&state, 1, &NoopRegistry);
    assert_eq!(offers, vec![order_seer, ORDER_HALL]);
    assert_eq!(
        observe_for_policy(&state, 1u8.try_into().unwrap(), &NoopRegistry).visible_choices,
        offers,
    );
    assert_eq!(state.winner, None);

    assert!(act(&mut state, 0, ORDER_HALL, &NoopRegistry, &mut trace).is_err());
    let wrong_site = Action::OrderStartSiteTrigger { sq: NEARBY };
    assert!(act(&mut state, 1, wrong_site, &NoopRegistry, &mut trace).is_err());
    assert_eq!(expand_actions_with(&state, 1, &NoopRegistry), offers);

    let mut hall_first = state.clone();
    act(
        &mut hall_first,
        1,
        ORDER_HALL,
        &NoopRegistry,
        &mut Vec::new(),
    )
    .unwrap();
    assert_eq!(hall_first.winner, Some(1));

    act(&mut state, 1, order_seer, &NoopRegistry, &mut trace).unwrap();
    assert_eq!(state.winner, None);
    assert!(state.has_pending_response());
    act(
        &mut state,
        1,
        Action::ChooseDeck { deck: None },
        &NoopRegistry,
        &mut trace,
    )
    .unwrap();
    assert_eq!(state.winner, Some(1));
    assert!(!state.has_pending_response());
    assert_eq!(state.players[1].spellbook.len(), 1);
}

struct ChangeRealm(HookFn);
impl ScriptRegistry for ChangeRealm {
    fn start_of_turn(&self, source: CardId) -> Option<HookFn> {
        (source == card("Field Laborers")).then_some(self.0)
    }
}

fn move_queen(state: &mut GameState, _: &EffectCtx) {
    let queen = *state
        .units
        .iter()
        .find(|unit| unit.card == card("Queen Guinevere"))
        .unwrap();
    let sq = if queen.sq == HALL { NEARBY } else { HALL };
    move_unit_during_effect(state, queen.id, sq, queen.region);
}

fn replace_hall(state: &mut GameState, _: &EffectCtx) {
    state.sites[HALL as usize].as_mut().unwrap().entered_at += 1;
}

#[test]
fn hall_latches_starting_positions_and_checks_the_original_site_at_resolution() {
    for (queen_sq, hook, hall_offered, winner) in [
        (HALL, move_queen as HookFn, true, Some(1)),
        (NEARBY, move_queen, false, None),
        (HALL, replace_hall, true, None),
    ] {
        let registry = ChangeRealm(hook);
        let mut state = realm(1, false);
        place_royals(&mut state, queen_sq, Region::Surface);
        let unit_id =
            summon_token_at(&mut state, "Field Laborers", 1, 12, Region::Surface).unwrap();
        let mut trace = Vec::new();
        act(&mut state, 0, Action::EndTurn, &registry, &mut trace).unwrap();
        let offers = expand_actions_with(&state, 1, &registry);
        assert_eq!(offers.contains(&ORDER_HALL), hall_offered);
        if hall_offered {
            act(
                &mut state,
                1,
                Action::OrderStartTrigger { unit_id },
                &registry,
                &mut trace,
            )
            .unwrap();
        }
        assert_eq!(state.winner, winner);
        assert_eq!(
            state.phase,
            if winner.is_some() {
                Phase::Over
            } else {
                Phase::Start
            }
        );
        assert!(trace.iter().any(|hit| hit.card == card("Field Laborers")));
    }
}
