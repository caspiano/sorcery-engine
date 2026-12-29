//! Let minions enter together and compare every order of events with `EntryWindowTrace.lean`.
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{HookFn, ScriptRegistry, SiteMovementHook, deal_damage_to_unit_id};
use sorcery_engine::engine::{Action, DeckSpec, Placement, apply_action_with, create_game_in_format};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site, Unit};
use std::cell::RefCell;
use std::collections::BTreeSet;

const ENTRANTS: [&str; 3] = ["Bosk Troll", "Brown Bears", "Foot Soldier"];
const REACTS: &str = "Valley";
const QUIET: &str = "Spire";

#[derive(Clone, Copy)]
struct Entrant {
    controller: u8,
    sq: u8,
    kills: Option<usize>,
}

thread_local! {
    static PLAN: RefCell<Vec<Entrant>> = const { RefCell::new(vec![]) };
    static LOG: RefCell<String> = const { RefCell::new(String::new()) };
}

fn entrant(controller: u8, sq: u8) -> usize {
    PLAN.with_borrow(|plan| plan.iter().position(|e| (e.controller, e.sq) == (controller, sq)).unwrap())
}

fn log(kind: char, controller: u8, sq: u8) {
    LOG.with_borrow_mut(|log| log.push_str(&format!("{kind}{}", entrant(controller, sq))));
}

fn is_entrant(unit: &Unit) -> bool {
    ENTRANTS.contains(&unit.card.def().name)
}

/// Logs each trigger as it resolves.
struct Probe {
    genesis: Vec<&'static str>,
    boneyard_reacts: bool,
}

impl ScriptRegistry for Probe {
    fn genesis(&self, card: CardId) -> Option<HookFn> {
        self.genesis.contains(&card.def().name).then_some(|state, ctx| {
            log('G', ctx.controller, ctx.sq);
            let source = entrant(ctx.controller, ctx.sq);
            let victim = PLAN.with_borrow(|plan| plan[source].kills.map(|id| plan[id]));
            let id = victim.and_then(|victim| {
                let found = state.units.iter().find(|unit| {
                    is_entrant(unit) && (unit.controller, unit.sq) == (victim.controller, victim.sq)
                });
                found.map(|unit| unit.id)
            });
            if let Some(id) = id {
                deal_damage_to_unit_id(state, id, 20);
            }
        })
    }

    fn deathrite(&self, card: CardId) -> Option<HookFn> {
        ENTRANTS.contains(&card.def().name).then_some(|_, ctx| log('D', ctx.controller, ctx.sq))
    }

    fn site_movement(&self, card: CardId) -> Option<SiteMovementHook> {
        let name = card.def().name;
        (name == REACTS || name == "Boneyard" && self.boneyard_reacts).then_some(|state, _, id, _, _, _| {
            let unit = &state.units[state.unit_index(id).unwrap()];
            log('S', unit.controller, unit.sq);
        })
    }
}

fn explore(state: GameState, registry: &Probe, before: String, results: &mut BTreeSet<String>) {
    if !state.has_pending_response() {
        results.insert(before);
        return;
    }
    let player = state.action_player();
    let offers = expand_actions_with(&state, player, registry);
    let summon = Action::ChoosePlacement {
        placement: Some(Placement::Cemetery { index: 0, region: Region::Surface }),
    };
    let offers = if offers.contains(&summon) { vec![summon] } else { offers };
    for action in offers {
        let ordering = matches!(action, Action::OrderGenesis { .. } | Action::OrderSummonSite { .. });
        assert!(ordering || action == summon, "unexpected {action:?}");
        let mut next = state.clone();
        LOG.with_borrow_mut(String::clear);
        apply_action_with::<false, _>(&mut next, player, action, registry, &mut vec![]).unwrap();
        let log = LOG.with_borrow(|log| format!("{before}{log}"));
        explore(next, registry, log, results);
    }
}

