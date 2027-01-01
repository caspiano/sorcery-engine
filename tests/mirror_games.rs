//! The rules don't know left from right, or who sits where.
//!
//! Both Avatars start in the middle column, so a fresh deal is its own mirror image. Play any game
//! next to its reflection, with each choice reflected, and the two must stay mirror images to the
//! end: the same choices offered, and the same cards in reflected places. What breaks this is code
//! that settles a question by square number, such as which of two units comes first.
//!
//! The same holds when the players trade seats, with their cards and the first turn, and the board
//! turns half round with them. What breaks this is code that always takes player 0 first.
#![cfg(feature = "serde")]
use serde_json::Value;
use sorcery_engine::cards::CardType;
use sorcery_engine::generated_cards::CARDS;
use sorcery_engine::grid::Loc;
use sorcery_engine::movement::MovePath;
use sorcery_engine::prelude::*;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

const ACTIONS: usize = 1_500;

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self.0.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(0x1405_7b7e_f767_814f);
        (self.0 >> 33) as usize % sides
    }
}

/// The cards and units that an action names, in order.
fn ids(value: &Value, found: &mut Vec<u64>) {
    match value {
        Value::Object(fields) => for (name, value) in fields {
            match value.as_u64() {
                Some(id) if name.ends_with("_id") || name == "target_unit" => found.push(id),
                _ => ids(value, found),
            }
        },
        Value::Array(values) => for value in values { ids(value, found); },
        _ => {}
    }
}

/// Cards that name a side or a direction to turn. They look the same from across the table, but not in a mirror.
const ONE_SIDED: &[&str] = &["Sentinel Trap", "Dyrodor", "Southpaw Dyrodor", "None Survive the Sun"];

/// Cards that can't be reflected, or whose choices aren't put in terms of one square or card.
const LEFT_OUT: &[&str] = &[
    // They pick a square, a card or a unit at random.
    "Harbinger", "Hauntless Head", "Headless Haunt", "13 Treasures of Britain", "Chaos Twister", "Crave Golem",
    "Chaoswish", "Adtonitum", "Pendragon Legacy", "Vandal Imp", "Raise Dead",
    // An area or a large unit is named by its lowest square, and these mix that with single squares.
    "Earthquake", "Mountain Giant", "Jormungand", "Yog-Sothoth", "Enchantress", "Thunderstorm", "Salt the Earth",
    "Sow the Earth", "Wildfire", "Rite of Eruption", "Corpse Explosion", "Displace", "Scatter", "Hamlet's Ablaze!", "Castle's Ablaze!",
    // The opponent chooses its site, so the square it is cast to means nothing.
    "Buried Treasure", "Sunken Treasure",
    // They ask about several cards or sites one after another, in one fixed order.
    "I Am Colossus!", "Gnarled Wendigo", "Rat King", "Red Rock of Ravannis", "Maelström", "Sindbad", "Treasure Map",
    // They name a card in a hand or cemetery in the field that elsewhere names a card in the realm.
    "Imperial Road", "Rescue",
    // A copy, or the one that was chosen, looks the same as another card here.
    "Locusts of Illyria", "Sir Yvain",
    // A known gap. If it enters together with a minion that silences it, whether it is disabled
    // depends on which of the two stands on the lower square.
    "Shackled Demon",
];

fn deck(dice: &mut Dice, flip: Flip) -> DeckSpec {
    let mut draw = |count: usize, keep: fn(CardType) -> bool| -> Vec<&'static str> {
        let mut pool: Vec<_> = CARDS.iter()
            .filter(|card| !card.is_token && keep(card.card_type) && !LEFT_OUT.contains(&card.name))
            .filter(|card| flip == Flip::Seats || !ONE_SIDED.contains(&card.name))
            .collect();
        (0..count).map(|_| pool.swap_remove(dice.roll(pool.len())).name).collect()
    };
    let avatar = draw(1, |kind| kind == CardType::Avatar)[0];
    let spells = draw(60, |kind| !matches!(kind, CardType::Avatar | CardType::Site));
    let sites = draw(30, |kind| kind == CardType::Site);
    let deck = spells.into_iter().fold(DeckSpec::new(avatar).unwrap(), |deck, name| deck.spellbook(1, name).unwrap());
    sites.into_iter().fold(deck, |deck, name| deck.atlas(1, name).unwrap())
}

