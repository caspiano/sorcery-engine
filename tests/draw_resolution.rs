#![cfg(feature = "ecs-replay")]

use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::snapshot::{attempt_for_parity, capture};
use sorcery_engine::effects::{
    EffectCtx, EffectOp, HookKind, NoopRegistry, Who, summon_token_at,
};
use sorcery_engine::engine::{Action, DeckSpec, create_game_in_format};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm(spells: &[CardId]) -> (GameState, [u16; 3]) {
    let deck = || DeckSpec {
        avatar: card("Avatar of Earth"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    };
    let mut state = create_game_in_format(
        [deck(), deck()],
        1,
        0,
        GameFormat::Constructed,
    );
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, slot) in state.sites.iter_mut().enumerate() {
        *slot = Some(Site::played(card("Valley"), 0, sq as u8));
    }
    state.players[0].spellbook.extend(spells.iter().copied());
    let units = [("Bosk Troll", 2), ("Bosk Troll", 4), ("Field Laborers", 4)]
        .map(|(name, sq)| summon_token_at(&mut state, name, 0, sq, Region::Surface).unwrap());
    (state, units)
}

fn chains(state: &mut GameState, player: u8) -> u16 {
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card("Chains of Prometheus"),
        owner: player,
        controller: player,
        sq: 3,
        region: Region::Surface,
        carried_by: None,
        tapped: false,
        facing: 0,
    });
    id
}

fn draw_then_continue(state: &mut GameState) -> Vec<u8> {
    let ctx = EffectCtx {
        source_card: card("Research"),
        source_unit: None,
        controller: 0,
        sq: 2,
        region: Region::Surface,
        target_unit: None,
        target_sq: None,
    };
    let mut trace = Vec::new();
    sorcery_engine::ecs::execute_hook::<true>(
        state,
        &ctx,
        &[
            EffectOp::DrawSpellbook {
                count: 2,
                who: Who::Controller,
            },
            EffectOp::GainMana {
                amount: 2,
                who: Who::Controller,
            },
        ],
        HookKind::Cast,
        &mut trace,
    );
    trace
        .iter()
        .filter(|hit| hit.hook_kind == HookKind::DrawTrigger)
        .map(|hit| hit.controller)
        .collect()
}

fn tap(unit_id: u16) -> Action {
    Action::ChooseUnit { unit_id }
}

#[test]
fn interrupted_draw_refuses_without_mutation_and_resumes_its_caller_once() {
    for spells in [vec![card("Bone Spear"), card("Zap!")], vec![card("Zap!")]] {
        let [first, replay] = [(); 2].map(|()| {
            let (mut state, [first, second, weak]) = realm(&spells);
            chains(&mut state, 1);
            let mana = state.available_mana(0);
            assert_eq!(draw_then_continue(&mut state), [1]);
            assert_eq!(state.players[0].hand.len(), 1);
            assert_eq!(state.players[0].spellbook.len(), spells.len() - 1);
            assert_eq!(state.available_mana(0), mana);
            assert_eq!(
                expand_actions_with(&state, 0, &NoopRegistry),
                [tap(first), tap(second)]
            );
            assert!(expand_actions_with(&state, 1, &NoopRegistry).is_empty());
            let waiting = capture(&state);
            let refusals = [(1, tap(first)), (0, tap(weak))].map(|(player, action)| {
                let receipt = attempt_for_parity(&mut state, 0, player, action, &NoopRegistry);
                assert_eq!(receipt["result"]["variant"], "Refused");
                assert_eq!(capture(&state), waiting);
                receipt
            });
            let branches = [tap(first), tap(second)].map(|choice| {
                let mut branch = state.clone();
                let receipt = attempt_for_parity(&mut branch, 1, 0, choice, &NoopRegistry);
                assert_eq!(receipt["result"]["variant"], "Advanced");
                assert!(!branch.has_pending_response());
                if spells.len() == 2 {
                    assert_eq!(branch.players[0].hand.len(), 2);
                    assert_eq!(branch.available_mana(0), mana + 2);
                    assert_eq!(branch.phase, Phase::Main);
                } else {
                    assert_eq!(branch.players[0].hand.len(), 1);
                    assert_eq!(capture(&branch)["players"][0]["mana_gained"], 0);
                    assert_eq!(branch.phase, Phase::Over);
                    assert_eq!(branch.winner, Some(1));
                }
                let settled = capture(&branch);
                let stale = attempt_for_parity(&mut branch, 2, 0, choice, &NoopRegistry);
                assert_eq!(stale["result"]["variant"], "Refused");
                assert_eq!(capture(&branch), settled);
                [receipt, stale]
            });
            assert_eq!(capture(&state), waiting);
            (refusals, branches)
        });
        assert_eq!(first, replay);
    }
}

