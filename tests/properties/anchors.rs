//! An oversized unit is stored at one of its corners, and no rule may depend on which one.
//!
//! Turning the realm round moves that corner to the opposite one. A Mountain Giant with a part over
//! a void is the hard case, because the stored corner then has another region than the others. Put
//! every card next to one, try everything that the card allows, and do the same with the realm
//! turned round. Both must have the same results.
use crate::table::{Piece, Scenario, act, offers, piece, seen_by, settle};
use sorcery_engine::cards::{CardId, CardType, Keywords};
use sorcery_engine::engine::Action;
use sorcery_engine::grid::{Region, bit};
use sorcery_engine::state::{GameState, Phase};
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// The giant covers 6, 7, 11 and 12.
const GIANT: u8 = 6;
/// A void beside the giant, where a site can be played.
const SPARE: u8 = 8;

#[derive(Clone, Copy, Debug)]
struct Setting {
    below: bool,
    water: bool,
    void: u8,
    /// The giant is tapped, casts spells and carries an artifact in another corner.
    busy: bool,
}

#[derive(Clone, Copy, Debug)]
enum Place {
    Realm(u8),
    Hand,
    Avatar(u8),
}

fn board(card: Option<(CardId, u8, Place)>, set: Setting) -> [GameState; 2] {
    let ground = if set.water { "Stream" } else { "Wasteland" };
    let mut pieces: Vec<_> = [6, 7, 11, 12].into_iter().filter(|&sq| sq != set.void).map(|sq| piece(ground, 0, sq)).collect();
    pieces.push(piece("Mountain Giant", 0, GIANT));
    if set.busy { pieces.push(piece("Ruby Core", 0, 11)); }
    let mut game = Scenario::plain(pieces);
    if let Some((card, owner, place)) = card {
        match place {
            Place::Realm(sq) => game.pieces.push(Piece { card, owner, sq, ..piece("Bosk Troll", 0, 0) }),
            Place::Hand => game.hands[usize::from(owner)].push(card),
            Place::Avatar(_) => game.avatars[usize::from(owner)] = card,
        }
        game.active = owner;
    }
    let mine = game.build();
    let theirs = game.mirrored(&mine);
    let mut turned = false;
    [mine, theirs].map(|mut state| {
        // Nothing can be summoned over a void without Voidwalk, so dig the hole under the giant.
        let turned_board = std::mem::replace(&mut turned, true);
        let holes = [set.void, SPARE].map(|sq| if turned_board { 19 - sq } else { sq });
        for hole in holes { state.sites[usize::from(hole)] = None; }
        if let Some((_, owner, Place::Avatar(sq))) = card {
            let (seat, sq) = if turned_board { (1 - owner, 19 - sq) } else { (owner, sq) };
            let slot = state.unit_index(state.players[usize::from(seat)].avatar_unit_id).unwrap();
            state.units[slot].sq = sq;
        }
        let water = state.terrain_masks().water;
        let giant = state.units.iter().find(|unit| unit.card.def().name == "Mountain Giant").unwrap().id;
        for item in state.artifacts.iter_mut().filter(|item| set.busy && item.sq == if turned_board { 8 } else { 11 }) {
            item.carried_by = Some(giant);
            if set.below { item.region = if water & bit(item.sq) != 0 { Region::Underwater } else { Region::Underground }; }
        }
        for unit in state.units.iter_mut() {
            if unit.card.def().name == "Mountain Giant" {
                unit.extra_keywords.0 |= Keywords::BURROWING | Keywords::SUBMERGE | Keywords::VOIDWALK;
                unit.damage = 2;
                if set.busy { unit.tapped = true; unit.extra_keywords.0 |= Keywords::SPELLCASTER; }
                if set.below {
                    unit.region = if water & bit(unit.sq) != 0 { Region::Underwater } else { Region::Underground };
                    continue;
                }
            }
            if holes.contains(&unit.sq) { unit.region = Region::Void; }
        }
        for item in state.artifacts.iter_mut().filter(|item| holes.contains(&item.sq)) { item.region = Region::Void; }
        settle(&mut state);
        state
    })
}

fn sees(state: &GameState, player: u8) -> String {
    let mut out = seen_by(state, player);
    for aura in &state.auras {
        let mask = if player == 0 { aura.sq_mask } else { aura.sq_mask.reverse_bits() >> 12 };
        out.push(format!("{} {} over {mask:x}", aura.card.def().name, if aura.controller == player { "mine" } else { "theirs" }));
    }
    out.join("\n")
}

/// Everything that can come of `actions`, as `player` sees it, and the choices that lead to it.
fn results(state: &GameState, actions: Vec<Action>, player: u8, depth: usize, path: &str, found: &mut Vec<(String, String)>) {
    // The two boards list their choices in different orders, so take all of them or none.
    if actions.len() > 150 { return found.push((format!("{} choices", actions.len()), path.into())); }
    for action in actions {
        let path = format!("{path} {action:?}");
        let mut next = state.clone();
        if act(&mut next, action).is_err() { continue; }
        // A random choice by position differs between the two boards.
        if next.seed != state.seed { found.push(("random".into(), path)); continue; }
        found.push((sees(&next, player), path.clone()));
        if depth > 0 && next.phase != Phase::Over && next.has_pending_response() {
            let more = offers(&next, next.action_player());
            results(&next, more, player, depth - 1, &path, found);
        }
    }
}

