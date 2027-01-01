//! Play the steps and pushes of `FootprintTrace.lean` with Mountain Giants, stretched Avatars and ordinary minions.
//!
//! Each of them carries an artifact, which has to stay on the same part.
use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, Keywords, card_by_name};
use sorcery_engine::ecs::geometry::locations;
use sorcery_engine::effects::{HookKind, summon_token_at};
use sorcery_engine::engine::{Action, DeckSpec, Picks, apply_action_with, create_game_in_format};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};
use std::collections::{BTreeMap, BTreeSet};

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

fn act(state: &mut GameState, registry: &StaticScriptRegistry, player: u8, action: Action) {
    apply_action_with::<false, _>(state, player, action, registry, &mut vec![]).unwrap_or_else(|error| panic!("{action:?}: {error}"));
}

/// Seekers give every bearer of a Treasure Map one more step.
fn realm(active: u8) -> GameState {
    let deck = || DeckSpec { avatar: card("Seeker"), atlas: vec![], spellbook: vec![], collection: vec![] };
    let mut state = create_game_in_format([deck(), deck()], 1, active, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for sq in 0..20 {
        state.sites[usize::from(sq)] = Some(Site::played(card("Spire"), active, sq));
    }
    state
}

fn arrive(state: &mut GameState, name: &str, player: u8, at: Loc) -> u16 {
    let id = summon_token_at(state, name, player, at.sq, at.region).unwrap();
    let slot = state.unit_index(id).unwrap();
    state.units[slot].entered_turn = 1;
    id
}

fn conjure(state: &mut GameState, name: &str, owner: u8, at: Loc, bearer: Option<u16>) -> u16 {
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id, card: card(name), owner, controller: owner, sq: at.sq, region: at.region, carried_by: bearer, tapped: false, facing: 0,
    });
    id
}

/// Player `seat`'s Avatar after strikes by The Rack, with one more part at each of `arms` from square 7.
fn stretch(registry: &StaticScriptRegistry, seat: u8, arms: &[(i32, i32)]) -> GameState {
    let enemy = 1 - seat;
    let mut state = realm(enemy);
    let victim = state.players[usize::from(seat)].avatar_unit_id;
    let slot = state.unit_index(victim).unwrap();
    state.units[slot].sq = 7;
    let home = Loc { sq: 7, region: Region::Surface };
    let attacker_id = arrive(&mut state, "Bosk Troll", enemy, home);
    conjure(&mut state, "The Rack", enemy, home, Some(attacker_id));
    for (east, north) in arms {
        let slot = state.unit_index(attacker_id).unwrap();
        state.units[slot].tapped = false;
        state.units[slot].damage = 0;
        act(&mut state, registry, enemy, Action::AttackUnit { attacker_id, target_id: victim });
        let decline = Action::Defend { units: Picks::NONE };
        if expand_actions_with(&state, seat, registry).contains(&decline) {
            act(&mut state, registry, seat, decline);
        }
        let at = Loc { sq: (7 + east + 5 * north) as u8, region: Region::Surface };
        act(&mut state, registry, enemy, Action::ChooseEntityAt { entity_id: victim, at });
    }
    state.artifacts.clear();
    let slot = state.unit_index(attacker_id).unwrap();
    state.units.remove(slot);
    state
}

type Shape = Vec<(i32, i32)>;

fn shape(text: &str) -> Shape {
    text.split(';').map(|part| {
        let (east, north) = part.split_once(',').unwrap();
        (east.parse().unwrap(), north.parse().unwrap())
    }).collect()
}

/// What `Unit::region` has to say. Over a void, the anchor tells whether the rest of the body is below.
fn stored_region(anchor: u8, parts: &[Loc]) -> Region {
    let here = parts.iter().find(|part| part.sq == anchor).unwrap().region;
    let below = parts.iter().any(|part| matches!(part.region, Region::Underground | Region::Underwater));
    if below && here == Region::Void { Region::Underground } else { here }
}

