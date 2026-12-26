use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::{observation::observe_for_policy};
use sorcery_engine::effects::{
    EffectCtx, HookFn, HookKind, NoopRegistry, ScriptRegistry, summon_token_at,
};
use sorcery_engine::engine::{
    Action, DeckChoice, DeckSpec, apply_action_with, create_game_in_format,
    draw_spellbook,
};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};

const PEEK_SPELL: Action = Action::ChooseDeck {
    deck: Some(DeckChoice::Spellbook),
};
const PEEK_SITE: Action = Action::ChooseDeck {
    deck: Some(DeckChoice::Atlas),
};
const DECLINE: Action = Action::ChooseDeck { deck: None };
const KEEP: Action = Action::ChooseBottom { bottom: false };
const BOTTOM: Action = Action::ChooseBottom { bottom: true };

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm(seer: usize) -> GameState {
    let decks = std::array::from_fn(|seat| DeckSpec {
        avatar: card(if seat == seer {
            "Seer"
        } else {
            "Avatar of Earth"
        }),
        atlas: Vec::new(),
        spellbook: Vec::new(),
        collection: Vec::new(),
    });
    create_game_in_format(decks, 17, 0, GameFormat::Constructed)
}

fn act(state: &mut GameState, player: u8, action: Action) -> Result<(), &'static str> {
    apply_action_with::<false, _>(state, player, action, &NoopRegistry, &mut Vec::new())
}

fn begin(state: &mut GameState) {
    act(state, 0, Action::KeepHand).unwrap();
    act(state, 1, Action::KeepHand).unwrap();
}

#[test]
fn seer_offer_reveals_only_the_chosen_pile_to_its_owner() {
    let owner = 0u8.try_into().unwrap();
    let opponent = 1u8.try_into().unwrap();
    let make = |top: CardId, seed: u32| {
        let mut state = realm(0);
        state.seed = seed;
        state.players[0]
            .atlas
            .extend([card("Valley"), card("Steppe")]);
        state.players[0].spellbook.extend([card("Bone Spear"), top]);
        begin(&mut state);
        state
    };
    let [mut left, mut right] = [make(card("Zap!"), 13), make(card("Research"), 19)];
    let draft = |state: &GameState| observe_for_policy(state, owner, &NoopRegistry);
    assert_eq!(draft(&left), draft(&right));
    assert_eq!(
        draft(&left).visible_choices,
        [PEEK_SPELL, PEEK_SITE, DECLINE]
    );
    assert_eq!(draft(&left).known_spellbook, None);
    assert_eq!(draft(&left).known_atlas, None);
    assert!(left.has_pending_response());
    assert_eq!(left.phase, Phase::Start);
    assert_eq!(left.action_player(), 0);
    #[cfg(feature = "ecs-replay")]
    let before = sorcery_engine::ecs::snapshot::capture(&left);
    assert!(act(&mut left, 1, PEEK_SPELL).is_err());
    assert!(act(&mut left, 0, BOTTOM).is_err());
    assert!(
        act(
            &mut left,
            0,
            Action::DrawChoice {
                deck: DeckChoice::Spellbook
            }
        )
        .is_err()
    );
    #[cfg(feature = "ecs-replay")]
    assert_eq!(sorcery_engine::ecs::snapshot::capture(&left), before);
    let other_before = observe_for_policy(&left, opponent, &NoopRegistry);
    act(&mut left, 0, PEEK_SPELL).unwrap();
    act(&mut right, 0, PEEK_SPELL).unwrap();
    assert_eq!(
        other_before,
        observe_for_policy(&left, opponent, &NoopRegistry)
    );
    assert_eq!(
        other_before,
        observe_for_policy(&right, opponent, &NoopRegistry)
    );
    assert_eq!(draft(&left).visible_choices, [KEEP, BOTTOM]);
    assert_eq!(
        draft(&left).known_spellbook.unwrap().top,
        Some(card("Zap!"))
    );
    assert_eq!(
        draft(&right).known_spellbook.unwrap().top,
        Some(card("Research"))
    );
    assert_eq!(draft(&left).known_atlas, None);
    assert!(left.players[0].hand.is_empty());
    assert!(act(&mut left, 0, PEEK_SITE).is_err());
    act(&mut left, 0, KEEP).unwrap();
    act(&mut right, 0, KEEP).unwrap();
    assert!(!left.has_pending_response());
    assert_eq!(left.seed, 13);
    assert_eq!(right.seed, 19);
    assert_eq!(
        draft(&left).known_spellbook.unwrap().top,
        Some(card("Zap!"))
    );
    assert!(act(&mut left, 0, BOTTOM).is_err());
    draw_spellbook(&mut left, 0, 1);
    assert_eq!(left.players[0].hand.as_slice(), &[card("Zap!")]);
    assert_eq!(draft(&left).known_spellbook, None);
}

