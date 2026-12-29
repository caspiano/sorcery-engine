//! Deals random boards, and plays Mesmerism on some of their minions.
use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, CardType, card_by_name};
use sorcery_engine::effects::summon_token;
use sorcery_engine::engine::{Action, DeckSpec, apply_action_with, create_game};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameState, Phase, Site};
use std::collections::BTreeMap;

pub struct Board {
    pub case: String,
    describe: Vec<String>,
    engine: Vec<String>,
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self.0.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(0x1405_7b7e_f767_814f);
        (self.0 >> 33) as usize % sides
    }
}

/// `rules` has a row for each card that Lean knows. Boards name cards by row.
pub fn deal(rules: &str, count: usize) -> Vec<Board> {
    let rows: Vec<(CardId, bool)> = rules.lines()
        .map(|row| (card_by_name(row.split('\t').next().unwrap()).unwrap(), !row.ends_with('\t')))
        .collect();
    let pick = |keep: &dyn Fn(CardId, bool) -> bool| -> Vec<usize> {
        (0..rows.len()).filter(|&row| keep(rows[row].0, rows[row].1)).collect()
    };
    let minion = |card: CardId| card.def().card_type == CardType::Minion;
    let sorcerer = pick(&|card, _| card.def().name == "Sorcerer")[0];
    let active = pick(&|card, rules| minion(card) && rules);
    let plain = pick(&|card, rules| minion(card) && !rules);
    assert!(plain.len() > 400, "only {} minions have no ongoing effect", plain.len());
    let registry = StaticScriptRegistry::build();
    let mut dice = Dice(1);
    let mut boards = vec![];
    while boards.len() < count {
        let mut table = Table { state: realm(), rows: &rows, events: vec![], describe: vec![], ids: vec![] };
        for player in 0..2u8 { table.note(table.state.players[usize::from(player)].avatar_unit_id, player, [7, 12][usize::from(player)], sorcerer); }
        // Without gifts the board never settles, so it also shows units with no power.
        let gifts = dice.roll(2) == 0;
        for _ in 0..3 + dice.roll(8) {
            if gifts && dice.roll(3) == 0 && table.ids.len() > 2 {
                let target = 2 + dice.roll(table.ids.len() - 2);
                if table.give(target, dice.roll(2) as u8, &registry).is_none() { break; }
                continue;
            }
            let cards = if dice.roll(2) == 0 { &active } else { &plain };
            let (row, player, sq) = (cards[dice.roll(cards.len())], dice.roll(2) as u8, dice.roll(20) as u8);
            if let Some(id) = summon_token(&mut table.state, rows[row].0, player, sq, Region::Surface) {
                table.note(id, player, sq, row);
            }
        }
        // A death can do anything, so only whole boards are compared.
        if let Some(engine) = table.view() {
            boards.push(Board { case: table.events.join(" "), describe: table.describe, engine });
        }
    }
    boards
}

fn realm() -> GameState {
    let card = |name| card_by_name(name).unwrap();
    let deck = || DeckSpec { avatar: card("Sorcerer"), atlas: vec![], spellbook: vec![], collection: vec![] };
    let mut state = create_game([deck(), deck()], 1);
    state.phase = Phase::Main;
    state.turn = 5;
    for sq in 0..20u8 {
        let name = ["Spire", "Valley", "Stream", "Wasteland"][usize::from(sq % 4)];
        state.sites[usize::from(sq)] = Some(Site::played(card(name), u8::from(sq >= 10), sq));
    }
    for (player, sq) in [(0u8, 7), (1, 12)] {
        let slot = state.unit_index(state.players[usize::from(player)].avatar_unit_id).unwrap();
        state.units[slot].sq = sq;
        state.gain_mana(player, 60);
    }
    state
}

struct Table<'a> {
    state: GameState,
    rows: &'a [(CardId, bool)],
    events: Vec<String>,
    describe: Vec<String>,
    /// The ID and event of each unit.
    ids: Vec<(u16, usize)>,
}

impl Table<'_> {
    fn note(&mut self, id: u16, player: u8, sq: u8, row: usize) {
        self.ids.push((id, self.events.len()));
        self.events.push(format!("u/{player}/{sq}/{row}"));
        self.describe.push(format!("{} of player {player} at {sq}", self.rows[row].0.def().name));
    }

    /// `None` when casting left a choice open.
    fn give(&mut self, target: usize, player: u8, registry: &StaticScriptRegistry) -> Option<()> {
        let (id, event) = self.ids[target];
        self.state.active_player = player;
        self.state.players[usize::from(player)].hand = vec![card_by_name("Mesmerism").unwrap()];
        let cast = expand_actions_with(&self.state, player, registry).into_iter()
            .find(|action| matches!(action, Action::CastMagic { target_unit, .. } if *target_unit == Some(id)));
        let Some(cast) = cast else { return Some(()) };
        let warded = self.state.units[self.state.unit_index(id).unwrap()].ward;
        apply_action_with::<false, _>(&mut self.state, player, cast, registry, &mut vec![]).unwrap();
        if self.state.has_pending_response() { return None; }
        // A Ward stops the spell.
        if warded { return Some(()); }
        self.describe.push(format!("Mesmerism by player {player} on {}", self.describe[event]));
        self.events.push(format!("g/{event}/{player}"));
        Some(())
    }

    fn view(&self) -> Option<Vec<String>> {
        if self.state.has_pending_response() { return None; }
        self.ids.iter().map(|&(id, _)| {
            let unit = &self.state.units[self.state.unit_index(id)?];
            let (attack, defence) = self.state.effective_stats(unit);
            Some(format!("{}/{}/{attack}/{defence}", unit.controller, u8::from(unit.silenced)))
        }).collect()
    }
}

/// Reports the smallest board on which Lean and the engine differ, and how
/// often each card does.
pub fn compare(boards: &[Board], lean: &str) {
    assert_eq!(lean.lines().count(), boards.len(), "a different number of boards");
    let mut cards = BTreeMap::<&str, usize>::new();
    let mut smallest: Option<(&Board, String)> = None;
    for (board, lean) in boards.iter().zip(lean.lines()) {
        if board.engine.join(" ") == lean { continue; }
        let mut report = String::new();
        let units = board.describe.iter().filter(|line| !line.starts_with("Mesmerism by"));
        for ((unit, lean), engine) in units.zip(lean.split(' ')).zip(&board.engine) {
            report += &format!("\n  {unit}: {lean} in Lean, {engine} in the engine");
            if lean != engine { *cards.entry(unit.split(" of player").next().unwrap()).or_default() += 1; }
        }
        if smallest.as_ref().is_none_or(|(best, _)| board.describe.len() < best.describe.len()) {
            smallest = Some((board, report));
        }
    }
    let Some((board, report)) = smallest else { return };
    panic!("cards that differ: {cards:?}\n{}\ncontroller/silenced/attack/defence{report}", board.describe.join("\n"));
}
