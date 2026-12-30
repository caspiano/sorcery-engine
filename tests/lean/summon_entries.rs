//! Run the entry queue on the boards from `SummonEntriesTrace.lean`.
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{
    HookFn, ScriptRegistry, SiteMovementHook, deal_damage_to_unit_id, summon_token_at,
};
use sorcery_engine::engine::{Action, DeckSpec, apply_action_with, create_game_in_format, draw_spellbook};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use std::cell::RefCell;

/// The militia's sites, in entry order, around an enemy site at 7.
const SITES: [u8; 3] = [2, 6, 8];
/// Two Root Spiders wait here for each entrant's child choice.
const SPIDERS: [u8; 3] = [0, 4, 16];
const REACTS: &str = "Valley";
const QUIET: &str = "Spire";

thread_local! {
    static PLAN: RefCell<Vec<u8>> = const { RefCell::new(vec![]) };
    static LOG: RefCell<String> = const { RefCell::new(String::new()) };
}

fn perform(state: &mut GameState, kind: char, sq: u8, player: u8) {
    let id = SITES.iter().position(|&site| site == sq).unwrap();
    LOG.with_borrow_mut(|log| log.push_str(&format!("{kind}{id}")));
    let victims = |state: &GameState, name: &str, sq: u8| -> Vec<u16> {
        let here = state.units.iter().filter(|unit| unit.card.def().name == name && unit.sq == sq);
        here.map(|unit| unit.id).collect()
    };
    let dying = match PLAN.with_borrow(|plan| plan[id].to_ascii_lowercase()) {
        b'c' => victims(state, "Root Spider", SPIDERS[id]),
        b'x' => return draw_spellbook(state, player, 1),
        digit @ b'0'..=b'2' => victims(state, "Foot Soldier", SITES[usize::from(digit - b'0')]),
        _ => return,
    };
    for id in dying {
        deal_damage_to_unit_id(state, id, 20);
    }
}

struct Probe {
    genesis: bool,
}

impl ScriptRegistry for Probe {
    fn genesis(&self, card: CardId) -> Option<HookFn> {
        (self.genesis && card.def().name == "Foot Soldier")
            .then_some(|state, ctx| perform(state, 'G', ctx.sq, ctx.controller))
    }

    fn deathrite(&self, card: CardId) -> Option<HookFn> {
        (card.def().name == "Root Spider").then_some(|_, _| {})
    }

    fn site_movement(&self, card: CardId) -> Option<SiteMovementHook> {
        (card.def().name == REACTS).then_some(|state, site, _, _, _, _| perform(state, 'S', site.sq, site.controller))
    }
}

fn enter(spec: &str, active: u8) -> String {
    let card = |name| card_by_name(name).unwrap();
    let deck = || DeckSpec { avatar: card("Sorcerer"), atlas: vec![], spellbook: vec![], collection: vec![] };
    let mut state = create_game_in_format([deck(), deck()], 1, active, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    state.sites.fill(None);
    let plan = spec.as_bytes().to_vec();
    for (&act, sq) in plan.iter().zip(SITES) {
        let site = if act.is_ascii_uppercase() { REACTS } else { QUIET };
        state.sites[usize::from(sq)] = Some(Site::played(card(site), active, sq));
    }
    state.sites[7] = Some(Site::played(card(QUIET), 1 - active, 7));
    // These border no enemy site. They supply the threshold and hold the spiders.
    for sq in [0, 4, 15, 16, 18] {
        state.sites[sq] = Some(Site::played(card("Valley"), active, sq as u8));
    }
    for (player, sq) in [(active, 15), (1 - active, 18)] {
        let slot = state.unit_index(state.players[usize::from(player)].avatar_unit_id).unwrap();
        state.units[slot].sq = sq;
    }
    for sq in SPIDERS {
        for _ in 0..2 {
            summon_token_at(&mut state, "Root Spider", 1 - active, sq, Region::Surface).unwrap();
        }
    }
    let registry = Probe { genesis: plan[0] == b'.' || plan[0].is_ascii_digit() || plan[0].is_ascii_lowercase() };
    PLAN.set(plan);
    LOG.with_borrow_mut(String::clear);
    state.players[usize::from(active)].hand = vec![card("Border Militia")];
    state.gain_mana(active, 5);
    let cast = expand_actions_with(&state, active, &registry)
        .into_iter()
        .find(|action| matches!(action, Action::CastMagic { .. }))
        .expect("Border Militia can be cast");
    apply_action_with::<false, _>(&mut state, active, cast, &registry, &mut vec![]).unwrap();
    while state.has_pending_response() {
        let player = state.action_player();
        let offers = expand_actions_with(&state, player, &registry);
        if matches!(offers.first(), Some(Action::OrderGenesis { .. })) {
            // The sequential Lean trace fixes one declaration order. Exercise
            // that order here. EntryWindowTrace explores the other choices.
            assert_eq!(player, active);
            assert!(offers.len() >= 2);
            let next = offers.into_iter().min_by_key(|action| {
                let Action::OrderGenesis { unit_id } = *action else { panic!("{action:?}") };
                state.units[state.unit_index(unit_id).unwrap()].sq
            }).unwrap();
            apply_action_with::<false, _>(&mut state, active, next, &registry, &mut vec![]).unwrap();
            continue;
        }
        assert_eq!(player, 1 - active, "the spiders' controller orders their Deathrites");
        assert!(matches!(offers[..], [Action::OrderDeathrite { .. }, Action::OrderDeathrite { .. }]), "{offers:?}");
        // The wrong player cannot return from the child.
        let before = (LOG.with_borrow(String::clone), format!("{state:?}"));
        assert!(apply_action_with::<false, _>(&mut state, active, offers[0], &registry, &mut vec![]).is_err());
        assert_eq!((LOG.with_borrow(String::clone), format!("{state:?}")), before);
        LOG.with_borrow_mut(|log| log.push('W'));
        apply_action_with::<false, _>(&mut state, player, offers[0], &registry, &mut vec![]).unwrap();
    }
    if state.phase == Phase::Over {
        LOG.with_borrow_mut(|log| log.push('X'));
    }
    assert_eq!(state.players[usize::from(active)].cemetery.as_slice(), [card("Border Militia")]);
    LOG.with_borrow(String::clone)
}

pub fn run(input: &str) {
    let (mut boards, mut wrong) = (0, 0);
    for line in input.lines() {
        let (spec, expected) = line.split_once('\t').expect("a board and its events");
        boards += 1;
        for active in 0..2 {
            let actual = enter(spec, active);
            if actual != expected {
                wrong += 1;
                if wrong <= 12 {
                    eprintln!("{line} (player {active} active)\n  engine {actual}");
                }
            }
        }
    }
    assert!(boards > 0, "no boards");
    assert_eq!(wrong, 0, "entry queues that differ");
    println!("Matched {boards} entry queues from both seats.");
}