#[test]
fn competing_chains_skip_a_departed_source_before_its_turn() {
    for active_leaves in [false, true] {
        let [first, replay] = [(); 2].map(|()| {
            let (mut state, [first, second, weak]) = realm(&[card("Zap!")]);
            let active = chains(&mut state, 0);
            chains(&mut state, 1);
            // The non-active effect resolves first.
            assert_eq!(draw_then_continue(&mut state), [1]);
            assert_eq!(
                expand_actions_with(&state, 0, &NoopRegistry),
                [tap(first), tap(second)]
            );
            let branches = [tap(first), tap(second)].map(|choice| {
                let mut branch = state.clone();
                // Model a nested event removing the unstarted trigger's source.
                if active_leaves {
                    let slot = branch
                        .artifacts
                        .iter()
                        .position(|artifact| artifact.id == active)
                        .unwrap();
                    let departing = branch.artifacts.remove(slot);
                    branch.players[0].banished.push(departing.card);
                }
                let receipt = attempt_for_parity(&mut branch, 0, 0, choice, &NoopRegistry);
                let tapped = |id| branch.units[branch.unit_index(id).unwrap()].tapped;
                assert_eq!(
                    usize::from(tapped(first)) + usize::from(tapped(second)),
                    if active_leaves { 1 } else { 2 }
                );
                assert!(!tapped(weak));
                let trigger_controllers: Vec<_> = receipt["events"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|event| event["kind"]["variant"] == "DrawTrigger")
                    .map(|event| event["source"]["controller"].as_u64().unwrap())
                    .collect();
                assert_eq!(
                    trigger_controllers,
                    if active_leaves { vec![] } else { vec![0] }
                );
                assert_eq!(branch.phase, Phase::Over);
                assert_eq!(capture(&branch)["players"][0]["mana_gained"], 0);
                receipt
            });
            branches
        });
        assert_eq!(first, replay);
    }
}

struct DeathriteDraws;

impl sorcery_engine::effects::ScriptRegistry for DeathriteDraws {
    fn deathrite(&self, card: CardId) -> Option<sorcery_engine::effects::HookFn> {
        match card.def().name {
            "Apprentice Wizard" => Some(|state, ctx| {
                sorcery_engine::ecs::execute_hook::<false>(
                    state,
                    ctx,
                    &[
                        EffectOp::DrawSpellbook {
                            count: 2,
                            who: Who::Controller,
                        },
                        EffectOp::GainMana {
                            amount: 2,
                            who: Who::Controller,
                        },
                    ],
                    HookKind::Deathrite,
                    &mut Vec::new(),
                );
            }),
            "Helpful Hob" => Some(|state, ctx| {
                sorcery_engine::ecs::execute_hook::<false>(
                    state,
                    ctx,
                    &[EffectOp::GainMana {
                        amount: 3,
                        who: Who::Controller,
                    }],
                    HookKind::Deathrite,
                    &mut Vec::new(),
                );
            }),
            _ => None,
        }
    }
}

