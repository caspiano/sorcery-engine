//! A silenced minion is a plain minion, and so is a disabled one that can't act.
//!
//! Hundreds of places ask whether a minion's own text works. They all ask the same thing, so one
//! rule covers them: put any minion in the realm without its abilities, put a minion without text
//! in its place, and the two games are the same. Whatever differs is an ability that goes on.
use crate::cards::{CardId, CardType, card_by_name};
use crate::ecs::geometry::Footprint;
use crate::generated_cards::CARDS;
use crate::grid::Region;
use crate::prelude::*;
use crate::random_games::Dice;
use crate::state::{Artifact, GameState, Site, Unit};
use serde_json::Value;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A minion without text that nothing else on the table names.
const PLAIN: &str = "Ten-tonne Slug";

#[derive(Clone, Copy, Debug)]
enum Without {
    Silenced,
    Disabled,
    /// It keeps its abilities, to see which of them this table brings out.
    Nothing,
}

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

/// Plain minions of every kind, some with a mark, and something to cast, carry, flood or fall into.
fn table(dice: &mut Dice) -> (GameState, u16) {
    let deck = || DeckSpec::new("Sorcerer").unwrap();
    let mut state = crate::engine::create_game_in_format([deck(), deck()], 7, 0, crate::state::GameFormat::Constructed);
    (state.phase, state.turn) = (Phase::Main, 5);
    for sq in 0..20 {
        let name = match dice.roll(8) {
            0 if sq != 7 => continue,
            1..3 => "Pond",
            3 => "Spire",
            4 => "Wasteland",
            _ => "Valley",
        };
        // Each player has sites on the other side too.
        state.sites[usize::from(sq)] = Some(Site::played(card(name), u8::from((sq >= 10) != (dice.roll(4) == 0)), sq));
    }
    let put = |state: &mut GameState, name: &str, player: u8, sq: u8| {
        let region = if state.sites[usize::from(sq)].is_some() { Region::Surface } else { Region::Void };
        let id = crate::effects::summon_token_at(state, name, player, sq, region).unwrap();
        let slot = state.unit_index(id).unwrap();
        state.units[slot].entered_turn = 1;
        id
    };
    let company = ["Amazon Warriors", "Brown Bears", "Bosk Troll", "Ghoul", "Hellhounds", "Ogre Goons", "Horrible Hybrids", "Skeleton", "Foot Soldier"];
    for (at, sq) in [6, 7, 8, 11, 12, 13, 2].into_iter().enumerate() {
        if state.sites[sq].is_some() {
            let id = put(&mut state, company[dice.roll(company.len())], [0, 1][at % 2], sq as u8);
            let slot = state.unit_index(id).unwrap();
            (state.units[slot].ward, state.units[slot].stealth) = (dice.roll(4) == 0, dice.roll(4) == 0);
        }
    }
    let subject = put(&mut state, PLAIN, 0, 7);
    if dice.roll(3) == 0 {
        let slot = state.unit_index(subject).unwrap();
        state.units[slot].entered_turn = state.turn;
    }
    for (name, sq) in [("Sword and Shield", 7), ("Silver Bullet", 12)] {
        let id = state.alloc_id();
        state.artifacts.push(Artifact { id, card: card(name), owner: 0, controller: 0, sq, region: Region::Surface, carried_by: None, tapped: false, facing: 0 });
    }
    for player in &mut state.players {
        player.spellbook.clear();
        player.spellbook.extend(["Zap!", "Foot Soldier", "Blink", "Fade", "Overpower", "Bosk Troll"].into_iter().cycle().take(24).map(card));
        player.atlas.clear();
        player.atlas.extend(["Valley", "Pond", "Spire", "Wasteland"].into_iter().cycle().take(12).map(card));
        player.hand = ["Zap!", "Blink", "Fade", "Overpower"].into_iter().map(card).collect();
        player.cemetery.extend(["Foot Soldier", "Ghoul", "Brown Bears"].map(card));
    }
    state.active_player = dice.roll(2) as u8;
    (state, subject)
}

fn change(state: &mut GameState, id: u16, change: impl FnOnce(&mut Unit)) {
    let slot = state.unit_index(id).unwrap();
    change(&mut state.units[slot]);
    state.refresh_ongoing_effects();
}

/// The state, where both minions have the same name.
fn words(value: &mut Value, key: &str, names: [u16; 2]) {
    match value {
        Value::Number(number) if number.as_u64().is_some_and(|id| names.iter().any(|&name| u64::from(name) == id))
            && ["card", "cemetery", "banished", "hand", "spellbook", "died"].iter().any(|place| key.contains(place)) =>
        {
            *value = "it".into();
        }
        Value::Array(items) => for item in items { words(item, key, names); },
        Value::Object(fields) => for (name, field) in fields { words(field, name, names); },
        _ => {}
    }
}

fn seen(state: &GameState, subject: u16, names: [u16; 2]) -> Value {
    let mut all = serde_json::to_value(state).unwrap();
    words(&mut all, "", names);
    for unit in all["units"].as_array_mut().unwrap().iter_mut().filter(|unit| unit["id"] == subject) {
        unit.as_object_mut().unwrap().remove("power_mod");
        // Waterbound and the like: another reason for what is disabled already.
        unit.as_object_mut().unwrap().remove("location_disabled");
    }
    // It is still a Mortal.
    if let Some(known) = all["minion_conditions"].as_object_mut() {
        known.remove("mortal_died_this_turn");
        // It would wake Hollow One, if it weren't disabled for another reason.
        known.remove("hollow_one_enabled");
        if known.is_empty() { all["minion_conditions"] = Value::Null; }
    }
    // Who has moved or acted, for minions that look at minions at rest. It is only kept while one of them is there.
    all.as_object_mut().unwrap().remove("active_units");
    all
}

