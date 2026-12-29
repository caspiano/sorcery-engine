//! Find the least mana that pays for each cast and compare it with `CostTrace.lean`.
use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{Action, Activation, CostChoice, DeckSpec, apply_action_with, create_game_in_format};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};
use std::collections::BTreeMap;

const CASTER: u8 = 12;
const FAR: u8 = 19;
const COURT: u8 = 17;
const PLACES: [u8; 4] = [3, 1, 8, 6];
const SPECIAL: [(u8, &str); 6] = [
    (0, "Dragonlord's Lair"),
    (4, "Camelot"),
    (10, "Hamlet"),
    (14, "Town"),
    (15, "Major City"),
    (12, "Tournament Grounds"),
];
/// More than any price in the comparison.
const PLENTY: u8 = 16;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn act(state: &mut GameState, registry: &StaticScriptRegistry, action: Action) {
    let player = state.active_player;
    assert!(expand_actions_with(state, player, registry).contains(&action), "missing {action:?}");
    apply_action_with::<false, _>(state, player, action, registry, &mut vec![]).unwrap();
}

fn put(state: &mut GameState, name: &str, owner: u8, sq: u8, carried_by: Option<u16>) -> u16 {
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card(name),
        owner,
        controller: owner,
        sq,
        region: Region::Surface,
        carried_by,
        tapped: false,
        facing: 0,
    });
    id
}

struct Setup<'a> {
    spell: &'a str,
    sites: Vec<(u8, &'a str)>,
    bells: usize,
    far: usize,
    court: bool,
    mix: Option<&'a str>,
    stone: bool,
}

fn realm(registry: &StaticScriptRegistry, setup: &Setup, active: u8) -> GameState {
    let deck = || DeckSpec { avatar: card("Sorcerer"), atlas: vec![], spellbook: vec![], collection: vec![] };
    let mut state = create_game_in_format([deck(), deck()], 1, active, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    state.sites.fill(None);
    for &(sq, name) in &setup.sites {
        state.sites[usize::from(sq)] = Some(Site::played(card(name), active, sq));
    }
    if setup.court {
        state.sites[usize::from(COURT)] = Some(Site::played(card("Court of Equity"), 1 - active, COURT));
    }
    let caster = state.players[usize::from(active)].avatar_unit_id;
    for (id, sq) in [(caster, CASTER), (state.players[usize::from(1 - active)].avatar_unit_id, FAR)] {
        let slot = state.unit_index(id).unwrap();
        state.units[slot].sq = sq;
    }
    for _ in 0..setup.bells {
        put(&mut state, "Maddening Bells", 1 - active, CASTER, None);
    }
    for _ in 0..setup.far {
        put(&mut state, "Maddening Bells", 1 - active, FAR, None);
    }
    if setup.stone {
        put(&mut state, "Philosopher's Stone", active, CASTER, Some(caster));
    }
    if let Some(name) = setup.mix {
        let source_id = put(&mut state, name, active, CASTER, Some(caster));
        act(&mut state, registry, Action::ActivateAbility { source_id, ability: Activation::Printed { slot: 0, target_sq: None, target_unit: None } });
    }
    state.players[usize::from(active)].hand = vec![card(setup.spell)];
    let left = state.available_mana(active);
    assert!(state.pay_mana(active, left as u8));
    state
}

fn with_mana(state: &GameState, mana: u8) -> GameState {
    let mut state = state.clone();
    let player = state.active_player;
    state.gain_mana(player, mana);
    assert_eq!(state.available_mana(player), u16::from(mana));
    state
}

/// The least mana at which each site is offered. Paying it must leave nothing.
fn minion_prices(registry: &StaticScriptRegistry, state: &GameState) -> BTreeMap<u8, u16> {
    let mut prices = BTreeMap::new();
    for mana in 0..=PLENTY {
        let state = with_mana(state, mana);
        let player = state.active_player;
        let mut now = vec![];
        for action in expand_actions_with(&state, player, registry) {
            if let Action::CastMinion { sq, .. } = action {
                now.push(sq);
                if prices.contains_key(&sq) {
                    continue;
                }
                let mut paid = state.clone();
                apply_action_with::<false, _>(&mut paid, player, action, registry, &mut vec![]).unwrap();
                assert!(paid.players[usize::from(player)].hand.is_empty(), "the spell was not cast");
                assert_eq!(paid.available_mana(player), 0, "{action:?} charged less than it asked for");
                prices.insert(sq, u16::from(mana));
            }
        }
        assert!(prices.keys().all(|sq| now.contains(sq)), "more mana removed an offer");
    }
    prices
}

/// The least mana that buys the spell and every extra target, and what it charges.
fn chain_price(registry: &StaticScriptRegistry, state: &GameState, extra: usize) -> Option<(u8, u16)> {
    let mut state = state.clone();
    let player = state.active_player;
    let row: Vec<_> = [7, 2, 1]
        .map(|sq| summon_token_at(&mut state, "Amazon Warriors", 1 - player, sq, Region::Surface).unwrap())
        .into();
    'mana: for mana in 0..=PLENTY {
        let mut state = with_mana(&state, mana);
        let caster_id = state.players[usize::from(player)].avatar_unit_id;
        let mut action = Action::CastMagic { hand_idx: 0, caster_id, target_sq: Some(7), target_unit: Some(row[0]) };
        for next in 0..=extra {
            if !expand_actions_with(&state, player, registry).contains(&action) {
                continue 'mana;
            }
            apply_action_with::<false, _>(&mut state, player, action, registry, &mut vec![]).unwrap();
            if next < extra {
                action = Action::ChooseUnit { unit_id: row[next + 1] };
            }
        }
        if state.has_pending_response() {
            act(&mut state, registry, Action::ChooseCost { choice: CostChoice::Finish });
        }
        let hits = row.iter().filter(|&&id| state.units[state.unit_index(id).unwrap()].damage == 2).count();
        assert_eq!(hits, extra + 1, "wrong number of targets");
        return Some((mana, u16::from(mana) - state.available_mana(player)));
    }
    None
}

