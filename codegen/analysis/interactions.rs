//! Generate combat cases from typed mover and site contracts. Exercise the
//! actual response window, including a control unit that never leaves.
use super::*;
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

fn catalogue_report() -> (Vec<Card>, Report) {
    let mut cards = crate::catalogue();
    crate::declarations::apply_printing_corrections(&mut cards);
    let ids = cards
        .iter()
        .enumerate()
        .map(|(i, c)| (c.name.as_str(), i))
        .collect();
    let slots = catalog::bind_cards(&cards);
    let (_, _, ev) = crate::effects::emit_with_evidence(&cards, &ids, &slots);
    let report = compile(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        &cards,
        &slots,
        &ev,
        None,
    );
    (cards, report)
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
    let mut s = create_game_in_format([deck(), deck()], 23, 0, GameFormat::Constructed);
    s.phase = Phase::Main;
    s.turn = 3;
    for (sq, site) in s.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Pond"), 0, sq as u8));
    }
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
