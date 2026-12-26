use sorcery_engine::engine::PreventionKind;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::{observation::observe_for_policy};
use sorcery_engine::effects::{
    EffectCtx, HookFn, HookKind, ScriptRegistry, TraceHit, deal_damage_simultaneously,
    summon_token_at,
};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format, draw_spellbook,
};
use sorcery_engine::grid::{CardinalDirection, Region};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

const REST_SQ: u8 = 6;
const TRAP_SQ: u8 = 7;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm(avatar: &str) -> GameState {
    let decks = std::array::from_fn(|seat| DeckSpec {
        avatar: card(if seat == 0 { avatar } else { "Avatar of Earth" }),
        atlas: Vec::new(),
        spellbook: Vec::new(),
        collection: Vec::new(),
    });
    let mut state =
        create_game_in_format(decks, 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Valley"), 0, sq as u8));
    }
    state.sites[REST_SQ as usize] = None;
    state.players[0].hand.push(card("Trapper's Rest"));
    state
}

fn face_up(state: &mut GameState, name: &str, sq: u8) {
    let mut site = Site::played(card(name), 1, sq);
    site.card = site.face_down.take().unwrap();
    state.sites[sq as usize] = Some(site);
}

fn play() -> Action {
    Action::AvatarPlaySite {
        hand_idx: 0,
        sq: REST_SQ,
    }
}

