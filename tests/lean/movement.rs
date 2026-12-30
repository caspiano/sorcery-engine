//! Compare the moves the engine offers and accepts with `MovementTrace.lean`.
use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, Keywords, card_by_name};
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{Action, DeckSpec, apply_action_with, create_game_in_format};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use std::collections::BTreeSet;

const REGIONS: [(char, Region); 4] =
    [('s', Region::Surface), ('g', Region::Underground), ('w', Region::Underwater), ('v', Region::Void)];

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn show(loc: Loc) -> String {
    let (letter, _) = REGIONS.iter().find(|(_, region)| *region == loc.region).unwrap();
    format!("{letter}{}", loc.sq)
}

fn parse(text: &str) -> Loc {
    let (_, region) = *REGIONS.iter().find(|(letter, _)| text.starts_with(*letter)).unwrap();
    Loc { sq: text[1..].parse().unwrap(), region }
}

fn realm(squares: &str, abilities: &str, steps: &str, start: Loc, active: u8) -> (GameState, u16) {
    let deck = || DeckSpec { avatar: card("Sorcerer"), atlas: vec![], spellbook: vec![], collection: vec![] };
    let mut state = create_game_in_format([deck(), deck()], 1, active, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for (sq, (slot, kind)) in state.sites.iter_mut().zip(squares.chars()).enumerate() {
        *slot = match kind {
            'L' => Some(Site::played(card("Valley"), active, sq as u8)),
            'W' => Some(Site::played(card("Pond"), active, sq as u8)),
            _ => None,
        };
    }
    let id = if abilities.contains('V') {
        assert_eq!(steps, "1");
        state.players[usize::from(active)].avatar_unit_id
    } else {
        let name = match steps {
            "1" => "Bosk Troll",
            "2" => "Snallygaster",   // Movement +1
            "4" => "Namira Cheetah", // Movement +3
            _ => panic!("no plain minion takes {steps} steps"),
        };
        summon_token_at(&mut state, name, active, 0, Region::Surface).unwrap()
    };
    let slot = state.unit_index(id).unwrap();
    let unit = &mut state.units[slot];
    unit.sq = start.sq;
    unit.region = start.region;
    unit.entered_turn = 1;
    unit.tapped = false;
    for (letter, keyword) in [
        ('A', Keywords::AIRBORNE),
        ('B', Keywords::BURROWING),
        ('S', Keywords::SUBMERGE),
        ('X', Keywords::VOIDWALK),
    ] {
        if abilities.contains(letter) {
            unit.extra_keywords.0 |= keyword;
        }
    }
    (state, id)
}

/// Returns the number of submitted moves, and a report if the results differ.
fn check(registry: &StaticScriptRegistry, line: &str, active: u8) -> (usize, Option<String>) {
    let [squares, abilities, steps, start, expected] = line.split('\t').collect::<Vec<_>>()[..] else {
        panic!("expected five fields: {line}")
    };
    let expected: BTreeSet<_> = expected.split(' ').filter(|text| !text.is_empty()).map(str::to_owned).collect();
    let (state, id) = realm(squares, abilities, steps, parse(start), active);
    // MovementTrace compares positive-length moves. The optional zero-step
    // activation taps the unit without reaching a new destination.
    let mut zero_step = None;
    let offers: Vec<_> = expand_actions_with(&state, active, registry)
        .into_iter()
        .filter_map(|action| match action {
            Action::MoveUnit { unit_id, dest } if unit_id == id => Some(show(dest)),
            Action::MoveByPath { unit_id, path, attack: None } if unit_id == id && path.is_empty() => {
                assert!(zero_step.replace(action).is_none(), "duplicate zero-step activation: {line}");
                None
            }
            Action::MoveByPath { unit_id, .. } if unit_id == id => panic!("unexpected route offer"),
            _ => None,
        })
        .collect();
    let mut standing = state.clone();
    apply_action_with::<false, _>(&mut standing, active, zero_step.expect(line), registry, &mut vec![]).unwrap();
    let unit = &standing.units[standing.unit_index(id).unwrap()];
    assert!(unit.tapped);
    assert_eq!(Loc { sq: unit.sq, region: unit.region }, parse(start));
    let offered: BTreeSet<_> = offers.iter().cloned().collect();
    assert_eq!(offers.len(), offered.len(), "duplicate offers: {line}");
    let mut accepted = BTreeSet::new();
    let mut submitted = 0;
    for (_, region) in REGIONS {
        for sq in 0..20 {
            let dest = Loc { sq, region };
            let mut next = state.clone();
            let action = Action::MoveUnit { unit_id: id, dest };
            submitted += 1;
            if apply_action_with::<false, _>(&mut next, active, action, registry, &mut vec![]).is_ok() {
                accepted.insert(show(dest));
                let unit = &next.units[next.unit_index(id).expect("a legal move is survivable")];
                assert_eq!((unit.sq, unit.region), (sq, region), "stopped elsewhere: {line}");
            }
        }
    }
    let report = (offered != expected || accepted != expected)
        .then(|| format!("seat {active}: {squares} [{abilities}] {steps} from {start}\n  rules    {expected:?}\n  offered  {offered:?}\n  accepted {accepted:?}"));
    (submitted, report)
}

pub fn run(input: &str) {
    let registry = StaticScriptRegistry::build();
    let lines: Vec<_> = input.lines().collect();
    assert!(!lines.is_empty(), "no moves");
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let checked: Vec<_> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|worker| {
                let (lines, registry) = (&lines, &registry);
                scope.spawn(move || {
                    let mine = lines.iter().enumerate().skip(worker).step_by(threads);
                    mine.map(|(i, line)| check(registry, line, (i / 5 % 2) as u8)).collect::<Vec<_>>()
                })
            })
            .collect();
        workers.into_iter().flat_map(|worker| worker.join().unwrap()).collect()
    });
    let wrong: Vec<_> = checked.iter().filter_map(|(_, report)| report.as_ref()).collect();
    for report in wrong.iter().take(12) {
        eprintln!("{report}");
    }
    assert_eq!(wrong.len(), 0, "units with different moves");
    let submitted: usize = checked.iter().map(|(count, _)| count).sum();
    println!("Matched the moves of {} units ({submitted} submitted destinations).", checked.len());
}