/// A body as its sorted parts, then the location of the artifact it carries.
fn body(parts: impl Iterator<Item = Loc>, cargo: Loc) -> String {
    let parts: BTreeSet<_> = parts.map(show).collect();
    format!("{} @{}", parts.into_iter().collect::<Vec<_>>().join(","), show(cargo))
}

struct Board<'a> {
    registry: &'a StaticScriptRegistry,
    seat: u8,
    unit: u16,
    artifact: u16,
    start: GameState,
}

impl Board<'_> {
    fn result(&self, state: &GameState) -> String {
        let Some(slot) = state.unit_index(self.unit) else { return "dead".to_owned() };
        let cargo = state.artifacts.iter().find(|artifact| artifact.id == self.artifact).expect("an artifact stays in the realm");
        let unit = &state.units[slot];
        let stored = stored_region(unit.sq, &locations(state, unit).collect::<Vec<_>>());
        let body = body(locations(state, unit), Loc { sq: cargo.sq, region: cargo.region });
        if unit.region == stored { body } else { format!("{body} stored in {:?}", unit.region) }
    }

    /// Every body after the move, with each answer to where the unit should fall.
    fn results(&self, state: GameState) -> BTreeSet<String> {
        let falls: Vec<_> = expand_actions_with(&state, self.seat, self.registry).into_iter()
            .filter(|action| matches!(action, Action::PlaceOversized { .. })).collect();
        if falls.is_empty() {
            return BTreeSet::from([self.result(&state)]);
        }
        falls.into_iter().map(|fall| {
            let mut next = state.clone();
            act(&mut next, self.registry, self.seat, fall);
            self.result(&next)
        }).collect()
    }

    fn moves(&self) -> BTreeMap<String, BTreeSet<String>> {
        let offered: BTreeSet<_> = expand_actions_with(&self.start, self.seat, self.registry).into_iter().filter_map(|action| match action {
            Action::MoveUnit { unit_id, dest } if unit_id == self.unit => Some(show(dest)),
            Action::MoveByPath { unit_id, path, attack: None } if unit_id == self.unit && !path.is_empty() => panic!("unexpected route offer"),
            _ => None,
        }).collect();
        let mut found = BTreeMap::new();
        for (_, region) in REGIONS {
            for sq in 0..20 {
                let dest = Loc { sq, region };
                let mut next = self.start.clone();
                let action = Action::MoveUnit { unit_id: self.unit, dest };
                let accepted = apply_action_with::<false, _>(&mut next, self.seat, action, self.registry, &mut vec![]).is_ok();
                assert_eq!(accepted, offered.contains(&show(dest)), "offers and accepted moves differ at {}", show(dest));
                if accepted { found.insert(show(dest), self.results(next)); }
            }
        }
        found
    }

    /// Scatter pushes the artifact by a step of its own, and doesn't ask when that has one direction. Put it back, so that
    /// its place shows where the unit's push took it. A Magellan Globe on the same square is pushed as well.
    fn push(&self, state: &mut GameState, action: Action) {
        let mut trace = vec![];
        apply_action_with::<true, _>(state, self.seat, action, self.registry, &mut trace).unwrap();
        let artifact = state.artifacts.iter_mut().find(|artifact| artifact.id == self.artifact).unwrap();
        for hit in trace.iter().filter(|hit| hit.card == artifact.card) {
            if let HookKind::ArtifactStep { from, .. } = hit.hook_kind { artifact.sq = from; }
        }
    }

    /// Push the unit with Scatter in every direction. `None` if the spell can't be cast here.
    fn pushes(&self, at: Loc) -> Option<BTreeSet<String>> {
        let mut state = self.start.clone();
        state.gain_mana(self.seat, 20);
        state.players[usize::from(self.seat)].hand = vec![card("Scatter")];
        let caster_id = state.players[usize::from(self.seat)].avatar_unit_id;
        let cast = Action::CastMagic { hand_idx: 0, caster_id, target_sq: Some(at.sq), target_unit: None };
        if at.region != Region::Surface || !expand_actions_with(&state, self.seat, self.registry).contains(&cast) {
            return None;
        }
        self.push(&mut state, cast);
        // With one direction to go, the spell doesn't ask.
        if self.result(&state) != self.result(&self.start) {
            return Some(BTreeSet::from([self.result(&state)]));
        }
        Some(expand_actions_with(&state, self.seat, self.registry).into_iter().filter_map(|action| match action {
            Action::ChooseGenesisTarget { id: Some(id), at: Some(_) } if id == self.unit => {
                let mut next = state.clone();
                self.push(&mut next, action);
                Some(self.result(&next))
            }
            _ => None,
        }).collect())
    }
}