fn spring(sq: u8, target: Option<u16>) -> Action {
    Action::SpringTrap {
        sq,
        target_sq: None,
        target_unit: target,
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
fn rest_holds_geomancers_follow_up_through_a_damage_trap_choice() {
    use sorcery_engine::engine::DamagePrevention;
    let registry = StaticScriptRegistry::build();
    let mut state = realm("Geomancer");
    state.sites[1] = None;
    state.sites[3] = None;
    face_up(&mut state, "Spike Trap", TRAP_SQ);
    let turtle =
        summon_token_at(&mut state, "Tufted Turtles", 1, TRAP_SQ, Region::Surface).unwrap();
    let index = state.unit_index(turtle).unwrap();
    state.units[index].ward = true;
    let mut trace = Vec::new();
    act(&mut state, 0, play(), &registry, &mut trace).unwrap();
    let mana = state.available_mana(0);
    act(
        &mut state,
        0,
        spring(TRAP_SQ, Some(turtle)),
        &registry,
        &mut trace,
    )
    .unwrap();
    assert_eq!(state.available_mana(0), mana);
    assert!(expand_actions_with(&state, 0, &registry).is_empty());
    let offers = [DamagePrevention::Spend(PreventionKind::Printed), DamagePrevention::Ward].map(|effect| {
        Action::ChooseDamagePrevention {
            unit_id: turtle,
            effect,
        }
    });
    assert_eq!(expand_actions_with(&state, 1, &registry), offers);
    let rubble = Action::ChooseSquare { sq: Some(3) };
    assert!(act(&mut state, 0, rubble, &registry, &mut trace).is_err());
    assert!(state.sites[3].is_none());
    act(&mut state, 1, offers[0], &registry, &mut trace).unwrap();
    assert!(state.units[index].ward);
    assert_eq!(state.units[index].damage, 0);
    assert_eq!(state.sites[TRAP_SQ as usize].unwrap().controller, 1);
    assert!(expand_actions_with(&state, 0, &registry).contains(&rubble));
    act(&mut state, 0, rubble, &registry, &mut trace).unwrap();
    assert!(state.sites[3].unwrap().is_rubble);
    assert!(!state.has_pending_response());
}

#[test]
fn rest_reactivates_an_enemy_face_up_trap_under_the_choosers_control_for_one_less() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm("Avatar of Earth");
    face_up(&mut state, "Spike Trap", TRAP_SQ);
    face_up(&mut state, "Sulfur Vents", 11);
    state.sites[11].as_mut().unwrap().silenced = true;
    face_up(&mut state, "Sulfur Vents", 12);
    state.sites[5] = Some(Site::played(card("Sulfur Vents"), 1, 5));
    let victim = summon_token_at(
        &mut state,
        "Greater Blood Demon",
        1,
        TRAP_SQ,
        Region::Surface,
    )
    .unwrap();
    let mut trace = Vec::new();
    act(&mut state, 0, play(), &registry, &mut trace).unwrap();
    let selected = spring(TRAP_SQ, Some(victim));
    let expected = [selected, Action::DeclineTrapReactivation];
    assert_eq!(expand_actions_with(&state, 0, &registry), expected);
    assert_eq!(
        observe_for_policy(&state, 0u8.try_into().unwrap(), &registry).visible_choices,
        expected,
    );
    assert!(expand_actions_with(&state, 1, &registry).is_empty());
    assert!(act(&mut state, 1, selected, &registry, &mut trace).is_err());
    assert!(act(&mut state, 0, spring(5, None), &registry, &mut trace).is_err());
    assert!(act(&mut state, 0, Action::EndTurn, &registry, &mut trace).is_err());

    let mana = state.available_mana(0);
    let mut decline = state.clone();
    act(
        &mut decline,
        0,
        Action::DeclineTrapReactivation,
        &registry,
        &mut trace,
    )
    .unwrap();
    assert!(!decline.has_pending_response());
    assert_eq!(decline.available_mana(0), mana);
    assert_eq!(decline.units[decline.unit_index(victim).unwrap()].damage, 0);
    assert!(act(&mut decline, 0, selected, &registry, &mut trace).is_err());

    act(&mut state, 0, selected, &registry, &mut trace).unwrap();
    assert!(!state.has_pending_response());
    assert_eq!(state.available_mana(0), mana);
    assert_eq!(state.units[state.unit_index(victim).unwrap()].damage, 3);
    let trap = state.sites[TRAP_SQ as usize].unwrap();
    assert_eq!(
        (trap.card, trap.owner, trap.controller),
        (card("Spike Trap"), 1, 1)
    );
    assert!(trace.iter().any(|hit| hit.card == card("Spike Trap")
        && hit.controller == 0
        && hit.hook_kind == HookKind::Activate));
}

#[test]
fn rest_discounts_enemy_bouldermaws_base_cost_and_charges_bureau_access_separately() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm("Avatar of Earth");
    face_up(&mut state, "Bouldermaw", TRAP_SQ);
    state.sites[0] = Some(Site::played(card("Bureau of Occult Control"), 0, 0));
    state.players[0].collection.push(card("Rolling Boulder"));
    state.players[1].collection.push(card("Rolling Boulder"));
    let mut trace = Vec::new();
    act(&mut state, 0, play(), &registry, &mut trace).unwrap();
    let activation = Action::SpringDirectionalTrap {
        sq: TRAP_SQ,
        direction: CardinalDirection::East,
        region: Region::Underground,
    };
    assert!(expand_actions_with(&state, 0, &registry).contains(&activation));
    let mana = state.available_mana(0);
    act(&mut state, 0, activation, &registry, &mut trace).unwrap();

    assert_eq!(state.available_mana(0), mana - 7);
    assert!(state.players[0].collection.is_empty());
    assert_eq!(
        state.players[1].collection.as_slice(),
        &[card("Rolling Boulder")]
    );
    let boulder = state.artifacts[0];
    assert_eq!(
        (boulder.card, boulder.owner, boulder.sq, boulder.region),
        (card("Rolling Boulder"), 0, 9, Region::Underground)
    );
    assert_eq!(state.sites[TRAP_SQ as usize].unwrap().owner, 1);
}

