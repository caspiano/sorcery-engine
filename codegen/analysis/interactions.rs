//! Generate combat cases from typed mover and site contracts. Exercise the
//! actual response window, including a control unit that never leaves.
use super::*;
mod aim;
mod choice_commit;
mod power_control;
use crate::catalog::battle_rule::{bind, ops::BattleRule};
use crate::declarations::{SITE_TRIGGER_RULES, SiteTriggerSpec, departure::Departure};
use sorcery_engine::{
    StaticScriptRegistry,
    actions::expand_actions_with,
    cards::card_by_name,
    effects::{HookKind, summon_token_at},
    engine::{Action, CastSource, DeckSpec, ResponseTarget, apply_action_with, create_game_in_format},
    grid::{Loc, Region},
    state::{GameFormat, GameState, Phase, Site},
};

#[test]
fn combat_moves_settle_all_departure_policies() {
    let (cards, report) = catalogue_report();
    let mut cases = 0;
    for mover in cards
        .iter()
        .filter(|c| matches!(bind(c), Some((_, BattleRule::MoveAttackedAllyAdjacent))))
    {
        let movement = report.emitters[&Event::Move]
            .iter()
            .map(|k| &report.occurrences[k])
            .find(|o| o.ability.card == mover.name)
            .expect("missing movement contract");
        for &(kind, text, rule) in SITE_TRIGGER_RULES {
            let SiteTriggerSpec::Departure(op) = rule else {
                continue;
            };
            for site in cards.iter().filter(|c| c.kind == kind && c.text == text) {
                let departure = report.listeners[&Event::Move]
                    .iter()
                    .map(|k| &report.occurrences[k])
                    .find(|o| o.ability.card == site.name)
                    .expect("missing departure contract");
                run(
                    &mover.name,
                    &site.name,
                    op,
                    &movement.effects,
                    &departure.effects,
                );
                cases += 1;
            }
        }
    }
    assert!(cases >= 2, "lost combat or site rule coverage");
}