/// The first parts that differ.
fn differences(path: &str, one: &Value, other: &Value, out: &mut Vec<String>) {
    match (one, other) {
        (Value::Object(a), Value::Object(b)) => for name in a.keys().chain(b.keys().filter(|name| !a.contains_key(*name))) {
            differences(&format!("{path}.{name}"), a.get(name).unwrap_or(&Value::Null), b.get(name).unwrap_or(&Value::Null), out);
        },
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => for (i, (a, b)) in a.iter().zip(b).enumerate() {
            differences(&format!("{path}[{i}]"), a, b, out);
        },
        _ if one != other => out.push(format!("{path}: {one} / {other}")),
        _ => {}
    }
}

/// Play both games with the same random choices, and say where they part.
fn play(form: CardId, without: Without, seed: u64) -> Option<String> {
    let mut dice = Dice::new(seed);
    let (mut plain, subject) = table(&mut dice);
    let power = form.def().attack.unwrap();
    let printed = card(PLAIN).def().attack.unwrap();
    change(&mut plain, subject, |unit| {
        match without {
            Without::Silenced => unit.silenced = true,
            Without::Disabled => unit.disabled = true,
            Without::Nothing => {}
        }
        unit.power_mod = power - printed;
    });
    let mut game = plain.clone();
    change(&mut game, subject, |unit| (unit.card, unit.power_mod) = (form, 0));
    let names = [form.0, card(PLAIN).0];
    let mut said = vec!["the start".to_owned()];
    for _ in 0..40 {
        let (one, other) = (seen(&game, subject, names), seen(&plain, subject, names));
        if one != other {
            let mut found = Vec::new();
            differences("", &one, &other, &mut found);
            return Some(format!("after {}: {}", said.join(", "), found.into_iter().take(4).collect::<Vec<_>>().join("; ")));
        }
        // In the cemetery it has its abilities again.
        if game.phase == Phase::Over || game.unit_index(subject).is_none() {
            break;
        }
        let offers = |state: &GameState| {
            let choice = state.pending_decisions().next().unwrap();
            (choice.player(), choice.actions().to_vec())
        };
        let ((player, offered), (_, expected)) = (offers(&game), offers(&plain));
        if offered != expected {
            let only = |a: &[Action], b: &[Action]| a.iter().filter(|action| !b.contains(action)).take(4).map(|action| format!("{action:?}")).collect::<Vec<_>>();
            return Some(format!("after {}: may {:?}, should {:?}", said.join(", "), only(&offered, &expected), only(&expected, &offered)));
        }
        let about = format!(": {subject}");
        let own: Vec<_> = offered.iter().copied().filter(|action| {
            let text = format!("{action:?}");
            text.split(',').any(|part| part.trim_end_matches([' ', '}', ')']).ends_with(&about))
        }).collect();
        let action = match dice.roll(4) {
            0 if offered.contains(&Action::EndTurn) => Action::EndTurn,
            1 | 2 if !own.is_empty() => own[dice.roll(own.len())],
            _ => offered[dice.roll(offered.len())],
        };
        said.push(format!("{action:?}"));
        game.apply(player, action).unwrap();
        plain.apply(player, action).unwrap();
    }
    None
}

fn compare(ways: &[Without]) -> (usize, Vec<String>) {
    let games = std::env::var("GAMES").map_or(1, |games| games.parse().unwrap());
    let forms: Vec<CardId> = (0..CARDS.len() as u16).map(CardId).filter(|form| {
        let def = form.def();
        !def.is_token && def.cast_type() == CardType::Minion && def.attack.is_some() && def.attack == def.defence && Footprint::for_entry(*form).is_none()
    }).collect();
    let next = AtomicUsize::new(0);
    let found = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| for _ in 0..std::thread::available_parallelism().map_or(4, usize::from).min(8) {
        scope.spawn(|| while let Some(&form) = forms.get(next.fetch_add(1, Ordering::Relaxed)) {
            for &without in ways {
                let part = (0..games).find_map(|seed| {
                    std::panic::catch_unwind(|| play(form, without, seed * 1000 + u64::from(form.0))).unwrap_or_else(|_| Some("a panic".into()))
                });
                if let Some(part) = part {
                    found.lock().unwrap().push(format!("{} ({without:?}) {part}", form.def().name));
                }
            }
        });
    });
    let mut found = found.into_inner().unwrap();
    found.sort();
    (forms.len(), found)
}

/// They can't be disabled or modified.
const IMMUNE: &[&str] = &["Arctic Fox", "Gossamer Ghost", "Iron Man Talus", "Monks of Kobalsa", "The Doom of Dilmun"];

#[test]
fn a_minion_without_its_abilities_plays_like_a_plain_one() {
    let (all, mut found) = compare(&[Without::Silenced, Without::Disabled]);
    found.retain(|line| !IMMUNE.iter().any(|name| line.starts_with(name)));
    assert!(found.is_empty(), "{} of {all} minions\n{}", found.len(), found.join("\n"));
}

/// Which minions the test above would notice if silence did nothing.
#[test]
#[ignore = "a study"]
fn which_abilities_the_table_brings_out() {
    let (all, found) = compare(&[Without::Nothing]);
    println!("{} of {all} minions\n{}", found.len(), found.join("\n"));
}
