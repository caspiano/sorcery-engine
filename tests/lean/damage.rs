//! Reach every result of one instance of damage through the public replies and
//! compare them with the results that `DamageTrace.lean` allows.
use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::catalog::minion_conditions::set_avatar_max_life;
use sorcery_engine::effects::{deal_damage_to_unit_id, summon_token_at};
use sorcery_engine::engine::{Action, DeckSpec, apply_action_with, create_game_in_format};
use sorcery_engine::grid::{CardinalDirection, Region};
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};
use std::collections::BTreeSet;

const DEALER: u8 = 2;
const AVATAR: u8 = 7;
/// Enough to survive every line, so that no damage is hidden by a loss.
const LIFE: i16 = 100;
const SUPPLY: &str = "Spire";

struct Piece<'a> {
    name: &'a str,
    card: &'a str,
    /// The active player is 0 on every line.
    owner: u8,
    carried: bool,
    sq: u8,
}

fn parse(name: &str) -> Piece<'_> {
    let mut fields = name.rsplitn(3, '.');
    let place = fields.next().unwrap();
    let owner = fields.next().unwrap().parse().unwrap();
    let card = fields.next().unwrap();
    let sq = place.trim_start_matches("on").parse().unwrap();
    Piece { name, card, owner, carried: place.starts_with("on"), sq }
}

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn act(state: &mut GameState, registry: &StaticScriptRegistry, player: u8, action: Action) {
    assert!(expand_actions_with(state, player, registry).contains(&action), "missing {action:?}");
    apply_action_with::<false, _>(state, player, action, registry, &mut vec![]).unwrap();
}

#[derive(Clone)]
struct Board {
    state: GameState,
    active: u8,
    /// Units that can take the damage, by square.
    recipients: Vec<(u8, u16)>,
}

impl Board {
    fn unit(&mut self, name: &str, controller: u8, sq: u8) -> u16 {
        // A freshly summoned Bodyguard may redirect damage without being obliged to
        // attack by a Mask of Mayhem before the shot.
        summon_token_at(&mut self.state, name, controller, sq, Region::Surface).unwrap()
    }

    fn at(&self, sq: u8) -> u16 {
        self.recipients.iter().find(|row| row.0 == sq).unwrap().1
    }

    /// Play the site so that its Genesis leaves the real effect behind.
    fn play_site(&mut self, registry: &StaticScriptRegistry, name: &str, player: u8, sq: u8) {
        let state = &mut self.state;
        let sites = state.sites;
        for site in state.sites.iter_mut().flatten() {
            site.controller = player;
        }
        state.sites[usize::from(sq)] = None;
        let avatar = state.unit_index(state.players[usize::from(player)].avatar_unit_id).unwrap();
        state.units[avatar].tapped = false;
        state.players[usize::from(player)].hand = vec![card(name)];
        let active = std::mem::replace(&mut state.active_player, player);
        act(state, registry, player, Action::AvatarPlaySite { hand_idx: 0, sq });
        state.active_player = active;
        let played = state.sites[usize::from(sq)];
        state.sites = sites;
        state.sites[usize::from(sq)] = played;
    }
}

fn build(registry: &StaticScriptRegistry, active: u8, strike: bool, amount: i16, pieces: &[Piece]) -> [Board; 2] {
    let deck = || DeckSpec { avatar: card("Sorcerer"), atlas: vec![], spellbook: vec![], collection: vec![] };
    let mut state = create_game_in_format([deck(), deck()], 1, active, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card(SUPPLY), active, sq as u8));
    }
    let victim = state.players[usize::from(1 - active)].avatar_unit_id;
    let own = state.players[usize::from(active)].avatar_unit_id;
    // Arc Lightning needs a nearby target. The caster stays off the board for strikes.
    for (player, sq) in [(1 - active, AVATAR), (active, if strike { 19 } else { DEALER })] {
        set_avatar_max_life(&mut state, player, LIFE);
        let id = state.players[usize::from(player)].avatar_unit_id;
        let slot = state.unit_index(id).unwrap();
        state.units[slot].sq = sq;
        state.units[slot].life = LIFE;
    }
    let mut board = Board { state, active, recipients: vec![(AVATAR, victim)] };
    let seat = |owner: u8| owner ^ active;
    let shooter = strike.then(|| {
        let id = board.unit("Belmotte Longbowmen", active, DEALER);
        let slot = board.state.unit_index(id).unwrap();
        board.state.units[slot].entered_turn = 1;
        board.state.units[slot].power_mod = (amount - 3) as i8;
        id
    });
    for piece in pieces.iter().filter(|piece| piece.card == "Smoldering Hollow") {
        board.play_site(registry, piece.card, seat(piece.owner), piece.sq);
    }
    for piece in pieces.iter().filter(|piece| !piece.carried) {
        match piece.card {
            "Smoldering Hollow" => {}
            "Ironclad" => {
                let slot = board.state.unit_index(victim).unwrap();
                board.state.units[slot].card = card("Ironclad");
            }
            "Golden Harp" | "Mask of Mayhem" | "Panpipes of Pnom" => {
                equip(&mut board.state, piece.card, seat(piece.owner), piece.sq, None);
            }
            _ => {
                let id = board.unit(piece.card, seat(piece.owner), piece.sq);
                if matches!(piece.card, "Bruin" | "Royal Bodyguard" | "Sir Gawain" | "Goat for Azazel") {
                    let slot = board.state.unit_index(id).unwrap();
                    board.state.units[slot].power_mod = 100;
                    board.recipients.push((piece.sq, id));
                }
            }
        }
    }
    for piece in pieces.iter().filter(|piece| piece.carried) {
        let bearer = if piece.sq == DEALER { shooter.unwrap() } else { board.at(piece.sq) };
        if piece.card == "Ward" {
            let slot = board.state.unit_index(bearer).unwrap();
            board.state.units[slot].ward = true;
        } else {
            equip(&mut board.state, piece.card, seat(piece.owner), piece.sq, Some(bearer));
        }
    }
    // Drive an identical event through the standalone helper and the
    // declared action. Both must expose every legal outcome in the model.
    let mut standalone = board.clone();
    if let Some(unit_id) = shooter {
        sorcery_engine::engine::strike_unit(&mut standalone.state, unit_id, victim);
        act(&mut board.state, registry, active, Action::ShootRanged { unit_id, direction: CardinalDirection::North });
    } else {
        let spell = if amount == 1 { "Zap!" } else { "Arc Lightning" };
        sorcery_engine::effects::deal_damage_from(&mut standalone.state, card(spell), [(victim, amount)]);
        board.state.gain_mana(active, 10);
        board.state.players[usize::from(active)].hand = vec![card(spell)];
        let cast = Action::CastMagic { hand_idx: 0, caster_id: own, target_sq: Some(AVATAR), target_unit: Some(victim) };
        act(&mut board.state, registry, active, cast);
    }
    [board, standalone]
}