#[test]
fn competing_draw_triggers_return_to_the_nested_death_wave() {
    use sorcery_engine::effects::deal_damage_to_unit_id;
    use sorcery_engine::engine::check_state_based_with;

    let [first, replay] = [(); 2].map(|()| {
        let (mut state, [first, second, weak]) = realm(&[card("Bone Spear"), card("Zap!")]);
        let other_weak =
            summon_token_at(&mut state, "Field Laborers", 0, 5, Region::Surface).unwrap();
        chains(&mut state, 0);
        chains(&mut state, 1);
        let deaths = [("Apprentice Wizard", 6), ("Helpful Hob", 7)].map(|(name, sq)| {
            let id = summon_token_at(&mut state, name, 0, sq, Region::Surface).unwrap();
            deal_damage_to_unit_id(&mut state, id, 30);
            id
        });
        let mana = state.available_mana(0);
        check_state_based_with::<false, _>(&mut state, &DeathriteDraws, &mut Vec::new());
        let orders = deaths.map(|unit_id| Action::OrderDeathrite { unit_id });
        assert_eq!(expand_actions_with(&state, 0, &DeathriteDraws), orders);
        orders.map(|order| {
            let mut branch = state.clone();
            let start = attempt_for_parity(&mut branch, 0, 0, order, &DeathriteDraws);
            assert_eq!(start["boundary"], "waiting");
            assert_eq!(branch.players[0].hand.len(), 1);
            assert_eq!(
                branch.available_mana(0),
                mana + if order == orders[1] { 3 } else { 0 }
            );
            assert!(branch.players[0].cemetery.is_empty());
            let choices = [tap(first), tap(second)];
            assert_eq!(expand_actions_with(&branch, 0, &DeathriteDraws), choices);
            let ends = choices.map(|choice| {
                let mut branch = branch.clone();
                let second_draw = attempt_for_parity(&mut branch, 1, 0, choice, &DeathriteDraws);
                assert_eq!(second_draw["boundary"], "waiting");
                assert_eq!(branch.players[0].hand.len(), 2);
                let remaining = [tap(weak), tap(other_weak)];
                assert_eq!(expand_actions_with(&branch, 0, &DeathriteDraws), remaining);
                assert!(branch.players[0].cemetery.is_empty());
                let settled = remaining.map(|choice| {
                    let mut branch = branch.clone();
                    let end = attempt_for_parity(&mut branch, 2, 0, choice, &DeathriteDraws);
                    assert_eq!(end["boundary"], "action");
                    assert_eq!(branch.players[0].hand.len(), 2);
                    assert_eq!(branch.players[0].cemetery.len(), 2);
                    assert_eq!(branch.available_mana(0), mana + 5);
                    assert!(deaths.iter().all(|id| branch.unit_index(*id).is_none()));
                    assert!(
                        [first, second, weak, other_weak]
                            .iter()
                            .all(|id| branch.units[branch.unit_index(*id).unwrap()].tapped)
                    );
                    end
                });
                (second_draw, settled)
            });
            (start, ends)
        })
    });
    assert_eq!(first, replay);

}

#[test]
fn queued_draw_followups_wait_behind_nested_random_choice() {
    let [first, replay] = [(); 2].map(|()| {
        let (mut state, [first, second, _]) = realm(
            &["Research", "Fireball", "Zap!", "Bone Spear"].map(card),
        );
        let smaller = [6, 7].map(|sq| {
            summon_token_at(&mut state, "Apprentice Wizard", 0, sq, Region::Surface).unwrap()
        });
        let chains_id = chains(&mut state, 1);
        let harp_id = state.alloc_id();
        state.artifacts.push(Artifact {
            id: harp_id,
            card: card("Golden Harp"),
            owner: 0,
            controller: 0,
            sq: 4,
            region: Region::Surface,
            carried_by: None,
            tapped: false,
            facing: 0,
        });
        summon_token_at(&mut state, "Black Cat", 1, 5, Region::Surface).unwrap();
        let ctx = EffectCtx {
            source_card: card("Vandal Imp"),
            source_unit: None,
            controller: 0,
            sq: 2,
            region: Region::Surface,
            target_unit: None,
            target_sq: None,
        };
        let before = state.available_mana(0);
        let draw = EffectOp::DrawSpellbook {
            count: 1,
            who: Who::Controller,
        };
        for ops in [
            vec![
                draw,
                EffectOp::DestroyRandomArtifact,
                EffectOp::DrawSpellbook {
                    count: 2,
                    who: Who::Controller,
                },
                EffectOp::GainMana {
                    amount: 2,
                    who: Who::Controller,
                },
            ],
            vec![
                draw,
                EffectOp::GainMana {
                    amount: 3,
                    who: Who::Controller,
                },
            ],
        ] {
            sorcery_engine::ecs::execute_hook::<false>(&mut state, &ctx, &ops, HookKind::Cast, &mut Vec::new());
        }
        assert_eq!(state.players[0].hand.len(), 1);
        assert_eq!(state.available_mana(0), before);
        assert_eq!(
            expand_actions_with(&state, 0, &NoopRegistry),
            [tap(first), tap(second)]
        );

        let waiting = attempt_for_parity(&mut state, 0, 0, tap(first), &NoopRegistry);
        assert_eq!(waiting["boundary"], "waiting");
        assert_eq!(state.players[0].hand.len(), 2);
        assert_eq!(state.available_mana(0), before);
        let choose = |outcome| Action::ChooseRandomOutcome { outcome };
        assert_eq!(
            expand_actions_with(&state, 1, &NoopRegistry),
            [choose(chains_id), choose(harp_id)]
        );
        let snapshot = capture(&state);
        let refused = attempt_for_parity(&mut state, 1, 0, choose(chains_id), &NoopRegistry);
        assert_eq!(refused["result"]["variant"], "Refused");
        assert_eq!(capture(&state), snapshot);

        let finished = [chains_id, harp_id].map(|outcome| {
            let mut branch = state.clone();
            let receipt = attempt_for_parity(&mut branch, 2, 1, choose(outcome), &NoopRegistry);
            assert_eq!(branch.players[0].hand.len(), 4);
            let child = if outcome == harp_id {
                assert_eq!(receipt["boundary"], "waiting");
                assert_eq!(branch.available_mana(0), before);
                assert_eq!(
                    expand_actions_with(&branch, 0, &NoopRegistry),
                    smaller.map(tap)
                );
                let result = attempt_for_parity(&mut branch, 3, 0, tap(smaller[0]), &NoopRegistry);
                assert_eq!(result["boundary"], "action");
                Some(result)
            } else {
                assert_eq!(receipt["boundary"], "action");
                None
            };
            assert_eq!(branch.available_mana(0), before + 5);
            assert!(
                branch
                    .artifacts
                    .iter()
                    .all(|artifact| artifact.id != outcome)
            );
            (receipt, child)
        });
        (waiting, refused, finished)
    });
    assert_eq!(first, replay);

}