pub fn run(input: &str) {
    let registry = StaticScriptRegistry::build();
    let (mut boards, mut prices, mut wrong) = (0, 0, 0);
    for line in input.lines() {
        let [kind, spell, supply, bells, flags, expected] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("expected six fields: {line}")
        };
        let (bells, far) = bells.split_once(' ').unwrap();
        let supply: Vec<_> = supply.split(' ').filter(|name| !name.is_empty()).collect();
        let chain = kind == "chain";
        let mut sites: Vec<_> = PLACES.into_iter().zip(supply).collect();
        if chain {
            sites.extend([12, 7, 2, 1, 0].map(|sq| (sq, "Spire")));
        } else {
            sites.extend(SPECIAL);
        }
        let setup = Setup {
            spell,
            sites,
            bells: bells.parse().unwrap(),
            far: far.parse().unwrap(),
            court: flags.contains('C'),
            mix: flags.contains('M').then_some(if chain { "Mix Aer" } else { "Mix Terra" }),
            stone: flags.contains('P'),
        };
        let expected: BTreeMap<u8, u16> = expected
            .split(' ')
            .filter_map(|entry| entry.split_once(':'))
            .map(|(place, price)| (place.parse().unwrap(), price.parse().unwrap()))
            .collect();
        let state = realm(&registry, &setup, (boards % 2) as u8);
        let actual = if chain {
            let extra = *expected.keys().next().unwrap();
            chain_price(&registry, &state, extra.into())
                .into_iter()
                .map(|(mana, charged)| {
                    assert_eq!(u16::from(mana), charged, "charged less than the least mana that worked");
                    (extra, charged)
                })
                .collect()
        } else {
            minion_prices(&registry, &state)
        };
        boards += 1;
        prices += expected.len();
        if actual != expected {
            wrong += 1;
            if wrong <= 12 {
                eprintln!("{line}\n  rules  {expected:?}\n  engine {actual:?}");
            }
        }
    }
    assert!(boards > 0, "no boards");
    assert_eq!(wrong, 0, "boards with different prices");
    println!("Matched {prices} prices on {boards} boards.");
}
