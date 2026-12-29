use sorcery_engine::engine::{CastSource, CastTarget, MovementTarget};
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{
    EffectCtx, HookFn, HookKind, ScriptRegistry, TraceHit, deal_damage_to_unit_id, summon_token_at,
};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, check_state_based_with, create_game_in_format,
};
use sorcery_engine::grid::{CardinalDirection, Region};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use std::fmt::Write;

const NAMES: [&str; 4] = [
    "Field Laborers",
    "Bosk Troll",
    "Apprentice Wizard",
    "Hellhounds",
];

struct Registry {
    nested: bool,
}

fn deathrite(_: &mut GameState, _: &EffectCtx) {}

fn kill_children(state: &mut GameState, _: &EffectCtx) {
    let children: Vec<_> = state
        .units
        .iter()
        .filter(|unit| NAMES[2..].contains(&unit.card.def().name))
        .map(|unit| unit.id)
        .collect();
    for child in children {
        deal_damage_to_unit_id(state, child, 30);
    }
}

impl ScriptRegistry for Registry {
    fn deathrite(&self, card: CardId) -> Option<HookFn> {
        if self.nested && card.def().name == NAMES[0] {
            return Some(kill_children);
        }
        (NAMES.contains(&card.def().name) || card.def().name == "Root Spider").then_some(deathrite)
    }
}

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn digit(byte: u8) -> u8 {
    byte - b'0'
}

#[derive(Default)]
struct Transcript {
    lean: String,
    #[cfg(feature = "ecs-replay")]
    boundaries: Vec<BoundaryTranscript>,
    #[cfg(feature = "ecs-replay")]
    last_decision: Option<u64>,
}

#[cfg(feature = "ecs-replay")]
struct BoundaryTranscript {
    state: GameState,
    output: String,
}

