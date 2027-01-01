//! Cards lie in the realm in no order.
//!
//! The lists of units, artifacts and auras are in the order in which cards came and went. Reorder
//! them in the middle of a game and play an action to its end, next to the game as it was. The same
//! choices must be offered, and the same state must follow. Code breaks this if it handles cards one
//! after another although they are affected together, or if it takes the first card of a kind when
//! there can be two.
//!
//! Most breaks need two particular cards, so a short run can miss one. After a change to how cards
//! act together, play more games: `GAMES=260` takes 5 to 10 minutes.
use crate::cards::{CardDef, CardType};
use crate::ecs::lifecycle::{NewEntity, SpawnPlan};
use crate::effects::{aura_mask_2x2, valid_aura_anchor};
use crate::generated_cards::CARDS;
use crate::grid::{Loc, NUM_SQUARES, Region};
use crate::prelude::*;
use crate::random_games::Dice;
use crate::state::{Artifact, Aura, GameState};
use serde_json::Value;
use std::collections::BTreeMap;

const LEFT_OUT: [&str; 4] = [
    // They offer each set of cards to pay with once, in the order of the list.
    "Gnarled Wendigo", "I Am Colossus!", "Krampus Crew",
    // Numbers the cards he records in the order of the list.
    "Kairos the Archivist",
];

fn shuffled(game: &GameState, dice: &mut Dice) -> GameState {
    fn shuffle<T>(list: &mut [T], dice: &mut Dice) {
        for i in (1..list.len()).rev() {
            list.swap(i, dice.roll(i + 1));
        }
    }
    let mut game = game.clone();
    shuffle(&mut game.units, dice);
    shuffle(&mut game.artifacts, dice);
    shuffle(&mut game.auras, dice);
    game
}

/// An action without the places of cards in a list, which it gives as a number or a mask.
fn words(game: &GameState, player: Player, action: Action) -> String {
    fn picked<T>(list: &[T], mask: u64, id: fn(&T) -> u16) -> Vec<u16> {
        let mut ids: Vec<_> = list.iter().enumerate().filter(|(slot, _)| mask >> slot & 1 == 1).map(|(_, card)| id(card)).collect();
        ids.sort_unstable();
        ids
    }
    let units = |mask| picked(&game.units, mask, |unit| unit.id);
    let artifacts = |mask: u16| picked(&game.artifacts, mask.into(), |artifact| artifact.id);
    match action {
        Action::Defend { units: mask } => return format!("Defend {:?}", units(mask)),
        Action::PickUpArtifacts { unit_id, slots } => return format!("PickUpArtifacts {unit_id} {:?}", artifacts(slots)),
        Action::DropArtifacts { unit_id, slots } => return format!("DropArtifacts {unit_id} {:?}", artifacts(slots)),
        Action::PickUpCargo { unit_id, artifacts: items, units: mask } => return format!("PickUpCargo {unit_id} {:?} {:?}", artifacts(items), units(mask)),
        Action::DropCargo { unit_id, artifacts: items, units: mask } => return format!("DropCargo {unit_id} {:?} {:?}", artifacts(items), units(mask)),
        _ => {}
    }
    let mut value = serde_json::to_value(action).unwrap();
    // The two parts of a swap come in either order.
    for swap in ["/fields/ability/SwapSites", "/fields/target/Swap", "/fields/declaration/New/target/Swap"] {
        if let Some(Value::Object(swap)) = value.pointer_mut(swap) {
            let mut sides: Vec<_> = swap.values().cloned().collect();
            sides.sort_by_key(Value::to_string);
            swap.values_mut().zip(sides).for_each(|(place, side)| *place = side);
        }
    }
    // Cards that go to a hand or a cemetery together lie there in either order.
    let player = usize::from(player);
    let owner = ["/fields/owner", "/fields/card/owner", "/fields/ability/BanishFromCemetery/owner"].iter()
        .find_map(|owner| value.pointer(owner)?.as_u64()).map_or(player, |owner| owner as usize);
    let (hand, cemetery) = (&game.players[player].hand[..], &game.players[owner].cemetery[..]);
    for (place, pile) in [
        ("/fields/hand_idx", hand), ("/fields/source/Hand", hand), ("/fields/cemetery_idx", cemetery),
        ("/fields/card/index", cemetery), ("/fields/ability/BanishFromCemetery/index", cemetery),
    ] {
        if let Some(index) = value.pointer_mut(place)
            && let Some(card) = index.as_u64().and_then(|index| pile.get(index as usize))
        {
            *index = card.def().name.into();
        }
    }
    value.to_string()
}

/// All that a state holds, with each list sorted. Only decks, players and squares have an order.
fn contents(game: &GameState) -> Value {
    fn sort(value: &mut Value) {
        match value {
            Value::Object(fields) => for (name, value) in fields {
                match value {
                    Value::Array(items) if ["atlas", "players", "sites", "spellbook"].contains(&name.as_str()) => items.iter_mut().for_each(sort),
                    _ => sort(value),
                }
            },
            Value::Array(items) => {
                items.iter_mut().for_each(sort);
                items.sort_by_cached_key(Value::to_string);
            }
            _ => {}
        }
    }
    let mut state = serde_json::to_value(game).unwrap();
    for player in state["players"].as_array_mut().unwrap() {
        for pile in ["died_this_turn", "plundered_cemetery"] {
            if let Some(Value::Array(places)) = player.get(pile).cloned() {
                player[pile] = places.iter().map(|place| player["cemetery"][place.as_u64().unwrap() as usize].clone()).collect();
            }
        }
    }
    sort(&mut state);
    state
}