#[test]
fn iron_maiden_and_chains_nonactive_declares_and_resolves_first() {
    use sorcery_engine::engine::{apply_action_with, draw_spellbook};
    let (mut s, [first, _, _]) = realm(&[card("Lash"), card("Blink"), card("Shrink")]);
    let life = s.avatar_of(0).unwrap().life;
    draw_spellbook(&mut s, 0, 1);
    let mut pair = |player| {
        let chain = chains(&mut s, player);
        let maiden = chains(&mut s, player);
        s.artifacts.last_mut().unwrap().card = card("Iron Maiden");
        [chain, maiden].map(|artifact_id| Action::OrderDrawTrigger {
            artifact_id,
            drawer: 0,
        })
    };
    let active = pair(0);
    let other = pair(1);
    draw_spellbook(&mut s, 0, 1);
    let mut trace = vec![];
    let mut act = |s: &mut GameState, p, a| {
        apply_action_with::<true, _>(s, p, a, &NoopRegistry, &mut trace)
    };
    assert_eq!(expand_actions_with(&s, 1, &NoopRegistry), other);
    let before = capture(&s);
    assert!(act(&mut s, 0, active[0]).is_err());
    assert_eq!(before, capture(&s));
    act(&mut s, 1, other[1]).unwrap();
    assert_eq!(expand_actions_with(&s, 0, &NoopRegistry), active);
    assert_eq!(s.avatar_of(0).unwrap().life, life);
    act(&mut s, 0, active[0]).unwrap();
    assert_eq!(s.avatar_of(0).unwrap().life, life - 2);
    assert_eq!(s.action_player(), 0);
    act(&mut s, 0, tap(first)).unwrap();
    assert_eq!(s.avatar_of(0).unwrap().life, life - 4);
    assert!(!s.has_pending_response());
    let order: Vec<_> = trace
        .iter()
        .filter(|h| matches!(h.hook_kind, HookKind::DrawTrigger))
        .map(|h| (h.controller, h.card.def().name))
        .collect();
    assert_eq!(
        order,
        [
            (1, "Iron Maiden"),
            (1, "Chains of Prometheus"),
            (0, "Chains of Prometheus"),
            (0, "Iron Maiden")
        ]
    );
    s.artifacts.remove(2);
    s.artifacts.remove(0);
    sorcery_engine::engine::apply_action(&mut s, 0, Action::EndTurn).unwrap();
    draw_spellbook(&mut s, 0, 1);
    assert_eq!(s.avatar_of(0).unwrap().life, life - 6);
}