/// How the second game differs from the first.
#[derive(Clone, Copy, PartialEq)]
enum Flip {
    None,
    Sides,
    Seats,
}

impl Flip {
    fn square(self, sq: u64) -> u64 {
        match self {
            Flip::None => sq,
            Flip::Sides => sq / 5 * 5 + 4 - sq % 5,
            Flip::Seats => 19 - sq,
        }
    }

    /// A two-by-two area is named by its lowest square.
    fn area(self, sq: u64) -> u64 {
        match self {
            Flip::None => sq,
            Flip::Sides => sq / 5 * 5 + (8 - sq % 5) % 5,
            Flip::Seats => (6 - sq / 5) % 4 * 5 + (8 - sq % 5) % 5,
        }
    }

    fn route(self, word: u64) -> u64 {
        (0..9).fold(0, |to, step| {
            let code = word >> (7 * step) & 127;
            if code == 0 { return to; }
            let (region, sq) = ((code - 1) / 20, (code - 1) % 20);
            to | (region * 20 + self.square(sq) + 1) << (7 * step)
        })
    }

    fn player(self, player: u64) -> u64 {
        if self == Flip::Seats { 1 - player } else { player }
    }

    fn turn(self, word: &str) -> &str {
        match (self, word) {
            (Flip::Sides | Flip::Seats, "East") => "West",
            (Flip::Sides | Flip::Seats, "West") => "East",
            (Flip::Seats, "North") => "South",
            (Flip::Seats, "South") => "North",
            (Flip::Sides, "Clockwise") => "Counterclockwise",
            (Flip::Sides, "Counterclockwise") => "Clockwise",
            _ => word,
        }
    }
}

/// A game as its reflection sees it, or as it is.
#[derive(Clone, Copy)]
struct View<'a> {
    game: &'a GameState,
    flip: Flip,
}