struct Deathrites;
impl ScriptRegistry for Deathrites {
    fn deathrite(&self, source: CardId) -> Option<HookFn> {
        match source.def().name {
            "Field Laborers" => Some(|state, _| {
                let victims: Vec<_> = state
                    .units
                    .iter()
                    .filter(|unit| unit.card == card("Apprentice Wizard"))
                    .map(|unit| unit.id)
                    .collect();
                deal_damage_simultaneously(state, &victims, 5);
            }),
            "Apprentice Wizard" => {
                Some(|state, ctx: &EffectCtx| draw_spellbook(state, ctx.controller, 1))
            }
            _ => None,
        }
    }
}

#[test]
fn rest_resumes_the_parent_site_play_after_projectiles_and_opposing_deathrites() {
    let fire = |direction| Action::ChooseTrapProjectile {
        direction,
        region: Region::Surface,
    };
    let mut state = realm("Geomancer");
    state.sites[1] = None;
    state.sites[3] = None;
    face_up(&mut state, "Volcanic Eruption", TRAP_SQ);
    let trigger = summon_token_at(&mut state, "Field Laborers", 1, 8, Region::Surface).unwrap();
    let slot = state.unit_index(trigger).unwrap();
    state.units[slot].damage = 1;
    let victims = [13, 14].map(|sq| {
        summon_token_at(&mut state, "Apprentice Wizard", 1, sq, Region::Surface).unwrap()
    });
    state.players[1].spellbook.extend([card("Zap!"); 2]);
    let mut trace = Vec::new();

    act(&mut state, 0, play(), &Deathrites, &mut trace).unwrap();
    assert_eq!(
        expand_actions_with(&state, 0, &Deathrites),
        [spring(TRAP_SQ, None), Action::DeclineTrapReactivation]
    );
    let mana = state.available_mana(0);
    act(
        &mut state,
        0,
        spring(TRAP_SQ, None),
        &Deathrites,
        &mut trace,
    )
    .unwrap();
    assert_eq!(state.available_mana(0), mana - 1);
    assert_eq!(
        state.pending_projectile_source(),
        Some(card("Volcanic Eruption"))
    );
    act(
        &mut state,
        0,
        fire(CardinalDirection::East),
        &Deathrites,
        &mut trace,
    )
    .unwrap();
    let death_orders = victims.map(|unit_id| Action::OrderDeathrite { unit_id });
    assert_eq!(expand_actions_with(&state, 1, &Deathrites), death_orders);
    assert_eq!(state.action_player(), 1);
    assert!(state.sites[1].is_none() && state.sites[3].is_none());
    assert!(
        act(
            &mut state,
            0,
            Action::ChooseSquare { sq: Some(3) },
            &Deathrites,
            &mut trace
        )
        .is_err()
    );

    let mut terminal = state.clone();
    terminal.players[1].spellbook.clear();
    act(&mut terminal, 1, death_orders[0], &Deathrites, &mut trace).unwrap();
    assert_eq!(terminal.winner, Some(0));
    assert!(!terminal.has_pending_response());
    assert!(terminal.sites[1].is_none() && terminal.sites[3].is_none());

    act(&mut state, 1, death_orders[1], &Deathrites, &mut trace).unwrap();
    assert_eq!(
        state.pending_projectile_source(),
        Some(card("Volcanic Eruption"))
    );
    act(
        &mut state,
        0,
        fire(CardinalDirection::South),
        &Deathrites,
        &mut trace,
    )
    .unwrap();
    act(
        &mut state,
        0,
        fire(CardinalDirection::North),
        &Deathrites,
        &mut trace,
    )
    .unwrap();
    assert_eq!(
        expand_actions_with(&state, 0, &Deathrites),
        [
            Action::ChooseSquare { sq: Some(1) },
            Action::ChooseSquare { sq: Some(3) }
        ]
    );
    act(
        &mut state,
        0,
        Action::ChooseSquare { sq: Some(3) },
        &Deathrites,
        &mut trace,
    )
    .unwrap();
    assert!(state.sites[3].unwrap().is_rubble);
    assert!(!state.has_pending_response());
}