/// What to add when the rules and the engine agree, or the difference.
#[derive(Default)]
struct Tally {
    moves: usize,
    pushes: usize,
    wrong: Vec<String>,
}

fn check(registry: &StaticScriptRegistry, avatars: &BTreeMap<(u8, Shape), GameState>, number: usize, line: &str, tally: &mut Tally) {
    let [seat, squares, walls, edges, offsets, abilities, range, here, moves, pushes] = line.split('\t').collect::<Vec<_>>()[..] else {
        panic!("expected ten fields: {line}")
    };
    let seat: u8 = seat.parse().unwrap();
    let parts: Vec<_> = here.split(',').map(parse).collect();
    let offsets = shape(offsets);
    let is_avatar = abilities.contains('V');
    let mut state = if is_avatar { avatars[&(seat, offsets.clone())].clone() } else { realm(seat) };
    state.active_player = seat;
    // Everyone arrives on a full realm, before some squares become void.
    let helpers: &[&str] = match (edges, number % 2) {
        ("apart", 0) => &[],
        ("apart", _) => &["Magellan Globe", "Flat Realm Society"],
        ("poles", _) => &["Ruler of Thul"],
        ("joined", 0) => &["Magellan Globe"],
        _ => &["Magellan Globe", "Ruler of Thul"],
    };
    let ground = |sq| Loc { sq, region: Region::Surface };
    let unit = if is_avatar {
        state.players[usize::from(seat)].avatar_unit_id
    } else {
        arrive(&mut state, if offsets.len() == 1 { "Bosk Troll" } else { "Mountain Giant" }, seat, ground(0))
    };
    let others: Vec<_> = helpers.iter().filter(|name| **name != "Magellan Globe").map(|name| arrive(&mut state, name, seat, ground(14))).collect();
    for (sq, kind) in (0..20).zip(squares.chars()) {
        state.sites[usize::from(sq)] = match kind {
            'L' => Some(Site::played(card("Spire"), seat, sq)),
            'W' => Some(Site::played(card("Pond"), seat, sq)),
            _ => None,
        };
    }
    for wall in walls.split(' ').filter(|wall| !wall.is_empty()) {
        let (sq, owner) = wall[1..].split_once(':').unwrap();
        let (sq, owner) = (sq.parse().unwrap(), owner.parse().unwrap());
        let name = if wall.starts_with('B') { "Perilous Bridge" } else { "Great Wall" };
        state.sites[usize::from(sq)] = Some(Site::played(card(name), owner, sq));
    }
    let spot = |state: &GameState, sq: u8| Loc { sq, region: if state.sites[usize::from(sq)].is_some() { Region::Surface } else { Region::Void } };
    for id in others {
        let slot = state.unit_index(id).unwrap();
        state.units[slot].region = spot(&state, 14).region;
        state.units[slot].extra_keywords.0 |= Keywords::VOIDWALK;
    }
    if helpers.contains(&"Magellan Globe") {
        let at = spot(&state, 4);
        conjure(&mut state, "Magellan Globe", seat, at, None);
    }
    let slot = state.unit_index(unit).unwrap();
    state.units[slot].sq = parts[0].sq;
    state.units[slot].region = stored_region(parts[0].sq, &parts);
    state.units[slot].tapped = false;
    for (letter, keyword) in
        [('A', Keywords::AIRBORNE), ('B', Keywords::BURROWING), ('S', Keywords::SUBMERGE), ('X', Keywords::VOIDWALK)]
    {
        if abilities.contains(letter) { state.units[slot].extra_keywords.0 |= keyword; }
    }
    let held = number % parts.len();
    let name = if range == "2" { "Treasure Map [X=B2]" } else { "Philosopher's Stone" };
    let artifact = conjure(&mut state, name, seat, parts[held], Some(unit));
    let board = Board { registry, seat, unit, artifact, start: state };

    let expect = |text: &str| {
        let parts: Vec<_> = text.split(',').map(parse).collect();
        body(parts.iter().copied(), parts[held])
    };
    let label = format!("seat {seat}: {squares} walls [{walls}] {edges} [{abilities}] {range} from {here}");
    let standing = board.result(&board.start);
    if standing != expect(here) {
        tally.wrong.push(format!("{label}\n  can't stand there: {standing}"));
        return;
    }
    let mut rules = BTreeMap::<_, BTreeSet<_>>::new();
    for entry in moves.split(' ').filter(|entry| !entry.is_empty()) {
        let (dest, ends) = entry.split_once('>').unwrap();
        rules.entry(dest.to_owned()).or_default()
            .extend(ends.split('|').map(|end| if end == "dead" { end.to_owned() } else { expect(end) }));
    }
    let played = board.moves();
    tally.moves += rules.len();
    if rules != played {
        let only = |a: &BTreeMap<String, BTreeSet<String>>, b: &BTreeMap<String, BTreeSet<String>>| {
            a.iter().filter(|(dest, ends)| b.get(*dest) != Some(*ends)).map(|(dest, ends)| format!("{dest} > {ends:?}")).collect::<Vec<_>>().join("; ")
        };
        tally.wrong.push(format!("{label}\n  move, rules:  {}\n  move, engine: {}", only(&rules, &played), only(&played, &rules)));
    }
    let target = parts.iter().copied().find(|part| part.region == Region::Surface).unwrap_or(parts[0]);
    if let Some(played) = board.pushes(target) {
        let rules: BTreeSet<_> = pushes.split(' ').filter(|end| !end.is_empty()).map(expect).collect();
        tally.pushes += rules.len();
        if rules != played {
            tally.wrong.push(format!("{label}\n  push, rules:  {:?}\n  push, engine: {:?}",
                rules.difference(&played).collect::<Vec<_>>(), played.difference(&rules).collect::<Vec<_>>()));
        }
    }
}

