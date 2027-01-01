//! Play the chains of triggers from `LoopTrace.lean`, with every choice that the players have.
use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{summon_token, summon_token_at};
use sorcery_engine::engine::{Action, DeckSpec, apply_action_with, check_state_based_with, create_game_in_format};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};
use std::collections::BTreeSet;
use std::sync::LazyLock;

static CARDS: LazyLock<StaticScriptRegistry> = LazyLock::new(StaticScriptRegistry::build);

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let deck = || DeckSpec { avatar: card("Sorcerer"), atlas: vec![], spellbook: vec![], collection: vec![] };
    let mut state = create_game_in_format([deck(), deck()], 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for sq in 0..20u8 {
        state.sites[usize::from(sq)] = Some(Site::played(card("Spire"), 0, sq));
    }
    for (player, sq) in [(0u8, 2), (1, 17)] {
        let seat = usize::from(player);
        let slot = state.unit_index(state.players[seat].avatar_unit_id).unwrap();
        state.units[slot].sq = sq;
        state.players[seat].spellbook = vec![card("Bosk Troll"); 30].into();
        state.players[seat].atlas = vec![card("Spire"); 30].into();
    }
    state
}

fn minion(state: &mut GameState, name: &str, owner: u8, sq: u8) -> u16 {
    let id = summon_token_at(state, name, owner, sq, Region::Surface).unwrap();
    let slot = state.unit_index(id).unwrap();
    state.units[slot].entered_turn = 1;
    id
}

fn artifact(state: &mut GameState, name: &str, sq: u8) {
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id, card: card(name), owner: 0, controller: 0, sq, region: Region::Surface, carried_by: None, tapped: false, facing: 0,
    });
}

fn settle(state: &mut GameState) {
    check_state_based_with::<false, _>(state, &*CARDS, &mut vec![]);
}

fn offers(state: &GameState) -> Vec<Action> {
    expand_actions_with(state, state.action_player(), &*CARDS)
}

fn act(state: &GameState, action: Action) -> GameState {
    let mut next = state.clone();
    apply_action_with::<false, _>(&mut next, state.action_player(), action, &*CARDS, &mut vec![])
        .unwrap_or_else(|error| panic!("{action:?}: {error}"));
    next
}

fn joined(items: impl IntoIterator<Item = String>) -> String {
    items.into_iter().collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>().join(",")
}

/// Every state in which nobody has anything left to answer.
fn ends(state: GameState, view: &impl Fn(&GameState) -> String, found: &mut BTreeSet<String>) {
    if !state.has_pending_response() {
        found.insert(view(&state));
        return;
    }
    for action in offers(&state) { ends(act(&state, action), view, found); }
}

/// The fewest steps to an end, and how many different moments there are.
fn explore(start: GameState, steps: impl Fn(&GameState) -> Vec<Action>, step: impl Fn(&GameState, Action) -> GameState, key: impl Fn(&GameState) -> String) -> String {
    let mut seen = BTreeSet::from([key(&start)]);
    let (mut frontier, mut fewest, mut depth) = (vec![start], None, 0);
    while !frontier.is_empty() {
        let mut later = vec![];
        for state in &frontier {
            let choices = steps(state);
            if choices.is_empty() { fewest = fewest.or(Some(depth)); }
            for action in choices {
                let next = step(state, action);
                if seen.insert(key(&next)) { later.push(next); }
            }
        }
        frontier = later;
        depth += 1;
    }
    format!("{},{}", fewest.map_or("never".into(), |n: usize| n.to_string()), seen.len())
}

fn first_draw(state: &GameState, view: &impl Fn(&GameState) -> String) -> String {
    let mut found = BTreeSet::new();
    ends(act(state, Action::AvatarDrawSite), view, &mut found);
    joined(found)
}

fn idol(words: &[&str]) -> String {
    let mut state = realm();
    for _ in 0..words[0].parse().unwrap() { artifact(&mut state, "False Idol", 7); }
    for _ in 0..words[1].parse().unwrap() { artifact(&mut state, "Chains of Prometheus", 7); }
    let mut ids = vec![];
    for (owner, kinds) in [(0, words[2]), (1, words[3])] {
        for kind in kinds[1..].chars() {
            let id = minion(&mut state, "Skeleton", owner, if kind.is_ascii_uppercase() { 8 } else { 15 });
            let slot = state.unit_index(id).unwrap();
            state.units[slot].power_mod = i8::from(kind.eq_ignore_ascii_case(&'b'));
            ids.push(id);
        }
    }
    // The Idols compare each minion with how it was after the action before, so there has to be one.
    let unit_id = state.players[0].avatar_unit_id;
    let mut state = act(&state, Action::MoveUnit { unit_id, dest: Loc { sq: 3, region: Region::Surface } });
    let slot = state.unit_index(unit_id).unwrap();
    state.units[slot].tapped = false;
    let held = [0, 1].map(|seat: usize| state.players[seat].hand.len());
    first_draw(&state, &|state| {
        let untapped = |id: &u16| state.unit_index(*id).is_some_and(|slot| !state.units[slot].tapped);
        let left: String = (0..ids.len()).filter(|&i| untapped(&ids[i])).map(|i| i.to_string()).collect();
        let drawn = [0, 1].map(|seat: usize| state.players[seat].hand.len() - held[seat]);
        format!("{} {} {left}", drawn[0], drawn[1])
    })
}