fn play(line: &str) -> Transcript {
    let mut transcript = Transcript::default();
    let (setup, ops) = line.split_once('/').unwrap();
    let wave = setup == "w";
    let nested = setup.starts_with('n');
    let registry = Registry { nested };
    let active = if wave {
        0
    } else {
        digit(setup.as_bytes()[usize::from(nested)])
    };
    let deck = || DeckSpec {
        avatar: card("Avatar of Earth"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    };
    let mut state = create_game_in_format([deck(), deck()], 1, active, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Valley"), 0, sq as u8));
    }
    let mut ids = [None; 9];
    let mut trace = Vec::new();
    let avatar = state.players[1].avatar_unit_id;

    if wave {
        state.sites[0] = Some(Site::played(card("Pond"), 0, 0));
        state.players[0].hand.push(card("Wave of Eviction"));
        let index = state.unit_index(avatar).unwrap();
        state.units[index].sq = 0;
        for (i, slot) in ids[..6].iter_mut().enumerate() {
            *slot = summon_token_at(
                &mut state,
                "Root Spider",
                0,
                (i / 2 + 1) as u8,
                Region::Underground,
            );
        }
        let caster_id = state.players[0].avatar_unit_id;
        apply_action_with::<true, _>(
            &mut state,
            0,
            Action::CastSpell {
                source: CastSource::Hand(0),
                caster_id,
                target: CastTarget::Movement(MovementTarget::Line { origin: 0, direction: CardinalDirection::East }),
            },
            &registry,
            &mut trace,
        )
        .unwrap();
    } else if nested {
        for (i, &name) in NAMES.iter().enumerate() {
            let owner = if i == 0 { 1 - active } else { active };
            let id = summon_token_at(&mut state, name, owner, 3, Region::Surface).unwrap();
            ids[i] = Some(id);
            if i < 2 {
                deal_damage_to_unit_id(&mut state, id, 30);
            }
        }
        check_state_based_with::<true, _>(&mut state, &registry, &mut trace);
    } else {
        for player in 0..2 {
            let count = usize::from(digit(setup.as_bytes()[player + 1]));
            for i in player * 2..player * 2 + count {
                let id = summon_token_at(&mut state, NAMES[i], player as u8, 3, Region::Surface)
                    .unwrap();
                ids[i] = Some(id);
                deal_damage_to_unit_id(&mut state, id, 30);
            }
        }
        check_state_based_with::<true, _>(&mut state, &registry, &mut trace);
    }

    let record = |result: Option<Result<(), &'static str>>,
                  state: &GameState,
                  trace: &mut Vec<TraceHit>,
                  transcript: &mut Transcript| {
        let offers = [0, 1].map(|player| {
            if state.has_pending_response() {
                expand_actions_with(state, player, &registry)
            } else {
                Vec::new()
            }
        });
        #[cfg(feature = "ecs-replay")]
        {
            use sorcery_engine::ecs::snapshot::capture;
            let raw = capture(state);
            let id = raw["death_flow"]["frames"]["driver"]["decision"]["id"]
                .as_str()
                .map(|id| id.parse::<u64>().unwrap());
            let has_offer = offers.iter().any(|actions| !actions.is_empty());
            assert_eq!(
                id.is_some(),
                has_offer,
                "unexpected Deathrite frame on {line}"
            );
            if let Some(next) = id {
                if let Some(previous) = transcript.last_decision {
                    if matches!(result, Some(Err(_))) {
                        assert_eq!(
                            next, previous,
                            "refusal changed a Deathrite decision on {line}"
                        );
                    } else {
                        assert!(next > previous, "Deathrite decision ID reused on {line}");
                    }
                }
                transcript.last_decision = Some(next);
            }
            transcript.boundaries.push(BoundaryTranscript {
                state: state.clone(),
                output: format!(
                    "{result:?} chooser={} {offers:?} {trace:?}",
                    state.action_player()
                ),
            });
        }
        let out = &mut transcript.lean;
        if let Some(result) = result {
            write!(out, " {}", u8::from(result.is_ok())).unwrap();
        }
        out.push_str(" [");
        for (player, actions) in offers.into_iter().enumerate() {
            if player != 0 {
                out.push('|');
            }
            let mut offered = Vec::new();
            for action in actions {
                let Action::OrderDeathrite { unit_id } = action else {
                    panic!("unexpected prompt {action:?}")
                };
                offered.push(ids.iter().position(|&id| id == Some(unit_id)).unwrap());
            }
            offered.sort_unstable();
            for id in offered {
                write!(out, "{id}").unwrap();
            }
        }
        out.push(':');
        for hit in trace.drain(..) {
            match hit.hook_kind {
                HookKind::Deathrite if wave => out.push('d'),
                HookKind::Deathrite => write!(
                    out,
                    "{}",
                    NAMES
                        .iter()
                        .position(|&name| name == hit.card.def().name)
                        .unwrap(),
                )
                .unwrap(),
                HookKind::ForcedStep { mover, to } if wave && mover == avatar => {
                    write!(out, "m{}", to.sq).unwrap();
                }
                _ => {}
            }
        }
        out.push(']');
    };
    transcript.lean.push_str(line);
    record(None, &state, &mut trace, &mut transcript);
    for op in ops.as_bytes().chunks_exact(2) {
        let player = digit(op[0]);
        let unit_id = ids
            .get(usize::from(digit(op[1])))
            .copied()
            .flatten()
            .unwrap_or(u16::MAX);
        let result = apply_action_with::<true, _>(
            &mut state,
            player,
            Action::OrderDeathrite { unit_id },
            &registry,
            &mut trace,
        );
        record(Some(result), &state, &mut trace, &mut transcript);
    }
    transcript
}

pub fn run(input: &str) -> String {
    let mut out = String::new();
    for line in input.lines() {
        let trace = play(line);
        #[cfg(feature = "ecs-replay")]
        {
            use sorcery_engine::ecs::snapshot::{capture, first_difference};

            let repeated = play(line);
            assert_eq!(trace.boundaries.len(), repeated.boundaries.len(), "{line}");
            for (step, (expected, actual)) in trace
                .boundaries
                .iter()
                .zip(&repeated.boundaries)
                .enumerate()
            {
                assert_eq!(expected.output, actual.output, "{line} at boundary {step}");
                if let Some(diff) =
                    first_difference(&capture(&expected.state), &capture(&actual.state))
                {
                    panic!(
                        "non-deterministic Frames replay on {line} at boundary {step}: {diff:?}"
                    );
                }
            }
        }
        writeln!(out, "{}", trace.lean).unwrap();
    }
    out
}