pub fn run(input: &str) {
    let registry = StaticScriptRegistry::build();
    let lines: Vec<_> = input.lines().collect();
    let mut avatars = BTreeMap::new();
    for line in &lines {
        let fields: Vec<_> = line.split('\t').collect();
        if fields[5].contains('V') {
            let key = (fields[0].parse().unwrap(), shape(fields[4]));
            avatars.entry(key).or_insert_with_key(|(seat, arms)| stretch(&registry, *seat, &arms[1..]));
        }
    }
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let tallies: Vec<_> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads).map(|worker| {
            let (lines, registry, avatars) = (&lines, &registry, &avatars);
            scope.spawn(move || {
                let mut tally = Tally::default();
                for (number, line) in lines.iter().enumerate().skip(worker).step_by(threads) {
                    check(registry, avatars, number, line, &mut tally);
                }
                tally
            })
        }).collect();
        workers.into_iter().map(|worker| worker.join().unwrap()).collect()
    });
    let wrong: Vec<_> = tallies.iter().flat_map(|tally| &tally.wrong).collect();
    for report in wrong.iter().take(12) { eprintln!("{report}"); }
    assert_eq!(wrong.len(), 0, "units with different results");
    let [moves, pushes] = [|tally: &Tally| tally.moves, |tally: &Tally| tally.pushes].map(|count| tallies.iter().map(count).sum::<usize>());
    assert!(moves > 0 && pushes > 0, "nothing was compared");
    println!("Matched {} units, with {moves} moves and {pushes} pushes.", lines.len());
}