impl View<'_> {
    fn square(self, sq: u64) -> u64 {
        self.flip.square(sq)
    }

    /// Everything the state says about a card in the realm, except for its number. Cards that
    /// arrive together may be numbered in another order.
    fn card(self, id: u64) -> String {
        let game = self.game;
        let (name, row) = if let Some(unit) = game.units.iter().find(|unit| u64::from(unit.id) == id) {
            (unit.card.def().name, serde_json::to_value(unit).unwrap())
        } else if let Some(artifact) = game.artifacts.iter().find(|artifact| u64::from(artifact.id) == id) {
            (artifact.card.def().name, serde_json::to_value(artifact).unwrap())
        } else if let Some(aura) = game.auras.iter().find(|aura| u64::from(aura.id) == id) {
            let mut squares: Vec<_> = (0..20).filter(|sq| aura.sq_mask >> sq & 1 == 1).map(|sq| self.square(sq)).collect();
            squares.sort_unstable();
            return format!("{} of player {} at {squares:?}", aura.card.def().name, self.flip.player(aura.controller.into()));
        } else {
            return "a card that left".into();
        };
        let mut words = vec![name.to_string()];
        for (field, value) in row.as_object().unwrap() {
            match field.as_str() {
                // Equal cards that arrive together may also get their timestamps in another order.
                "id" | "card" | "facing" | "footprint" | "passive_timestamp" => {}
                "pilgrim_corners" => {
                    let corners = value.as_u64().unwrap();
                    let corners = match self.flip {
                        Flip::None => corners,
                        Flip::Sides => (corners & 5) << 1 | (corners & 10) >> 1,
                        Flip::Seats => (corners & 1) << 3 | (corners & 2) << 1 | (corners & 4) >> 1 | corners >> 3,
                    };
                    words.push(format!("been to corners {corners}"));
                }
                "sq" => words.push(format!("at {}", self.square(value.as_u64().unwrap()))),
                "owner" | "controller" | "pre_king" | "pre_piper" => words.push(format!("{field} {}", self.flip.player(value.as_u64().unwrap()))),
                // A player, and when the effect began.
                "mesmerism" | "temp_control" => words.extend(value.pointer("/0").and_then(Value::as_u64).map(|player| format!("{field} {}", self.flip.player(player)))),
                // A bit for each player.
                "disable_until_start" | "shrink_until" | "airborne_until_start" | "killed_for_this_turn" | "killed_for_last_turn" if self.flip == Flip::Seats => {
                    let mask = value.as_u64().unwrap();
                    words.push(format!("{field} {}", (mask & 1) << 1 | mask >> 1));
                }
                // They name a card by its number.
                "inherited" | "twin_of" | "constricted_by" => words.push(field.clone()),
                "carried_by" => words.extend(value.as_u64().map(|carrier| format!("on [{}]", self.card(carrier)))),
                _ if *value == Value::Bool(false) || *value == Value::from(0) || value.is_null() => {}
                _ => words.push(format!("{field} {value}")),
            }
        }
        let mut cargo: Vec<_> = game.artifacts.iter().filter(|item| item.carried_by.map(u64::from) == Some(id)).map(|item| item.card.def().name)
            .chain(game.units.iter().filter(|unit| unit.carried_by.map(u64::from) == Some(id)).map(|unit| unit.card.def().name))
            .collect();
        cargo.sort_unstable();
        format!("{} with {cargo:?}", words.join(", "))
    }

    fn cards(self, mask: u64, ids: impl Iterator<Item = u16>) -> Vec<String> {
        let mut cards: Vec<_> = ids.enumerate().filter(|(slot, _)| mask >> slot & 1 == 1).map(|(_, id)| self.card(id.into())).collect();
        cards.sort();
        cards
    }

    /// The numbers of cards and squares in an action, put in words.
    fn words(self, key: &str, value: &Value) -> Value {
        let square = key == "sq" || key.ends_with("_sq") || ["square", "SiteAt", "Site", "origin", "copy_from", "dest", "site", "first", "second", "Destination"].contains(&key);
        let card = key.ends_with("_id") || ["id", "ally", "victim", "from", "target_unit", "Unit", "Artifact", "Aura", "Minion", "Offering", "Defender"].contains(&key);
        match value {
            Value::Number(n) => {
                let Some(n) = n.as_u64() else { return value.clone() };
                match key {
                    "anchor_sq" | "anchor" => self.flip.area(n).into(),
                    "owner" | "player" | "drawer" => self.flip.player(n).into(),
                    "Subset" => (0..20).filter(|sq| n >> sq & 1 == 1).fold(0, |mask, sq| mask | 1 << self.square(sq)).into(),
                    _ if square => self.square(n).into(),
                    _ if card => self.card(n).into(),
                    _ => value.clone(),
                }
            }
            Value::String(route) if key == "path" => route.split('.')
                .map(|word| self.flip.route(word.parse().unwrap()).to_string()).collect::<Vec<_>>().join(".").into(),
            Value::String(text) => self.flip.turn(text).into(),
            Value::Bool(turn) if key == "clockwise" => (*turn != (self.flip == Flip::Sides)).into(),
            Value::Array(items) => items.iter().map(|item| self.words(key, item)).collect(),
            Value::Object(fields) => {
                let variant = fields.get("variant").and_then(Value::as_str).unwrap_or(key);
                let inside = |name: &str| if name == "fields" { variant.to_string() } else { name.to_string() };
                fields.iter().map(|(name, value)| (name.clone(), self.words(&inside(name), value))).collect::<serde_json::Map<_, _>>().into()
            }
            _ => value.clone(),
        }
    }

    /// An action in words. A set of cards is given by their places in a list, which depend on when
    /// they arrived, and the two parts of a swap come in either order.
    fn action(self, player: Player, action: &Action) -> String {
        let game = self.game;
        let units = || game.units.iter().map(|unit| unit.id);
        let artifacts = || game.artifacts.iter().map(|artifact| artifact.id);
        match *action {
            Action::Defend { units: mask } => return format!("defend with {:?}", self.cards(mask, units())),
            Action::PickUpArtifacts { unit_id, slots } | Action::DropArtifacts { unit_id, slots } => {
                let verb = if matches!(action, Action::DropArtifacts { .. }) { "drop" } else { "pick up" };
                return format!("{} {verb} {:?}", self.card(unit_id.into()), self.cards(slots.into(), artifacts()));
            }
            Action::PickUpCargo { unit_id, artifacts: items, units: mask } | Action::DropCargo { unit_id, artifacts: items, units: mask } => {
                let verb = if matches!(action, Action::DropCargo { .. }) { "drop" } else { "pick up" };
                return format!("{} {verb} {:?} {:?}", self.card(unit_id.into()), self.cards(items.into(), artifacts()), self.cards(mask, units()));
            }
            // The engine lists a limited number of detours, and accepts the others as well.
            Action::MoveByPath { unit_id, path, attack } => {
                let end = self.words("", &serde_json::to_value((path.steps().last(), attack)).unwrap());
                return format!("route of {} to {end}", self.card(unit_id.into()));
            }
            _ => {}
        }
        let plain = serde_json::to_value(action).unwrap();
        let mut value = self.words("", &plain);
        if let Action::Stitch { card: Some((owner, index)), .. } = *action {
            value["fields"]["card"] = format!("{} of player {}", game.players[usize::from(owner)].cemetery[index].def().name, self.flip.player(owner.into())).into();
        }
        // Two equal cards have the same description, so say which of them are the same card.
        let mut named = Vec::new();
        ids(&plain, &mut named);
        named.sort_unstable();
        let twice: Vec<_> = named.windows(2).filter(|pair| pair[0] == pair[1]).map(|pair| self.card(pair[0])).collect();
        if !twice.is_empty() {
            value["twice"] = twice.into();
        }
        for pair in ["/fields/ability/SwapSites", "/fields/target/Swap", "/fields/declaration/New/target/Swap"] {
            if let Some(Value::Object(pair)) = value.pointer_mut(pair) {
                let mut sides: Vec<_> = pair.values().cloned().collect();
                sides.sort_by_key(Value::to_string);
                for (slot, side) in pair.values_mut().zip(sides) { *slot = side; }
            }
        }
        // Cards that go to a hand or a cemetery together may lie there in another order.
        let player = usize::from(u8::from(player));
        let owner = ["/fields/owner", "/fields/card/owner", "/fields/ability/BanishFromCemetery/owner"].into_iter()
            .find_map(|owner| plain.pointer(owner)?.as_u64()).map_or(player, |owner| owner as usize);
        let (hand, cemetery) = (&game.players[player].hand, &game.players[owner].cemetery);
        for (place, cards) in [
            ("/fields/hand_idx", &hand[..]), ("/fields/source/Hand", &hand[..]), ("/fields/cemetery_idx", &cemetery[..]),
            ("/fields/card/index", &cemetery[..]), ("/fields/ability/BanishFromCemetery/index", &cemetery[..]),
        ] {
            if let Some(index) = value.pointer_mut(place)
                && let Some(card) = index.as_u64().and_then(|index| cards.get(index as usize))
            {
                *index = card.def().name.into();
            }
        }
        value.to_string()
    }

    fn board(self) -> Vec<String> {
        let game = self.game;
        let names = |cards: &[CardId]| {
            let mut names: Vec<_> = cards.iter().map(|card| card.def().name).collect();
            names.sort_unstable();
            names
        };
        let mut rows: Vec<String> = game.units.iter().map(|unit| unit.id).chain(game.artifacts.iter().map(|artifact| artifact.id))
            .chain(game.auras.iter().map(|aura| aura.id))
            .map(|id| self.card(id.into()))
            .chain(game.sites.iter().flatten().map(|site| format!("{} at {}, {}, rubble {}", site.card.def().name, self.square(site.sq.into()), self.flip.player(site.controller.into()), site.is_rubble)))
            .chain(game.players.iter().enumerate().map(|(i, p)| format!(
                "player {}: mana {}, {} spells and {} sites left, hand {:?}, cemetery {:?}, banished {:?}",
                self.flip.player(i as u64), game.available_mana(i as u8), p.spellbook.len(), p.atlas.len(), names(&p.hand), names(&p.cemetery), names(&p.banished),
            )))
            .collect();
        rows.sort();
        rows
    }
}