fn main_phase_realm(deck: impl Fn() -> DeckSpec, seed: u32, site: &str) -> GameState {
    let mut state = create_game_in_format([deck(), deck()], seed, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    let card = card_by_name(site).unwrap();
    for (sq, slot) in state.sites.iter_mut().enumerate() {
        *slot = Some(Site::played(card, 0, sq as u8));
    }
    state
}

fn run(spell: &str, site: &str, op: Departure, movement: &Effects, departure: &Effects) {
    let card = |s: &str| card_by_name(s).unwrap();
    let deck = || DeckSpec {
        avatar: card("Waveshaper"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    };
    let mut state = create_game_in_format([deck(), deck()], 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    for sq in [5, 6, 7] {
        state.sites[sq] = Some(Site::played(
            card(if sq == 6 { site } else { "Stream" }),
            1,
            sq as u8,
        ));
    }
    let [attacker, target, staying] = [0, 1, 1]
        .map(|p| summon_token_at(&mut state, "Polar Bears", p, 6, Region::Surface).unwrap());
    for id in [attacker, target, staying] {
        let i = state.unit_index(id).unwrap();
        state.units[i].entered_turn = 1;
        state.units[i].disabled = id != attacker && op == Departure::ExpireDisables;
    }
    state.sites[6].as_mut().unwrap().ward = op == Departure::TransferWard;
    let before = state.units[state.unit_index(target).unwrap()];
    let caster_id = state.players[1].avatar_unit_id;
    state.players[1].hand.push(card(spell));
    let registry = StaticScriptRegistry::build();
    for (p, action) in [
        (
            0,
            Action::AttackUnit {
                attacker_id: attacker,
                target_id: target,
            },
        ),
        (
            1,
            Action::CastResponse {
                source: CastSource::Hand(0),
                caster_id,
                target: ResponseTarget::AttackedAlly,
            },
        ),
        (
            1,
            Action::Evade {
                dest: Some(Loc {
                    sq: 7,
                    region: Region::Surface,
                }),
            },
        ),
    ] {
        assert!(
            expand_actions_with(&state, p, &registry).contains(&action),
            "{spell} / {site}: {action:?}"
        );
        apply_action_with::<false, _>(&mut state, p, action, &registry, &mut vec![]).unwrap();
    }
    let [moved, other] = [target, staying].map(|id| state.units[state.unit_index(id).unwrap()]);
    let loc = |u: &sorcery_engine::state::Unit| Loc {
        sq: u.sq,
        region: u.region,
    };
    check_movement(
        movement,
        loc(&before),
        loc(&moved),
        loc(&before) != loc(&moved),
    );
    if moved.is_disabled() != before.is_disabled() {
        assert!(
            departure.writes.contains(&Resource::Disabled),
            "undeclared disable transition"
        );
    }
    if moved.ward != before.ward {
        assert!(
            departure.writes.contains(&Resource::Ward),
            "undeclared ward transition"
        );
    }
    assert_eq!((moved.sq, other.sq), (7, 6));
    match op {
        Departure::ExpireDisables => assert!(!moved.is_disabled() && other.is_disabled()),
        Departure::TransferWard => {
            assert!(moved.ward && !other.ward && !state.sites[6].unwrap().ward)
        }
    }
}

// Compare only changes attributable to this action. Other hooks can settle
// deaths or transfer the pending spell after the drag.
fn check_movement(effects: &Effects, before: Loc, after: Loc, moved: bool) {
    if before.region != after.region {
        assert!(
            effects.writes.contains(&Resource::Region),
            "undeclared depth change"
        );
    }
    if before.sq != after.sq {
        assert!(
            effects.writes.contains(&Resource::Location),
            "undeclared relocation"
        );
    }
    if moved {
        assert!(effects.emits.contains(&Event::Move), "undeclared Move");
    }
}

#[test]
#[should_panic(expected = "undeclared Move")]
fn missing_emission_is_detected_even_when_region_is_declared() {
    let mut effects = Effects::default();
    effects.writes.insert(Resource::Region);
    check_movement(
        &effects,
        Loc {
            sq: 6,
            region: Region::Surface,
        },
        Loc {
            sq: 6,
            region: Region::Underwater,
        },
        true,
    );
}

#[test]
fn nested_drag_matches_the_declared_mutation_and_event() {
    let (_, report) = catalogue_report();
    let contract = &report.occurrences["Unland Eel#Trigger/0"].effects;
    assert!(contract.choice && contract.listens.contains(&Event::Move));
    let card = |s: &str| card_by_name(s).unwrap();
    let deck = || DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    };
    let mut s = main_phase_realm(deck, 23, "Pond");
    s.gain_mana(0, 20);
    let [first, second, third] = [1, 0, 1]
        .map(|seat| summon_token_at(&mut s, "Unland Eel", seat, 6, Region::Surface).unwrap());
    let registry = StaticScriptRegistry::build();
    let apply = |s: &mut GameState, seat, action| {
        assert!(
            expand_actions_with(s, seat, &registry).contains(&action),
            "{action:?}"
        );
        let mut trace = vec![];
        apply_action_with::<true, _>(s, seat, action, &registry, &mut trace).unwrap();
        trace
    };
    s.players[0].hand.push(card("Drown"));
    let caster_id = s.players[0].avatar_unit_id;
    apply(
        &mut s,
        0,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: None,
            target_unit: Some(first),
        },
    );
    let location = |s: &GameState, id| {
        let u = &s.units[s.unit_index(id).unwrap()];
        Loc {
            sq: u.sq,
            region: u.region,
        }
    };
    for (seat, eel_id, target) in [(1, first, second), (0, second, third)] {
        let before = location(&s, target);
        let mut declined = s.clone();
        let trace = apply(
            &mut declined,
            seat,
            Action::ChooseDrag {
                source_id: eel_id,
                unit_id: None,
            },
        );
        assert_eq!(location(&declined, target), before);
        assert!(
            !trace
                .iter()
                .any(|hit| matches!(hit.hook_kind, HookKind::ForcedMove { .. }))
        );
        let action = Action::ChooseDrag {
            source_id: eel_id,
            unit_id: Some(target),
        };
        let mut replay = s.clone();
        let trace = apply(&mut s, seat, action);
        apply(&mut replay, seat, action);
        assert_eq!(format!("{s:?}"), format!("{replay:?}"));
        let after = location(&s, target);
        let moved=trace.iter().any(|hit| matches!(hit.hook_kind,HookKind::ForcedMove{mover,to} if mover==target && to==after));
        assert!(moved && after.region == Region::Underwater);
        check_movement(contract, before, after, moved);
    }
    assert!(s.players[0].cemetery.contains(&card("Drown")));
}

#[test]
fn water_pull_paths_match_resolution_after_a_cast_reaction() {
    use catalog::flow::{Condition::*, Outcome};
    use sorcery_engine::engine::DeckChoice;
    let (_, report) = catalogue_report();
    let flow = report.plans["Riptide#Cast/0"].flow.as_ref().unwrap();
    let card = |name| card_by_name(name).unwrap();
    let deck = || DeckSpec {
        avatar: card("Elementalist"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    };
    let mut state = create_game_in_format([deck(), deck()], 17, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Pond"), 0, sq as u8));
    }
    let caster_id = state.players[0].avatar_unit_id;
    for (player, sq) in [(0, 0), (1, 19)] {
        let i = state.unit_index(state.players[player].avatar_unit_id).unwrap();
        state.units[i].sq = sq;
    }
    state.players[0].hand.push(card("Riptide"));
    state.players[0].spellbook.push(card("Zap!"));
    state.players[0].atlas.push(card("Valley"));
    state.gain_mana(0, 15);
    // A real response suspends the paid spell before its target is checked again.
    let responder = summon_token_at(&mut state, "Sturmgeist", 1, 19, Region::Surface).unwrap();
    let registry = StaticScriptRegistry::build();
    let apply = |s: &mut GameState, player, action| {
        assert!(expand_actions_with(s, player, &registry).contains(&action), "{action:?}");
        apply_action_with::<true, _>(s, player, action, &registry, &mut vec![])
            .unwrap_or_else(|e| panic!("failed for player {player}, {action:?}: {e}"));
    };
    apply(&mut state, 0, Action::CastMagic {
        hand_idx: 0, caster_id, target_sq: Some(12), target_unit: None,
    });
    let steps = expand_actions_with(&state, 1, &registry);
    let mut rubble = Site::played(card("Pond"), 0, 12);
    rubble.is_rubble = true;
    let original = state.sites[12];
    assert_eq!(flow.paths.len(), 3);
    for (site, adjacent, condition) in [
        (None, true, InvalidTarget),
        (Some(rubble), true, InvalidTarget),
        (Some(Site::played(card("Valley"), 0, 12)), false, InvalidTarget),
        (original, false, NoEligibleUnit),
        (original, true, PullAttempted),
    ] {
        let mut s = state.clone();
        s.sites[12] = site;
        // Select a legal response which does or does not move the reacting
        // unit next to the water. The route via 18 relies on square 12
        // existing, so use the independent diagonal route after removal.
        let step = steps.iter().copied().find(|action| matches!(action,
            Action::ChooseStep { dest: Some(dest) }
                if (sorcery_engine::grid::manhattan(dest.sq, 12) == 1)
                    == adjacent
        )).expect("cast must pause with both response paths");
        let draw = Action::DrawChoice { deck: DeckChoice::Spellbook };
        let atlas = Action::DrawChoice { deck: DeckChoice::Atlas };
        let pull = |id| Action::ChooseGenesisTarget { id: Some(id), at: None };
        let extra = (condition == PullAttempted).then(|| {
            summon_token_at(&mut s, "Foot Soldier", 0, 7, Region::Surface).unwrap()
        });
        apply(&mut s, 1, step);
        if let Some(other) = extra {
            let offers = expand_actions_with(&s, 0, &registry);
            assert_eq!(offers.len(), 2);
            assert!(offers.contains(&pull(responder)) && offers.contains(&pull(other)));
            assert!(expand_actions_with(&s, 1, &registry).is_empty());
            // A premature draw, a non-candidate and the wrong chooser must all
            // leave the original choice open and the paid spell in escrow.
            for (player, action) in [(0, draw), (0, pull(caster_id)), (1, pull(responder))] {
                assert!(apply_action_with::<true, _>(&mut s, player, action, &registry, &mut vec![]).is_err());
                assert_eq!(expand_actions_with(&s, 0, &registry), offers);
                assert!(s.players[0].cemetery.is_empty());
                assert_ne!(s.units[s.unit_index(responder).unwrap()].sq, 12);
            }
            apply(&mut s, 0, pull(responder));
            assert_eq!(s.units[s.unit_index(responder).unwrap()].sq, 12);
            assert_eq!(s.units[s.unit_index(other).unwrap()].sq, 7);
            assert!(report.occurrences["Riptide#Cast/0"].effects.forced_step);
        }
        let prediction = flow.paths.iter().find(|path| path.when == condition).unwrap();
        let offers = expand_actions_with(&s, 0, &registry);
        match prediction.outcome {
            Outcome::Cancel => {
                assert_eq!(condition, InvalidTarget);
                assert!(!offers.contains(&draw) && !offers.contains(&atlas));
                assert!(!s.has_pending_response());
            }
            Outcome::Continue(key) => {
                assert_ne!(condition, InvalidTarget);
                assert_eq!(offers, [draw, atlas]);
                assert!(report.occurrences[&format!("Riptide#{key}")].effects.emits.contains(&Event::Draw));
                apply(&mut s, 0, draw);
                assert!(s.players[0].hand.contains(&card("Zap!")));
                assert!(!s.has_pending_response());
            }
            other => panic!("unexpected pull outcome {other:?}"),
        }
        assert_eq!(s.players[0].cemetery.as_slice(), [card("Riptide")]);
    }
}

#[test]
fn queries_resolve_printed_names_symbols_and_scoped_occurrences() {
    use serde_json::json;
    let (cards, report) = catalogue_report();
    let explain = |input: &str| {
        let (i, key) = report.select(&cards, input).unwrap();
        report.explain_bound(&cards[i], &catalog::instructions(&cards[i]), key)
    };
    let impact = |input: &str| {
        let (i, key) = report.select(&cards, input).unwrap();
        report.impact(&cards[i], key)
    };
    for suffix in ["", "#StartOfTurn/1"] {
        let name = format!("Dream-Quest{suffix}");
        let symbol = format!("DreamQuest{suffix}");
        assert_eq!(explain(&name), explain(&symbol));
        assert_eq!(impact(&name), impact(&symbol));
    }
    let selected = impact("DreamQuest#StartOfTurn/1");
    assert_eq!(selected.as_object().unwrap().len(), 1);
    assert!(selected["Dream-Quest#StartOfTurn/1"].is_object());
    // The characteristics row is still queryable, even with no printed instructions.
    assert!(impact("AmazonWarriors")["Amazon Warriors#-"].is_object());
    assert_eq!(impact("AmazonWarriors"), impact("Amazon Warriors#-"));

    let wizard = explain("ApprenticeWizard#Genesis/1");
    let keys = json!(["Genesis/0", "Genesis/1"]);
    assert_eq!(wizard["selected_key"], "Genesis/1");
    assert_eq!(wizard["instructions"].as_array().unwrap().len(), 1);
    assert_eq!(wizard["instructions"][0]["key"], "Genesis/1");
    assert_eq!(wizard["executions"][0]["keys"], keys);
    assert_eq!(wizard["declaration"]["text_derived_keys"], keys);
    assert_eq!(wizard["declaration"]["keywords"], json!(["Spellcaster"]));
    assert_eq!(wizard["declaration"]["mode"], "from_text");
    assert_eq!(wizard["declaration"]["file"], "codegen/dsl/cards/minion.rs");
    assert_eq!(wizard["declaration"]["symbol"], "ApprenticeWizard");

    let avatar = explain("Duplicator#Activated/0");
    assert_eq!(avatar["instructions"][0]["binding"], "avatar_site_action");
    assert_eq!(avatar["declaration"]["text_derived_keys"], json!(["Activated/0"]));
    assert_eq!(avatar["declaration"]["declarations"][1]["explicit_keys"], json!([]));
    assert_eq!(explain("DreamQuest#Cast/0")["executions"].as_array().unwrap().len(), 1);

    for (input, hint) in [
        ("Unknown Printing", "--inventory"),
        ("DreamQuest#", "StartOfTurn/1"),
        ("Dream-Quest#Cast/9", "Cast/0"),
        ("AmazonWarriors#Static/0", "no instructions"),
    ] {
        assert!(report.select(&cards, input).unwrap_err().contains(hint), "{input}");
    }
}

#[test]
fn review_snapshots_and_invalid_evidence() {
    use crate::catalog::flow::Outcome;
    use serde_json::{Value, json};

    let (cards, mut report) = catalogue_report();
    let examples: Value = serde_json::from_str(include_str!("../../spec/audit/explanations.json")).unwrap();
    for name in ["Riptide", "Dream-Quest", "Bedrock"] {
        let card = cards.iter().find(|card| card.name == name).unwrap();
        let mut result = report.explain(card);
        for row in result["instructions"].as_array_mut().unwrap() {
            // The baseline analysis separately checks terms and scenario names.
            row.as_object_mut().unwrap().remove("terms");
            row.as_object_mut().unwrap().remove("tests");
        }
        assert_eq!(examples[name], json!({
            "kind": result["kind"],
            "declaration": result["declaration"],
            "selected_key": result["selected_key"],
            "text": result["text"],
            "executions": result["executions"],
            "instructions": result["instructions"],
        }), "review changed explanation for {name}");
    }

    // A site lure requires an eligible minion before activation. It has
    // no draw continuation and no extra cast target.
    let dock = report.plans["Innsmouth Dock#Activated/0"].flow.as_ref().unwrap();
    assert!(dock.target.is_none() && dock.choose.is_some());
    assert!(dock.paths.iter().any(|p| p.outcome == Outcome::Unavailable));
    assert!(!dock.paths.iter().any(|p| matches!(p.outcome, Outcome::Continue(_))));

    let read = "Browse#Cast/1";
    let take = |report: &mut Report, viewer, origin| {
        let flow = report.plans.get_mut(read).unwrap().flow.as_mut().unwrap();
        flow.private_to = viewer;
        flow.inspected_at = origin;
    };
    for (viewer, origin) in [
        (Some(Role::Opponent), Some("Cast/0")),
        (None, Some("Cast/0")),
        (Some(Role::Controller), None),
        (Some(Role::Controller), Some("Cast/1")),
    ] {
        take(&mut report, viewer, origin);
        assert!(std::panic::catch_unwind(|| report.validate_links()).is_err());
    }
    take(&mut report, Some(Role::Controller), Some("Cast/0"));
    report.validate_links();

    let replace_draw = |report: &mut Report, outcome| {
        report.plans.get_mut("Riptide#Cast/1").unwrap().flow.as_mut().unwrap()
            .paths[0].outcome = outcome;
    };
    for target in ["Cast/0", "Cast/1", "Cast/99"] {
        replace_draw(&mut report, Outcome::Continue(target));
        assert!(std::panic::catch_unwind(|| report.validate_links()).is_err());
    }
    replace_draw(&mut report, Outcome::Finish);
    report.validate_links();

    let key = "Bedrock#Static/0";
    let missing = report.plans.remove(key).unwrap();
    assert!(std::panic::catch_unwind(|| report.audit_custom()).is_err());
    report.plans.insert(key.into(), missing);
    report.audit_custom();
    report.occurrences.get_mut(key).unwrap().ability.tests.clear();
    assert!(std::panic::catch_unwind(|| report.audit_custom()).is_err());
}