#[test]
fn leyline_henge_counts_other_orthogonal_copies_and_resumes_its_draws() {
    let spells = [card("Bone Spear"), card("Zap!")];
    let (mut state, [first, second, _]) = realm(&spells);
    state.sites[7] = None;
    for (sq, controller) in [(1, 1), (6, 0), (8, 1)] {
        state.sites[sq] = Some(Site::played(card("Leyline Henge"), controller, sq as u8));
    }
    chains(&mut state, 1);
    state.players[0].hand.push(card("Leyline Henge"));
    let play = Action::AvatarPlaySite { hand_idx: 0, sq: 7 };
    assert!(expand_actions_with(&state, 0, &NoopRegistry).contains(&play));
    let receipt = attempt_for_parity(&mut state, 0, 0, play, &NoopRegistry);
    assert_eq!(receipt["result"]["variant"], "Advanced");
    assert_eq!(state.sites[7].unwrap().card, card("Leyline Henge"));
    assert_eq!(state.players[0].hand.as_slice(), [spells[1]]);
    assert_eq!(
        expand_actions_with(&state, 0, &NoopRegistry),
        [tap(first), tap(second)]
    );

    let receipt = attempt_for_parity(&mut state, 1, 0, tap(first), &NoopRegistry);
    assert_eq!(receipt["result"]["variant"], "Advanced");
    assert_eq!(state.players[0].hand.as_slice(), [spells[1], spells[0]]);
    assert_eq!(state.phase, Phase::Main);
    assert!(!state.has_pending_response());
    assert!(state.units[state.unit_index(second).unwrap()].tapped);
}

#[test]
fn primordial_spring_compares_control_after_its_site_enters() {
    let atlas = [card("Spire"), card("Pond"), card("Wasteland")];
    for opposing_site_count in [2, 3] {
        let (mut state, _) = realm(&[]);
        state.sites = [None; 20];
        state.sites[2] = Some(Site::played(card("Valley"), 0, 2));
        for sq in 15..15 + opposing_site_count {
            state.sites[sq as usize] = Some(Site::played(card("Valley"), 1, sq as u8));
        }
        let avatar = state.unit_index(state.players[0].avatar_unit_id).unwrap();
        state.units[avatar].sq = 2;
        let other_avatar = state.unit_index(state.players[1].avatar_unit_id).unwrap();
        state.units[other_avatar].sq = 15;
        for sq in [4, 9] {
            let mut rubble = Site::played(card("Rubble"), 0, sq);
            rubble.is_rubble = true;
            state.sites[usize::from(sq)] = Some(rubble);
        }
        state.players[0].atlas.extend(atlas);
        state.players[0].hand.push(card("Primordial Spring"));
        let play = Action::AvatarPlaySite { hand_idx: 0, sq: 3 };
        assert!(expand_actions_with(&state, 0, &NoopRegistry).contains(&play));
        let receipt = attempt_for_parity(&mut state, 0, 0, play, &NoopRegistry);
        assert_eq!(receipt["result"]["variant"], "Advanced");
        assert_eq!(state.site_owner_mask(0).count_ones(), 2);
        assert_eq!(state.site_owner_mask(1).count_ones(), opposing_site_count);
        assert_eq!(state.sites[3].unwrap().card, card("Primordial Spring"));
        if opposing_site_count == 2 {
            assert!(state.players[0].hand.is_empty());
            assert_eq!(state.players[0].atlas.as_slice(), atlas);
        } else {
            assert_eq!(
                state.players[0].hand.as_slice(),
                [atlas[2], atlas[1], atlas[0]]
            );
            assert!(state.players[0].atlas.is_empty());
        }
        assert_eq!(state.phase, Phase::Main);
    }
}

#[test]
fn stargazer_draws_once_per_void_minion_across_controllers_and_regions() {
    let spells = [card("Bone Spear"), card("Zap!")];
    let (mut state, _) = realm(&spells);
    for sq in [2, 3] {
        state.sites[sq] = Some(Site::played(card("Spire"), 0, sq as u8));
    }
    state.sites[7] = None;
    state.sites[8] = None;
    state.sites[12] = Some(Site::played(card("The Void"), 1, 12));
    summon_token_at(&mut state, "Ophanim", 0, 7, Region::Void).unwrap();
    let overlap =
        summon_token_at(&mut state, "Gibbous Nightgaunts", 1, 12, Region::Surface).unwrap();
    assert_eq!(
        state.units[state.unit_index(overlap).unwrap()].region,
        Region::Surface
    );
    let other_avatar = state.unit_index(state.players[1].avatar_unit_id).unwrap();
    state.units[other_avatar].sq = 8;
    state.units[other_avatar].region = Region::Void;
    state.players[0].hand.push(card("Stargazer"));
    let cast = Action::CastMinion {
        hand_idx: 0,
        sq: 2,
        region: Region::Surface,
    };
    assert!(expand_actions_with(&state, 0, &NoopRegistry).contains(&cast));
    let receipt = attempt_for_parity(&mut state, 0, 0, cast, &NoopRegistry);
    assert_eq!(receipt["result"]["variant"], "Advanced");
    assert_eq!(state.players[0].hand.as_slice(), [spells[1], spells[0]]);
    assert_eq!(state.phase, Phase::Main);
}