fn queens(words: &[&str]) -> String {
    let mut state = realm();
    let number = |i: usize| words[i].parse::<usize>().unwrap();
    for (owner, sq) in [(0u8, 6), (1, 8)] {
        for _ in 0..number(usize::from(owner)) { minion(&mut state, "Queen of Midland", owner, sq); }
        state.players[usize::from(owner)].hand = vec![card("Spire"); number(2 + usize::from(owner))].into_iter().collect();
    }
    settle(&mut state);
    first_draw(&state, &|state| format!("{} {}", state.players[0].hand.len(), state.players[1].hand.len()))
}

/// The block's four squares in the realm.
const BLOCK: [u8; 4] = [6, 7, 11, 12];

fn cemetery(words: &[&str]) -> String {
    let mut state = realm();
    // Voids lie between the block and the Avatars.
    for (seat, corner) in [(0, 0), (1, 4)] {
        let avatar = state.unit_index(state.players[seat].avatar_unit_id).unwrap();
        state.units[avatar].sq = corner;
    }
    for sq in (0..20).filter(|sq| ![0, 4].contains(sq)) { state.sites[sq] = None; }
    for (kind, sq) in words[0].chars().zip(BLOCK) {
        let name = match kind { 'c' => "Sold-out Cemetery", 'v' => "Spire", _ => continue };
        state.sites[usize::from(sq)] = Some(Site::played(card(name), 0, sq));
    }
    let places: Vec<u8> = words[1].bytes().map(|place| BLOCK[usize::from(place - b'0')]).collect();
    let mut ids: Vec<u16> = places[..2].iter().map(|&sq| minion(&mut state, "Skeleton", 0, sq)).collect();
    // Those two are there already, and this one enters.
    ids.extend(summon_token(&mut state, card("Skeleton"), 0, places[2], Region::Surface));
    settle(&mut state);
    let square = |sq: u8| BLOCK.iter().position(|&at| at == sq).unwrap();
    let steps = |state: &GameState| if state.has_pending_response() { offers(state) } else { vec![] };
    explore(state, steps, act, |state| {
        let places: String = ids.iter().map(|&id| square(state.units[state.unit_index(id).unwrap()].sq).to_string()).collect();
        let pushes = steps(state).into_iter().map(|action| match action {
            Action::ChooseUnitStep { unit_id, dest } => format!("{}{}", ids.iter().position(|&id| id == unit_id).unwrap(), square(dest.sq)),
            other => panic!("{other:?} while an Undead is pushed"),
        });
        format!("{places}:{}", joined(pushes))
    })
}

fn boys(words: &[&str]) -> String {
    let mut state = realm();
    artifact(&mut state, "Mask of Mayhem", 7);
    let boys = minion(&mut state, "Rowdy Boys", 0, 7);
    // He keeps the Boys alive, and has nothing left to do.
    let galahad = minion(&mut state, "Sir Galahad", 0, 8);
    let ids: Vec<u16> = words.iter().map(|word| {
        let id = minion(&mut state, "Skeleton", 1, 7);
        if word.ends_with('i') { state.encase_in_ice(id, 0); }
        let slot = state.unit_index(id).unwrap();
        state.units[slot].power_mod = word.trim_end_matches('i').parse::<i8>().unwrap() - 1;
        // Tapped minions can't defend each other.
        state.units[slot].tapped = true;
        id
    }).collect();
    let slot = state.unit_index(galahad).unwrap();
    state.units[slot].tapped = true;
    settle(&mut state);
    let alive = |state: &GameState| ids.iter().filter(|&&id| state.unit_index(id).is_some()).count();
    let steps = |state: &GameState| {
        let attacks: Vec<_> = offers(state).into_iter().filter(|action| matches!(action, Action::AttackUnit { attacker_id, .. } if *attacker_id == boys)).collect();
        assert_eq!(attacks.len(), alive(state), "the Boys can attack each Undead");
        assert_eq!(offers(state).contains(&Action::EndTurn), attacks.is_empty(), "nothing else while they can");
        attacks
    };
    explore(state, steps, act, |state| {
        let left = ids.iter().zip(words).filter_map(|(&id, word)| {
            let unit = &state.units[state.unit_index(id)?];
            let ice = if word.ends_with('i') { "i" } else { "" };
            Some(format!("{}{ice}", state.unit_defence(unit) - unit.damage))
        });
        left.collect::<Vec<_>>().join(" ")
    })
}

pub fn run(lean: &str) {
    for line in lean.lines() {
        let case = line.split('|').next().unwrap();
        let words: Vec<&str> = case.split(' ').collect();
        let result = match words[0] {
            "idol" => idol(&words[1..]),
            "queens" => queens(&words[1..]),
            "cemetery" => cemetery(&words[1..]),
            "boys" => boys(&words[1..]),
            other => panic!("unknown rule {other}"),
        };
        assert_eq!(line, format!("{case}|{result}"), "Lean on the left, the engine on the right");
    }
    assert!(!lean.is_empty(), "no cases");
}