fn differences(card: CardId, owner: u8, place: Place, set: Setting) -> Option<String> {
    let boards = board(Some((card, owner, place)), set);
    let mut all = [vec![], vec![]];
    for seat in 0..2u8 {
        let state = &boards[usize::from(seat)];
        let found = &mut all[usize::from(seat)];
        found.push((sees(state, seat), String::new()));
        if state.phase == Phase::Over { continue; }
        results(state, offers(state, state.action_player()), seat, 2, "", found);
    }
    let [mine, theirs] = &mut all;
    if mine[0].0 != theirs[0].0 { return Some(format!("at once{}", diff(&mine[0], &theirs[0]))); }
    mine.sort_unstable();
    theirs.sort_unstable();
    if mine.iter().map(|(text, _)| text).eq(theirs.iter().map(|(text, _)| text)) { return None; }
    let only = |x: &Vec<(String, String)>, y: &Vec<(String, String)>| {
        let mut rest = y.clone();
        x.iter().filter(|(line, _)| rest.iter().position(|(other, _)| other == line).map(|i| rest.swap_remove(i)).is_none()).cloned().collect::<Vec<_>>()
    };
    let (a, b) = (only(mine, theirs), only(theirs, mine));
    let near = |x: &(String, String), pool: &[(String, String)]| pool.iter().min_by_key(|y| {
        let lines: BTreeSet<_> = x.0.lines().collect();
        y.0.lines().filter(|line| !lines.contains(line)).count()
    }).cloned().unwrap_or_default();
    let (x, y) = if let Some(x) = a.first() { (x.clone(), near(x, if b.is_empty() { theirs } else { &b })) } else { (near(&b[0], mine), b[0].clone()) };
    Some(format!("{} and {} results of {} and {}{}", a.len(), b.len(), mine.len(), theirs.len(), diff(&x, &y)))
}

fn diff(x: &(String, String), y: &(String, String)) -> String {
    let only = |x: &str, y: &str| {
        let have: BTreeSet<_> = y.lines().collect();
        x.lines().filter(|line| !have.contains(line)).take(5).map(|line| format!("\n        {line}")).collect::<String>()
    };
    format!("\n      as it is:{}{}\n      turned:{}{}", x.1, only(&x.0, &y.0), y.1, only(&y.0, &x.0))
}

/// These differ for another reason than the stored corner.
const EXCEPT: [&str; 3] = [
    // The site stands in as the hidden one until the opponent picks it, and that is the first in board order.
    "Buried Treasure", "Sunken Treasure",
    // `Scenario::mirrored` doesn't turn the way it faces.
    "Sentinel Trap",
];

/// These boards show a difference for 43 of the 46 cards that once judged a giant by its stored corner,
/// and the first one alone for 35. A debug build takes minutes for each, so it plays only that one.
/// Run all four with `cargo test --release --test properties no_card_can_tell`.
/// The other three cards are Swap, Tide Naiads and Granary Rats. `codex_movement/straddling.rs` has tests
/// for the first two, and Granary Rats change the ground in the same way as Tide Naiads.
const SETTINGS: [Setting; 4] = [
    Setting { below: false, water: true, void: 6, busy: true },
    Setting { below: false, water: false, void: 6, busy: false },
    Setting { below: true, water: false, void: 6, busy: false },
    Setting { below: false, water: false, void: 8, busy: true },
];

fn places(card: CardId) -> Vec<Place> {
    match card.def().card_type {
        CardType::Avatar => [2, 7, 8].map(Place::Avatar).into(),
        CardType::Magic | CardType::Aura => vec![Place::Hand],
        // Two squares under the giant, and two beside it.
        _ => [7, 12, 5, 10].map(Place::Realm).into_iter().chain([Place::Hand]).collect(),
    }
}

#[test]
fn no_card_can_tell_which_corner_a_giant_is_stored_at() {
    let cards: Vec<CardId> = (0..).map_while(|index: usize| CardId::try_from(index).ok())
        .filter(|card| !EXCEPT.contains(&card.def().name)).collect();
    let settings = if cfg!(debug_assertions) { &SETTINGS[..1] } else { &SETTINGS[..] };
    let next = AtomicUsize::new(0);
    let found = Mutex::new(BTreeMap::new());
    std::thread::scope(|scope| for _ in 0..std::thread::available_parallelism().map_or(1, |n| n.get()) {
        scope.spawn(|| while let Some(&card) = cards.get(next.fetch_add(1, Relaxed)) {
            for &set in settings { for place in places(card) { for owner in 0..2 {
                // A crash in the engine shouldn't hide which card it was.
                let verdict = catch_unwind(AssertUnwindSafe(|| differences(card, owner, place, set)));
                if let Some(text) = verdict.unwrap_or_else(|_| Some("crashed".into())) {
                    found.lock().unwrap().entry(card.def().name).or_insert(format!("{place:?} of player {owner}, {set:?}: {text}"));
                }
            } } }
        });
    });
    let found = found.into_inner().unwrap();
    let text: String = found.iter().map(|(name, text)| format!("\n## {name}\n   {text}")).collect();
    assert!(found.is_empty(), "{} cards: {text}", found.len());
}