#[test]
fn compiled_draws_preserve_pile_order_and_trigger_once_per_card() {
    use sorcery_engine::generated_effects::CARD_IR;
    use HookKind::{Cast, Deathrite, Genesis};
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Transfer { Spell, Site, Mill }
    use Transfer::*;

    // Expected transfers come from the printed clauses, independent of the emitted operations.
    let spells = ["Lash", "Blink", "Shrink", "Research"].map(card);
    let sites = ["Valley", "Pond", "Stream", "Bog"].map(card);
    for (name, hook, transfer, count) in [
        ("Apprentice Wizard", Genesis, Spell, 1),
        ("Wizard's Den", Genesis, Spell, 1),
        ("Grandmaster Wizard", Genesis, Spell, 3),
        ("Research", Cast, Spell, 2),
        ("Kettletop Leprechaun", Deathrite, Site, 1),
        ("Land Surveyor", Genesis, Site, 1),
        ("Chart", Cast, Site, 2),
        ("Tithe", Cast, Site, 3),
        ("Shallow Grave", Genesis, Mill, 2),
    ] {
        let source_card = card(name);
        let program = &CARD_IR[source_card.0 as usize];
        let ops = match hook {
            Cast => program.on_cast,
            Genesis => program.genesis,
            Deathrite => program.deathrite,
            _ => unreachable!(),
        };
        for controller in [0, 1] {
            for available in 0..=4 {
                let case = format!("{name}, seat {controller}, available {available}");
                let (mut state, _) = realm(&[]);
                let sq = state.avatar_of(controller).unwrap().sq;
                let life = state.avatar_of(controller).unwrap().life;
                let index = usize::from(controller);
                let site_count = if transfer == Site { available } else { sites.len() };
                let spell_count = if transfer == Site { spells.len() } else { available };
                state.players[index].atlas.extend_from_slice(&sites[..site_count]);
                state.players[index].spellbook.extend_from_slice(&spells[..spell_count]);
                let ctx = EffectCtx {
                    source_card, controller, sq, source_unit: None, region: Region::Surface,
                    target_unit: None, target_sq: None,
                };
                let taken = available.min(count);
                let pile = if transfer == Site { sites } else { spells };
                let expected: Vec<_> = pile[..available].iter().rev().take(taken).copied().collect();
                for with_maiden in [false, true] {
                    let mut state = state.clone();
                    let case = format!("{case}, Iron Maiden {with_maiden}");
                    if with_maiden {
                        let id = state.alloc_id();
                        state.artifacts.push(Artifact {
                            id, card: card("Iron Maiden"), owner: 1 - controller, controller: 1 - controller,
                            sq, region: Region::Surface, carried_by: None, tapped: false, facing: 0,
                        });
                    }
                    let mut trace = Vec::new();
                    sorcery_engine::ecs::execute_hook::<true>(&mut state, &ctx, ops, hook, &mut trace);

                    let player = &state.players[index];
                    let draws = if transfer == Mill { 0 } else { taken };
                    assert_eq!(player.hand, expected[..draws], "{case}");
                    assert_eq!(player.cemetery.as_slice(), &expected[draws..], "{case}");
                    let atlas_taken = if transfer == Site { taken } else { 0 };
                    assert_eq!(player.atlas.as_slice(), &sites[..site_count - atlas_taken], "{case}");
                    assert_eq!(player.spellbook.as_slice(), &spells[..spell_count - (taken - atlas_taken)], "{case}");
                    let hits = if with_maiden { draws } else { 0 };
                    let loss = (hits * (hits + 1) / 2) as i16;
                    assert_eq!(state.avatar_of(controller).unwrap().life, life - loss, "{case}");
                    let triggers = trace.iter().filter(|hit| matches!(hit.hook_kind, HookKind::DrawTrigger)).count();
                    assert_eq!(triggers, hits, "{case}");
                    let exhausted = transfer != Mill && available < count;
                    assert_eq!(state.decked_out, exhausted, "{case}");
                    assert_eq!(state.winner, exhausted.then_some(1 - controller), "{case}");
                }
            }
        }
    }
}