fn equip(state: &mut GameState, name: &str, owner: u8, sq: u8, carried_by: Option<u16>) {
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
}

fn spent(board: &Board, piece: &Piece) -> bool {
    let bearer = || board.state.unit_index(board.at(piece.sq)).unwrap();
    match piece.card {
        "Ward" => !board.state.units[bearer()].ward,
        "Goswhit Helmet" => {
            !board.state.artifacts.iter().any(|artifact| {
                artifact.card == card(piece.card) && artifact.carried_by == Some(board.at(piece.sq))
            })
        }
        // An unused Plate prevents another large hit this turn.
        "Plate of the Whale" => {
            let mut probe = board.state.clone();
            let slot = bearer();
            probe.units[slot].ward = false;
            let before = probe.units[slot].damage;
            deal_damage_to_unit_id(&mut probe, board.at(piece.sq), 30);
            probe.units[slot].damage > before
        }
        _ => false,
    }
}

fn describe(board: &Board, pieces: &[Piece]) -> String {
    let mut parts = vec![];
    for &(sq, id) in &board.recipients {
        let unit = &board.state.units[board.state.unit_index(id).unwrap()];
        let damage = if unit.is_avatar { LIFE - unit.life } else { unit.damage };
        if damage != 0 {
            parts.push(format!("{damage} to {sq}"));
        }
    }
    parts.extend(pieces.iter().filter(|piece| spent(board, piece)).map(|piece| piece.name.to_owned()));
    if parts.is_empty() { "nothing".to_owned() } else { parts.join(" + ") }
}

/// Follow every offered reply until the damage has been dealt.
fn explore(registry: &StaticScriptRegistry, board: Board, pieces: &[Piece], results: &mut BTreeSet<String>) -> usize {
    if !board.state.has_pending_response() {
        results.insert(describe(&board, pieces));
        return 1;
    }
    let mut leaves = 0;
    for player in [0, 1] {
        for action in expand_actions_with(&board.state, player, registry) {
            assert!(
                matches!(
                    action,
                    Action::ChooseDamageRedirect { .. }
                        | Action::ChooseDamageModifier { .. }
                        | Action::ChooseDamagePrevention { .. }
                ),
                "unexpected offer {action:?}"
            );
            let mut next = Board { state: board.state.clone(), active: board.active, recipients: board.recipients.clone() };
            apply_action_with::<false, _>(&mut next.state, player, action, registry, &mut vec![]).unwrap();
            leaves += explore(registry, next, pieces, results);
        }
    }
    assert!(leaves > 0, "a pending decision offered no reply");
    leaves
}

pub fn run(input: &str) {
    let registry = StaticScriptRegistry::build();
    let (mut boards, mut replies, mut wrong) = (0, 0, 0);
    for line in input.lines() {
        let [kind, amount, names, expected] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("expected four fields: {line}")
        };
        let pieces: Vec<_> = names.split(", ").filter(|name| !name.is_empty()).map(parse).collect();
        let expected: BTreeSet<_> = expected.split("; ").map(str::to_owned).collect();
        for active in [0, 1] {
            let [declared, standalone] = build(&registry, active, kind == "strike", amount.parse().unwrap(), &pieces);
            for (route, board) in [("declared", declared), ("standalone", standalone)] {
                let mut results = BTreeSet::new();
                replies += explore(&registry, board, &pieces, &mut results);
                boards += 1;
                if results != expected {
                    wrong += 1;
                    if wrong <= 20 {
                        eprintln!("{route} seat {active}: {kind} {amount} [{names}]\n  rules  {expected:?}\n  engine {results:?}");
                    }
                }
            }
        }
    }
    assert!(boards > 0, "no boards");
    assert_eq!(wrong, 0, "boards with different results");
    println!("Matched every result of {boards} damage boards ({replies} reply sequences).");
}