/// What is in the first list more often than in the second. Routes count once.
fn missing(from: &[String], within: &[String]) -> Vec<String> {
    let mut within = within.to_vec();
    within.sort();
    let mut from = from.to_vec();
    from.sort();
    from.retain(|word| match within.binary_search(word) {
        Ok(_) if word.starts_with("route of") => false,
        Ok(at) => { within.remove(at); false }
        Err(_) => true,
    });
    from
}

fn short(actions: &[String]) -> String {
    actions.iter().take(4).cloned().collect::<Vec<_>>().join(" | ").replace(['"', '\\'], "")
}

/// The card a player plays or uses.
fn card(game: &GameState, player: Player, action: Action) -> &'static str {
    let fields = serde_json::to_value(action).unwrap()["fields"].clone();
    let number = |key: &str| fields[key].as_u64().map(|number| number as usize);
    if let Some(slot) = number("hand_idx") {
        return game.players[usize::from(u8::from(player))].hand.get(slot).map_or("", |card| card.def().name);
    }
    number("source_id").or(number("unit_id"))
        .and_then(|id| game.units.iter().find(|unit| usize::from(unit.id) == id)).map_or("", |unit| unit.card.def().name)
}

/// The same deal from the other side of the table.
fn across_the_table(config: GameConfig, game: &GameState) -> GameState {
    let [first, second] = config.decks;
    let mut image = GameConfig { decks: [second, first], first_player: Player::P1, ..config }.deal().unwrap();
    let avatars = image.players.each_ref().map(|player| player.avatar_unit_id);
    image.players = game.players.clone();
    image.players.reverse();
    for (player, avatar) in image.players.iter_mut().zip(avatars) { player.avatar_unit_id = avatar; }
    image
}

