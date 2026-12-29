//! Run one death wave on real minions and compare it with `DeathReplacementTrace.lean`.
use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{kill_unit_id, sacrifice_minion, summon_token_at};
use sorcery_engine::engine::{DeckSpec, check_state_based_with, create_game_in_format};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};

const HERE: u8 = 7;
const CAT_LIVES: u8 = 8;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

struct Spec<'a> {
    name: &'a str,
    owner: u8,
    flags: &'a str,
}

fn realm(active: u8, wave: &[Spec]) -> (GameState, Vec<u16>) {
    let deck = || DeckSpec { avatar: card("Sorcerer"), atlas: vec![], spellbook: vec![], collection: vec![] };
    let mut state = create_game_in_format([deck(), deck()], 1, active, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Valley"), 0, sq as u8));
    }
    let ids: Vec<_> = wave
        .iter()
        .map(|spec| {
            let owner = spec.owner ^ active;
            let id = summon_token_at(&mut state, spec.name, owner, HERE, Region::Surface).unwrap();
            for _ in 0..spec.flags.matches('A').count() {
                let artifact = state.alloc_id();
                state.artifacts.push(Artifact {
                    id: artifact,
                    card: card("Gilded Aegis"),
                    owner,
                    controller: owner,
                    sq: HERE,
                    region: Region::Surface,
                    carried_by: Some(id),
                    tapped: false,
                    facing: 0,
                });
            }
            id
        })
        .collect();
    for (spec, &id) in wave.iter().zip(&ids) {
        let slot = state.unit_index(id).unwrap();
        state.units[slot].ward = spec.flags.contains('W');
        if spec.flags.contains('D') {
            state.units[slot].damage = state.unit_defence(&state.units[slot]);
        }
        if spec.flags.contains('K') {
            kill_unit_id(&mut state, id);
        }
        if spec.flags.contains('S') {
            sacrifice_minion(&mut state, id);
        }
    }
    (state, ids)
}

/// Cards of the same name are interchangeable once they have left the realm.
fn fates(state: &GameState, active: u8, wave: &[Spec], ids: &[u16]) -> Vec<String> {
    let mut hands = [0, 1].map(|seat: u8| state.players[usize::from(seat ^ active)].hand.to_vec());
    let mut graves = [0, 1].map(|seat: u8| state.players[usize::from(seat ^ active)].cemetery.to_vec());
    let mut take = |spec: &Spec| {
        for (zone, piles) in [("hand", &mut hands), ("cemetery", &mut graves)] {
            let pile = &mut piles[usize::from(spec.owner)];
            if let Some(i) = pile.iter().position(|&c| c == card(spec.name)) {
                pile.swap_remove(i);
                return zone.to_owned();
            }
        }
        "lost".to_owned()
    };
    wave.iter()
        .zip(ids)
        .map(|(spec, &id)| {
            let Some(slot) = state.unit_index(id) else { return take(spec) };
            let unit = &state.units[slot];
            assert_eq!(unit.damage, 0, "a saved minion is fully healed");
            let ward = if unit.ward { "W" } else { "" };
            let aegis = state.artifacts.iter().filter(|a| a.carried_by == Some(id)).count();
            let lives = if spec.name == "Black Cat" { CAT_LIVES - unit.lives_spent() } else { 0 };
            format!("stays{ward}{}{lives}", "A".repeat(aegis))
        })
        .collect()
}

pub fn run(input: &str) {
    let registry = StaticScriptRegistry::build();
    let (mut waves, mut wrong) = (0, 0);
    for line in input.lines() {
        let (names, expected) = line.split_once('\t').expect("wave and fates");
        let wave: Vec<_> = names
            .split(", ")
            .map(|spec| {
                let [name, owner, flags] = spec.split('/').collect::<Vec<_>>()[..] else { panic!("{spec}") };
                Spec { name, owner: owner.parse().unwrap(), flags }
            })
            .collect();
        for active in [0, 1] {
            let (mut state, ids) = realm(active, &wave);
            check_state_based_with::<false, _>(&mut state, &registry, &mut vec![]);
            assert!(!state.has_pending_response(), "unexpected decision for {names}");
            let actual = fates(&state, active, &wave, &ids).join(", ");
            waves += 1;
            if actual != expected {
                wrong += 1;
                if wrong <= 12 {
                    eprintln!("seat {active}: {names}\n  rules  {expected}\n  engine {actual}");
                }
            }
        }
    }
    assert!(waves > 0, "no waves");
    assert_eq!(wrong, 0, "waves with different fates");
    println!("Matched every fate in {waves} death waves.");
}
