//! Follow Dodge Roll through Vaults of Zul and Chains of Prometheus, comparing
//! where the card is after every reply with `DodgeRollTrace.lean`.
use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{
    Action, CastSource, DeckChoice, DeckSpec, ResponseTarget, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

struct Board<'a> {
    vaults: bool,
    chains: Option<usize>,
    empty: usize,
    expected: Vec<&'a str>,
}

fn realm(board: &Board, attacker: u8, sites: u8) -> GameState {
    let defender = 1 - attacker;
    let deck = || DeckSpec { avatar: card("Avatar of Earth"), atlas: vec![], spellbook: vec![], collection: vec![] };
    let mut state = create_game_in_format([deck(), deck()], 1, attacker, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        let (name, owner) = match sq {
            3 if board.vaults => ("Vaults of Zul", attacker),
            9 | 10 => ("Stream", defender),
            _ => ("Valley", attacker),
        };
        *site = Some(Site::played(card(name), owner, sq as u8));
    }
    for player in &state.players.clone() {
        let slot = state.unit_index(player.avatar_unit_id).unwrap();
        state.units[slot].sq = 2;
    }
    if let Some(minions) = board.chains {
        for sq in 10..10 + minions {
            summon_token_at(&mut state, "Bosk Troll", defender, sq as u8, Region::Surface).unwrap();
        }
        let id = state.alloc_id();
        state.artifacts.push(Artifact {
            id,
            card: card("Chains of Prometheus"),
            owner: attacker,
            controller: attacker,
            sq: 2,
            region: Region::Surface,
            carried_by: None,
            tapped: false,
            facing: 0,
        });
    }
    let seat = &mut state.players[usize::from(defender)];
    seat.hand = vec![card("Dodge Roll")];
    let [atlas, spells] = match board.empty {
        0 => [4, 4],
        draw if sites == 0 => [4, draw - 1],
        draw => [draw - 1, 4],
    };
    seat.atlas = vec![card("Valley"); atlas].into();
    seat.spellbook = vec![card("Bone Spear"); spells].into();
    state
}

fn place(state: &GameState, defender: u8) -> char {
    let roll = card("Dodge Roll");
    let seat = &state.players[usize::from(defender)];
    let buried = seat.cemetery.iter().filter(|&&card| card == roll).count();
    match (state.phase == Phase::Over, seat.hand.contains(&roll), buried) {
        (true, ..) => 'X',
        (false, true, 0) => 'H',
        (false, false, 0) => 'E',
        (false, false, 1) => 'C',
        _ => panic!("Dodge Roll is in two places"),
    }
}

/// Follow every combination of replies. Each must pass through the expected places.
fn follow(state: &GameState, registry: &StaticScriptRegistry, defender: u8, sites: u8, steps: &[&str]) -> Result<usize, String> {
    let Some((step, rest)) = steps.split_first() else {
        let done = state.phase == Phase::Over || !state.has_pending_response();
        return done.then_some(1).ok_or_else(|| "a reply is still pending".into());
    };
    let (reply, expected) = step.split_once(':').unwrap();
    let caster_id = state.players[usize::from(defender)].avatar_unit_id;
    let player = state.action_player();
    let offers = expand_actions_with(state, player, registry);
    let replies: Vec<_> = offers
        .iter()
        .copied()
        .filter(|&offer| match reply {
            "c" => offer == Action::CastResponse { source: CastSource::Hand(0), caster_id, target: ResponseTarget::AttackedAlly },
            "m" => offer == Action::Evade { dest: Some(Loc { sq: 3, region: Region::Surface }) },
            "s" => offer == Action::DeclareDrawSplit { sites },
            "d" => matches!(offer, Action::DrawChoice { deck: DeckChoice::Atlas | DeckChoice::Spellbook }),
            _ => matches!(offer, Action::ChooseUnit { .. }) && player != defender,
        })
        .collect();
    if replies.is_empty() {
        return Err(format!("no reply for {step} in {offers:?}"));
    }
    let mut paths = 0;
    for action in replies {
        let mut next = state.clone();
        apply_action_with::<false, _>(&mut next, player, action, registry, &mut vec![]).unwrap();
        let actual = place(&next, defender);
        if !expected.starts_with(actual) {
            return Err(format!("{action:?} left the card at {actual}, not {expected}"));
        }
        paths += follow(&next, registry, defender, sites, rest)?;
    }
    Ok(paths)
}

pub fn run(input: &str) {
    let registry = StaticScriptRegistry::build();
    let (mut boards, mut paths, mut wrong) = (0, 0, 0);
    for line in input.lines() {
        let [vaults, chains, empty, steps] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("expected four fields: {line}")
        };
        let board = Board {
            vaults: vaults == "true",
            chains: chains.parse().ok(),
            empty: empty.parse().unwrap(),
            expected: steps.split(' ').collect(),
        };
        boards += 1;
        // An empty pile ends the game at a known draw only when every draw uses it.
        let splits: &[u8] = if board.empty == 0 { &[0, 1, 2, 3] } else { &[0, 3] };
        for (attacker, &sites) in [0, 1].into_iter().flat_map(|seat| splits.iter().map(move |sites| (seat, sites))) {
            let mut state = realm(&board, attacker, sites);
            let [attacker_id, target_id] = [attacker, 1 - attacker].map(|seat| state.players[usize::from(seat)].avatar_unit_id);
            let attack = Action::AttackUnit { attacker_id, target_id };
            apply_action_with::<false, _>(&mut state, attacker, attack, &registry, &mut vec![]).unwrap();
            assert_eq!(place(&state, 1 - attacker), 'H');
            match follow(&state, &registry, 1 - attacker, sites, &board.expected) {
                Ok(found) => paths += found,
                Err(error) => {
                    wrong += 1;
                    if wrong <= 12 {
                        eprintln!("{line} (player {attacker} attacks, {sites} sites)\n  {error}");
                    }
                }
            }
        }
    }
    assert!(boards > 0, "no boards");
    assert_eq!(wrong, 0, "Dodge Roll went elsewhere");
    println!("Matched Dodge Roll through {paths} reply sequences on {boards} boards.");
}