#[test]
fn seer_bury_preserves_the_known_bottom_until_the_pile_is_depleted() {
    let owner = 0u8.try_into().unwrap();
    let mut state = realm(0);
    begin(&mut state);
    assert!(!state.has_pending_response());
    let mut state = realm(0);
    state.players[0]
        .atlas
        .extend([card("Valley"), card("Steppe")]);
    begin(&mut state);
    assert_eq!(
        expand_actions_with(&state, 0, &NoopRegistry),
        [PEEK_SITE, DECLINE]
    );
    assert!(act(&mut state, 0, PEEK_SPELL).is_err());
    let mut declined = state.clone();
    act(&mut declined, 0, DECLINE).unwrap();
    assert!(!declined.has_pending_response());
    assert_eq!(
        observe_for_policy(&declined, owner, &NoopRegistry).known_atlas,
        None
    );
    act(&mut state, 0, PEEK_SITE).unwrap();
    act(&mut state, 0, BOTTOM).unwrap();
    assert_eq!(
        state.players[0].atlas.as_slice(),
        &[card("Steppe"), card("Valley")]
    );
    let ends = observe_for_policy(&state, owner, &NoopRegistry)
        .known_atlas
        .unwrap();
    assert_eq!(ends.bottom, Some(card("Steppe")));
    assert_eq!(ends.top, None);
    sorcery_engine::engine::draw_atlas(&mut state, 0, 1);
    let ends = observe_for_policy(&state, owner, &NoopRegistry)
        .known_atlas
        .unwrap();
    assert_eq!(ends.bottom, ends.top);
    assert_eq!(ends.top, Some(card("Steppe")));
    sorcery_engine::engine::draw_atlas(&mut state, 0, 1);
    assert_eq!(
        observe_for_policy(&state, owner, &NoopRegistry).known_atlas,
        None
    );
}

struct DrawAfterSeer;

impl ScriptRegistry for DrawAfterSeer {
    fn start_of_turn(&self, source: CardId) -> Option<HookFn> {
        fn draw(state: &mut GameState, ctx: &EffectCtx) {
            draw_spellbook(state, ctx.controller, 1);
        }
        (source == card("Bosk Troll")).then_some(draw)
    }
}

#[test]
fn seer_returns_to_the_next_start_trigger_before_the_turn_draw() {
    let mut state = realm(1);
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, slot) in state.sites.iter_mut().enumerate() {
        *slot = Some(Site::played(card("Valley"), 0, sq as u8));
    }
    summon_token_at(&mut state, "Bosk Troll", 1, 12, Region::Surface).unwrap();
    state.players[1]
        .spellbook
        .extend([card("Bone Spear"), card("Zap!"), card("Research")]);
    let choose = |state: &mut GameState, player, action, trace: &mut Vec<_>| {
        apply_action_with::<true, _>(state, player, action, &DrawAfterSeer, trace).unwrap();
    };
    let mut trace = Vec::new();
    choose(&mut state, 0, Action::EndTurn, &mut trace);
    let seer = state.players[1].avatar_unit_id;
    choose(
        &mut state,
        1,
        Action::OrderStartTrigger { unit_id: seer },
        &mut trace,
    );
    choose(&mut state, 1, PEEK_SPELL, &mut trace);
    assert!(state.players[1].hand.is_empty());
    choose(&mut state, 1, BOTTOM, &mut trace);
    let events: Vec<_> = trace
        .iter()
        .filter(|hit| hit.hook_kind == HookKind::StartOfTurn)
        .map(|hit| hit.card)
        .collect();
    assert_eq!(events, [card("Seer"), card("Bosk Troll")]);
    assert_eq!(state.players[1].hand.as_slice(), &[card("Zap!")]);
    assert_eq!(state.phase, Phase::Start);
    assert!(!state.has_pending_response());
    choose(
        &mut state,
        1,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
        &mut trace,
    );
    assert_eq!(
        state.players[1].hand.as_slice(),
        &[card("Zap!"), card("Bone Spear")]
    );
    assert_eq!(state.players[1].spellbook.as_slice(), &[card("Research")]);
    assert_eq!(state.phase, Phase::Main);
}