/// Where the two games first differ.
fn play(seed: u32, flip: Flip) -> Option<String> {
    let mut dice = Dice(u64::from(seed));
    let (config, mut game) = std::iter::repeat_with(|| GameConfig::new([deck(&mut dice, flip), deck(&mut dice, flip)]).seed(seed))
        .take(100).find_map(|config| Some((config.clone(), config.deal().ok()?))).expect("a legal pair of decks");
    let mut image = if flip == Flip::Seats { across_the_table(config, &game) } else { game.clone() };
    let other_side = |player: Player| if flip == Flip::Seats { player.opponent() } else { player };
    let mut said = Vec::new();
    for _ in 0..ACTIONS {
        if game.phase == Phase::Over || image.phase == Phase::Over {
            let winner = game.winner.map(|player| flip.player(player.into()) as u8);
            return (game.phase != image.phase || winner != image.winner).then(|| format!("after {}\n  another result", said.last().unwrap()));
        }
        let (player, offered) = game.pending_decisions().next().map(|choice| (choice.player(), choice.actions().to_vec())).expect("somebody can act");
        let other = other_side(player);
        let mirrored = image.pending_decisions().find(|choice| choice.player() == other).map_or(Vec::new(), |choice| choice.actions().to_vec());
        let (this, that) = (View { game: &game, flip }, View { game: &image, flip: Flip::None });
        let here: Vec<_> = offered.iter().map(|action| this.action(player, action)).collect();
        let there: Vec<_> = mirrored.iter().map(|action| that.action(other, action)).collect();
        let (only_here, only_there) = (missing(&here, &there), missing(&there, &here));
        let (left, right) = (this.board(), that.board());
        if !only_here.is_empty() || !only_there.is_empty() || left != right {
            return Some(format!(
                "after {}\n  turn {} {player:?}\n  only here  {}\n  only there {}\n  board here  {:?}\n  board there {:?}",
                said.iter().rev().take(9).rev().cloned().collect::<Vec<_>>().join("\n      "), game.turn,
                short(&only_here), short(&only_there), missing(&left, &right), missing(&right, &left),
            ));
        }
        let casts: Vec<_> = (0..offered.len()).filter(|&i| {
            let name = format!("{:?}", offered[i]);
            name.starts_with("Cast") || name.starts_with("AvatarPlay")
        }).collect();
        let end = offered.iter().position(|action| *action == Action::EndTurn);
        let pick = match end {
            Some(end) if dice.roll(5) == 0 => end,
            _ if !casts.is_empty() && dice.roll(3) != 0 => casts[dice.roll(casts.len())],
            _ => dice.roll(offered.len()),
        };
        // Of several equal cards, take the one with the same number.
        let numbers = |action: &Action| {
            let mut found = Vec::new();
            ids(&serde_json::to_value(action).unwrap(), &mut found);
            found
        };
        let wanted = numbers(&offered[pick]);
        let twin = (0..there.len()).filter(|&at| there[at] == here[pick]).map(|at| mirrored[at])
            .min_by_key(|action| numbers(action) != wanted).unwrap();
        let twin = match (offered[pick], twin) {
            (Action::MoveByPath { path, .. }, Action::MoveByPath { unit_id, attack, .. }) if !path.is_empty() => {
                let steps: Vec<_> = path.steps().map(|at| Loc { sq: flip.square(at.sq.into()) as u8, ..at }).collect();
                Action::MoveByPath { unit_id, attack, path: MovePath::from_steps(&steps).unwrap() }
            }
            (_, twin) => twin,
        };
        said.push(format!("{player:?} {} {:?}", card(&game, player, offered[pick]), offered[pick]));
        game.apply(player, offered[pick]).expect("an offered action is accepted");
        image.apply(other, twin).expect("an offered action is accepted");
    }
    None
}

fn stay_mirror_images(flip: Flip) {
    let games = std::env::var("GAMES").map_or(24, |games| games.parse().expect("a number of games"));
    let next = AtomicU32::new(std::env::var("FROM").map_or(1, |from| from.parse().expect("a number")));
    let broken = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(4, usize::from).min(8) {
            scope.spawn(|| loop {
                let seed = next.fetch_add(1, Relaxed);
                if seed > games {
                    break;
                }
                let found = std::panic::catch_unwind(|| play(seed, flip)).unwrap_or_else(|_| Some("a panic".into()));
                if let Some(found) = found {
                    broken.lock().unwrap().push(format!("game {seed} {found}"));
                }
            });
        }
    });
    let broken = broken.into_inner().unwrap();
    assert!(broken.is_empty(), "{} games\n{}", broken.len(), broken.join("\n"));
}

#[test]
fn a_game_and_its_mirror_image_stay_mirror_images() {
    stay_mirror_images(Flip::Sides);
}

#[test]
fn a_game_stays_the_same_when_the_players_trade_seats() {
    stay_mirror_images(Flip::Seats);
}