fn enter(spell: &'static str, specs: &[&str], active: u8) -> BTreeSet<String> {
    let card = |name| card_by_name(name).unwrap();
    let deck = || DeckSpec { avatar: card("Sorcerer"), atlas: vec![], spellbook: vec![], collection: vec![] };
    let mut state = create_game_in_format([deck(), deck()], 1, active, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    state.sites.fill(None);
    let seat = |player: u8| if player == 0 { active } else { 1 - active };
    let boneyard = spell == "Boneyard";
    // Boneyard is played at 7. The militia's sites surround an enemy site there.
    let squares = if boneyard { [7; 3] } else { [6, 8, 2] };
    let plan: Vec<_> = specs
        .iter()
        .zip(squares)
        .map(|(spec, sq)| Entrant {
            controller: seat(spec.as_bytes()[0] - b'0'),
            sq,
            kills: spec[1..2].parse().ok(),
        })
        .collect();
    let mut registry = Probe { genesis: vec![], boneyard_reacts: boneyard && specs[0].ends_with('S') };
    for (spec, entrant) in specs.iter().zip(&plan) {
        let name = match (boneyard, entrant.controller == active) {
            (false, _) => ENTRANTS[2],
            (true, true) => ENTRANTS[0],
            (true, false) => ENTRANTS[1],
        };
        if &spec[1..2] != "-" {
            registry.genesis.push(name);
        }
        if boneyard {
            state.players[usize::from(entrant.controller)].cemetery.push(card(name));
        } else {
            let site = if spec.ends_with('S') { REACTS } else { QUIET };
            state.sites[usize::from(entrant.sq)] = Some(Site::played(card(site), active, entrant.sq));
        }
    }
    PLAN.set(plan);
    for (player, sq) in [(active, 12), (1 - active, 19)] {
        let slot = state.unit_index(state.players[usize::from(player)].avatar_unit_id).unwrap();
        state.units[slot].sq = sq;
    }
    state.sites[12] = Some(Site::played(card(QUIET), if boneyard { active } else { 1 - active }, 12));
    state.players[usize::from(active)].hand = vec![card(spell)];
    let action = if boneyard {
        Action::AvatarPlaySite { hand_idx: 0, sq: 7 }
    } else {
        state.sites[7] = Some(Site::played(card(QUIET), 1 - active, 7));
        state.sites[12] = None;
        // Sites that border no enemy site supply the threshold.
        for sq in [0, 4, 15, 16, 18] {
            state.sites[sq] = Some(Site::played(card("Valley"), active, sq as u8));
        }
        state.gain_mana(active, 5);
        expand_actions_with(&state, active, &registry)
            .into_iter()
            .find(|action| matches!(action, Action::CastMagic { .. }))
            .expect("Border Militia can be cast")
    };
    LOG.with_borrow_mut(String::clear);
    apply_action_with::<false, _>(&mut state, active, action, &registry, &mut vec![]).unwrap();
    let log = LOG.with_borrow(String::clone);
    let mut results = BTreeSet::new();
    explore(state, &registry, log, &mut results);
    results
}

/// With no reacting site the engine resolves one player's Genesis abilities in
/// the order their minions entered, without asking. No printed card can bring in
/// two whose order matters except Golden Dawn, which does ask.
fn unasked(spell: &str, specs: &[&str], expected: &BTreeSet<String>) -> bool {
    spell == "Border Militia" && expected.len() > 1 && !specs.iter().any(|spec| spec.ends_with('S'))
}

pub fn run(input: &str) {
    let (mut boards, mut orders, mut differences, mut wrong) = (0, 0, 0, 0);
    for line in input.lines() {
        let [spell, specs, expected] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("expected three fields: {line}")
        };
        let spell = if spell == "Boneyard" { "Boneyard" } else { "Border Militia" };
        let specs: Vec<_> = specs.split(' ').collect();
        let expected: BTreeSet<_> = expected.split('|').map(str::to_owned).collect();
        boards += 1;
        let known = unasked(spell, &specs, &expected);
        differences += usize::from(known);
        orders += if known { 1 } else { expected.len() };
        for active in 0..2 {
            let actual = enter(spell, &specs, active);
            if known {
                assert_ne!(actual, expected, "fixed: remove this known difference\n{line}");
                assert!(actual.len() == 1 && actual.is_subset(&expected), "a known difference changed\n{line}");
            } else if actual != expected {
                wrong += 1;
                if wrong <= 12 {
                    eprintln!("{line} (player {active} active)\n  engine {actual:?}");
                }
            }
        }
    }
    assert!(boards > 0, "no boards");
    assert_eq!(wrong, 0, "entries with different events");
    println!("Matched {orders} orders of events for {boards} groups of entrants ({differences} known differences).");
}