/// The first part of 2 values that isn't the same.
fn difference(here: &Value, there: &Value) -> Option<String> {
    match (here, there) {
        _ if here == there => None,
        (Value::Object(a), Value::Object(b)) if a.keys().eq(b.keys()) =>
            a.iter().find_map(|(name, a)| Some(format!("{name} {}", difference(a, &b[name])?))),
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => a.iter().zip(b).find_map(|(a, b)| difference(a, b)),
        _ => Some(format!("{here} or {there}")),
    }
}

/// Play one action, with `name` in it if there is one, and all that follows. Return what differs.
fn play_both(mut here: GameState, mut there: GameState, name: &str, dice: &mut Dice) -> Option<String> {
    let mut played = Vec::new();
    while played.is_empty() || here.has_pending_response() {
        let [mut choices, twins] = [&here, &there].map(|game| {
            let decision = game.pending_decisions().next().unwrap();
            decision.actions().iter().map(|&action| (words(game, decision.player(), action), (decision.player(), action))).collect::<BTreeMap<_, _>>()
        });
        if !choices.keys().eq(twins.keys()) {
            let only = |a: &BTreeMap<String, _>, b: &BTreeMap<String, _>| a.keys().filter(|word| !b.contains_key(*word)).cloned().collect::<Vec<_>>();
            return Some(format!("{}: offered {:?} or {:?}", played.join(", "), only(&choices, &twins), only(&twins, &choices)));
        }
        if played.is_empty() {
            let ids: Vec<u16> = here.units.iter().filter(|unit| unit.card.def().name == name).map(|unit| unit.id)
                .chain(here.artifacts.iter().filter(|artifact| artifact.card.def().name == name).map(|artifact| artifact.id)).collect();
            let about = |word: &str| word.contains(name) || ids.iter().any(|id| word.contains(&format!("_id\":{id},")));
            if choices.keys().any(|word| about(word)) {
                choices.retain(|word, _| about(word));
            } else if choices.values().any(|&(_, action)| action == Action::EndTurn) {
                choices.retain(|_, (_, action)| *action == Action::EndTurn);
            }
        }
        let (word, &(player, action)) = choices.iter().nth(dice.roll(choices.len())).unwrap();
        here.apply(player, action).unwrap();
        let (player, action) = twins[word];
        there.apply(player, action).unwrap();
        played.push(word.clone());
    }
    // Kairos has numbered the cards on record.
    if here.archive.is_some() {
        return None;
    }
    difference(&contents(&here), &contents(&there)).map(|found| format!("{}: {found}", played.join(", ")))
}

fn enter(game: &mut GameState, card: &CardDef, dice: &mut Dice) {
    let squares: Vec<u8> = game.sites.iter().flatten().map(|site| site.sq).collect();
    let at = Loc { sq: squares[dice.roll(squares.len())], region: Region::Surface };
    let owner = dice.roll(2) as u8;
    let id = crate::cards::card_by_name(card.name).unwrap();
    let entry = match card.cast_type() {
        CardType::Minion => NewEntity::Unit(crate::summon::entry_unit(game, id, owner, owner, at)),
        CardType::Artifact => {
            let bearers: Vec<_> = game.units.iter().filter(|unit| unit.sq == at.sq && unit.region == at.region).map(|unit| unit.id).collect();
            NewEntity::Artifact(Artifact {
                id: 0, card: id, owner, controller: owner, sq: at.sq, region: at.region, tapped: false, facing: 0,
                carried_by: (!bearers.is_empty() && !card.is_monument).then(|| bearers[dice.roll(bearers.len())]),
            })
        }
        CardType::Aura if id.wall_rule().is_none() => {
            let anchors: Vec<u8> = (0..NUM_SQUARES as u8).filter(|&sq| valid_aura_anchor(sq, false)).collect();
            NewEntity::Aura(Aura {
                id: 0, card: id, owner, controller: owner, sq_mask: aura_mask_2x2(anchors[dice.roll(anchors.len())], false),
                entered_turn: 1, entered_at: game.effect_timestamp(), border: None, mesmerism: None, animation: None, copied_from: None,
            })
        }
        _ => return,
    };
    if let Ok(plan) = SpawnPlan::prepare(game, entry) {
        plan.commit(game);
    }
}

/// Play each card in a crowded realm, from the hand or after it has entered.
#[test]
fn the_realm_has_no_order() {
    let all: Vec<_> = CARDS.iter().filter(|card| card.card_type != CardType::Avatar && !LEFT_OUT.contains(&card.name)).collect();
    let mut cards = all.iter().cycle();
    let (mut scenes, mut broken) = (0, Vec::new());
    crate::random_games::play(24, |seed, game, offered, dice| {
        if game.turn < 6 || !offered.contains(&Action::EndTurn) || game.sites.iter().flatten().next().is_none() {
            return;
        }
        let card = cards.next().unwrap();
        let mut game = game.clone();
        let player = usize::from(game.active_player);
        game.players[player].mana_gained += 20;
        for _ in 0..dice.roll(4) {
            enter(&mut game, card, dice);
        }
        if !card.is_token {
            game.players[player].hand.push(crate::cards::card_by_name(card.name).unwrap());
        }
        for _ in 0..6 + dice.roll(8) {
            enter(&mut game, all[dice.roll(all.len())], dice);
        }
        game.refresh_ongoing_effects();
        crate::engine::check_state_based_with::<false, _>(&mut game, &*crate::RULES, &mut Vec::new());
        if game.phase == Phase::Over || game.has_pending_response() {
            return;
        }
        let there = shuffled(&game, dice);
        scenes += 1;
        if let Some(found) = play_both(game, there, card.name, dice) {
            broken.push(format!("game {seed}, {}: {found}", card.name));
        }
    });
    println!("{scenes} scenes");
    assert!(scenes > 0 && broken.is_empty(), "{} of {scenes} scenes\n{}", broken.len(), broken.join("\n"));
}
