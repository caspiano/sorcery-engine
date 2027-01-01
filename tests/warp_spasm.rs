use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{HookKind, NoopRegistry, summon_token_at};
use sorcery_engine::engine::{
    Action, DeckSpec, Picks, apply_action_without_hooks, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site, Unit};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let deck = || DeckSpec {
        collection: vec![],
        avatar: card("Avatar of Earth"),
        spellbook: vec![],
        atlas: vec![],
    };
    let mut s = create_game_in_format(
        [deck(), deck()],
        1,
        0,
        GameFormat::Constructed,
    );
    s.phase = Phase::Main;
    s.turn = 3;
    for (sq, site) in s.sites.iter_mut().enumerate() {
        *site = Some(Site::played(
            card(if sq < 8 { "Arid Desert" } else { "Valley" }),
            0,
            sq as u8,
        ));
    }
    s
}

fn minion(s: &mut GameState, name: &str, owner: u8, sq: u8) -> u16 {
    summon_token_at(s, name, owner, sq, Region::Surface).unwrap()
}
fn unit(s: &GameState, id: u16) -> &Unit {
    &s.units[s.unit_index(id).unwrap()]
}

fn cast(s: &mut GameState, name: &str) {
    s.players[0].hand.push(card(name));
    let action = Action::CastMagic {
        hand_idx: 0,
        caster_id: s.players[0].avatar_unit_id,
        target_sq: None,
        target_unit: None,
    };
    assert!(expand_actions_with(s, 0, &NoopRegistry).contains(&action));
    apply_action_without_hooks(s, 0, action).unwrap();
}

fn warp(s: &mut GameState, unit_id: u16) {
    cast(s, "Warp Spasm");
    apply_action_without_hooks(s, 0, Action::ChooseUnit { unit_id }).unwrap();
}

#[test]
fn warp_chooses_after_payment_multiplies_last_and_expires_even_if_death_is_prevented() {
    let mut s = realm();
    let troll = minion(&mut s, "Bosk Troll", 0, 7);
    let enemy = minion(&mut s, "Skeleton", 1, 7);
    let avatar = s.players[0].avatar_unit_id;
    let mana = s.available_mana(0);
    cast(&mut s, "Warp Spasm");
    assert_eq!(s.available_mana(0), mana - 3);
    let pick = |unit_id| Action::ChooseUnit { unit_id };
    assert_eq!(
        expand_actions_with(&s, 0, &NoopRegistry).as_slice(),
        [pick(troll)]
    );
    assert!(expand_actions_with(&s, 1, &NoopRegistry).is_empty());
    let before = format!("{s:?}");
    for (player, id) in [(0, enemy), (0, avatar), (1, enemy), (1, troll)] {
        assert!(apply_action_without_hooks(&mut s, player, pick(id)).is_err());
    }
    assert_eq!(before, format!("{s:?}"));
    apply_action_without_hooks(&mut s, 0, pick(troll)).unwrap();
    assert_eq!(s.players[0].cemetery.as_slice(), [card("Warp Spasm")]);
    cast(&mut s, "Overpower");
    apply_action_without_hooks(&mut s, 0, Action::ChooseUnit { unit_id: troll }).unwrap();
    assert_eq!(s.unit_attack(unit(&s, troll)), 10);
    assert_eq!(s.unit_defence(unit(&s, troll)), 10);
    let mut branch = s.clone();
    let index = s.unit_index(troll).unwrap();
    s.units[index].ward = true;
    apply_action_without_hooks(&mut s, 0, Action::EndTurn).unwrap();
    assert!(!unit(&s, troll).ward);
    assert_eq!(s.unit_attack(unit(&s, troll)), 3);
    apply_action_without_hooks(&mut branch, 0, Action::EndTurn).unwrap();
    assert!(branch.unit_index(troll).is_none());
}

fn attack(victim: &str, copies: usize) -> (GameState, u16, u16, usize) {
    let mut s = realm();
    let attacker_id = minion(&mut s, "Bosk Troll", 0, 7);
    let index = s.unit_index(attacker_id).unwrap();
    s.units[index].entered_turn = 1;
    let target_id = minion(&mut s, victim, 1, 7);
    for _ in 0..copies {
        warp(&mut s, attacker_id);
    }
    let mut trace = vec![];
    let attack = Action::AttackUnit {
        attacker_id,
        target_id,
    };
    assert!(expand_actions_with(&s, 0, &NoopRegistry).contains(&attack));
    apply_action_with::<true, _>(&mut s, 0, attack, &NoopRegistry, &mut trace).unwrap();
    let kills=trace.iter().filter(|hit|matches!(hit.hook_kind,HookKind::KillTrigger{victim_id,..} if victim_id==target_id)).count();
    (s, attacker_id, target_id, kills)
}

#[test]
fn only_an_attack_that_marks_a_victim_for_death_untaps() {
    let (s, troll, victim, kills) = attack("Skeleton", 1);
    assert_eq!(kills, 1);
    assert!(s.unit_index(victim).is_none());
    assert!(!unit(&s, troll).tapped);
    let (s, troll, cat, kills) = attack("Black Cat", 1);
    assert_eq!(kills, 0);
    assert_eq!(unit(&s, cat).lives_spent(), 1);
    assert!(unit(&s, troll).tapped);
}

#[test]
fn kill_and_delayed_triggers_keep_spell_occurrences_distinct_across_clones() {
    let (s, troll, victim, kills) = attack("Skeleton", 2);
    assert_eq!(kills, 0);
    assert!(unit(&s, troll).tapped);
    let choices = expand_actions_with(&s, 0, &NoopRegistry);
    assert_eq!(choices.len(), 2);
    assert_ne!(choices[0], choices[1]);
    for &choice in &choices {
        let Action::OrderKillTrigger {
            source_id,
            victim_id,
        } = choice
        else {
            panic!("{choice:?}")
        };
        assert_eq!(victim_id, victim);
        let mut branch = s.clone();
        assert!(apply_action_without_hooks(&mut branch, 1, choice).is_err());
        assert!(
            apply_action_without_hooks(
                &mut branch,
                0,
                Action::OrderKillTrigger {
                    source_id,
                    victim_id: troll
                }
            )
            .is_err()
        );
        let mut trace = vec![];
        apply_action_with::<true, _>(&mut branch, 0, choice, &NoopRegistry, &mut trace)
            .unwrap();
        let ids: Vec<_> = trace
            .iter()
            .filter_map(|hit| match hit.hook_kind {
                HookKind::KillTrigger { source_id, .. } => Some(source_id),
                _ => None,
            })
            .collect();
        assert_eq!(ids.len(), 2);
        assert_eq!(ids[0], source_id);
        assert!(!unit(&branch, troll).tapped);
        assert!(branch.unit_index(victim).is_none());
        apply_action_without_hooks(&mut branch, 0, Action::EndTurn).unwrap();
        let end = Action::OrderEndTrigger { source_id };
        assert!(expand_actions_with(&branch, 0, &NoopRegistry).contains(&end));
        apply_action_without_hooks(&mut branch, 0, end).unwrap();
        assert!(branch.unit_index(troll).is_none());
    }
}

#[test]
fn a_kill_and_a_deathrite_share_the_same_declaration_window() {
    use sorcery_engine::effects::{HookFn, NativeDeathrite, ScriptRegistry};
    use sorcery_engine::StaticScriptRegistry;
    struct Probe(StaticScriptRegistry);
    impl ScriptRegistry for Probe {
        fn native_deathrite(&self, card: CardId) -> Option<NativeDeathrite> {
            self.0.native_deathrite(card)
        }

        fn deathrite(&self, card: CardId) -> Option<HookFn> {
            if card.def().name == "Bosk Troll" {
                Some(|_, _| {})
            } else {
                self.0.deathrite(card)
            }
        }
    }
    let registry = Probe(StaticScriptRegistry::build());
    let mut s = realm();
    let attacker_id = minion(&mut s, "Bosk Troll", 0, 7);
    let target_id = minion(&mut s, "The Ninth Legion", 1, 7);
    let slot = s.unit_index(attacker_id).unwrap();
    s.units[slot].entered_turn = 1;
    warp(&mut s, attacker_id);
    let attack = Action::AttackUnit {
        attacker_id,
        target_id,
    };
    apply_action_with::<true, _>(&mut s, 0, attack, &registry, &mut vec![]).unwrap();
    let choices = expand_actions_with(&s, 0, &registry);
    assert_eq!(choices.len(), 2, "{choices:?}");
    assert!(choices.contains(&Action::OrderDeathrite {
        unit_id: attacker_id
    }));
    assert!(choices.iter().any(
        |a| matches!(a, Action::OrderKillTrigger { victim_id, .. } if *victim_id == target_id)
    ));
    for &first in &choices {
        let mut branch = s.clone();
        let mut trace = vec![];
        apply_action_with::<true, _>(&mut branch, 0, first, &registry, &mut trace).unwrap();
        let fired: Vec<_> = trace
            .iter()
            .filter_map(|hit| match hit.hook_kind {
                HookKind::Deathrite => Some((hit.controller, true)),
                HookKind::KillTrigger { .. } => Some((hit.controller, false)),
                _ => None,
            })
            .collect();
        let death_first = matches!(first, Action::OrderDeathrite { .. });
        // The opposing Legion resolves first. The attacker chooses
        // the relative order of its two remaining triggers.
        assert!(branch.players[1].hand.contains(&card("The Ninth Legion")));
        assert_eq!(fired, [(1, true), (0, death_first), (0, !death_first)]);
        assert!(
            branch.unit_index(attacker_id).is_none() && branch.unit_index(target_id).is_none()
        );
    }
}

#[test]
fn a_warp_without_an_available_occurrence_is_rejected_before_payment() {
    let mut s = realm();
    minion(&mut s, "Bosk Troll", 0, 7);
    s.players[0].hand.push(card("Warp Spasm"));
    s.next_id = 0;
    let action = Action::CastMagic {
        hand_idx: 0,
        caster_id: s.players[0].avatar_unit_id,
        target_sq: None,
        target_unit: None,
    };
    let before = format!("{s:?}");
    assert!(!expand_actions_with(&s, 0, &NoopRegistry).contains(&action));
    assert!(apply_action_without_hooks(&mut s, 0, action).is_err());
    assert_eq!(before, format!("{s:?}"));
}

#[test]
fn end_trigger_waits_for_defense_then_kill_order_before_delayed_deaths() {
    use sorcery_engine::effects::{EffectCtx, HookFn, ScriptRegistry};
    struct EndAttack;
    fn attack(s: &mut GameState, ctx: &EffectCtx) {
        let attacker_id = ctx.source_unit.unwrap();
        let target_id = s
            .units
            .iter()
            .find(|u| u.card == card("Skeleton"))
            .unwrap()
            .id;
        apply_action_with::<false, _>(
            s,
            0,
            Action::AttackUnit {
                attacker_id,
                target_id,
            },
            &EndAttack,
            &mut vec![],
        )
        .unwrap();
    }
    impl ScriptRegistry for EndAttack {
        fn end_of_turn(&self, source: CardId) -> Option<HookFn> {
            (source == card("Bosk Troll")).then_some(attack)
        }
    }
    let mut s = realm();
    let troll = minion(&mut s, "Bosk Troll", 0, 7);
    let index = s.unit_index(troll).unwrap();
    s.units[index].entered_turn = 1;
    let victim = minion(&mut s, "Skeleton", 1, 7);
    let defender = minion(&mut s, "Foot Soldier", 1, 8);
    let slot = s.unit_index(defender).unwrap();
    s.units[slot].entered_turn = 1;
    warp(&mut s, troll);
    warp(&mut s, troll);
    let act = |s: &mut GameState, p, a| {
        apply_action_with::<false, _>(s, p, a, &EndAttack, &mut vec![])
    };
    act(&mut s, 0, Action::EndTurn).unwrap();
    act(&mut s, 0, Action::OrderEndTrigger { source_id: troll }).unwrap();
    let second = expand_actions_with(&s, 0, &EndAttack)[0];
    act(&mut s, 0, second).unwrap();
    let decline = Action::Defend { units: Picks::NONE };
    let choices = expand_actions_with(&s, 1, &EndAttack);
    assert!(choices.contains(&decline), "{choices:?}");
    let before = format!("{s:?}");
    assert!(act(&mut s, 0, decline).is_err());
    assert_eq!(before, format!("{s:?}"));
    act(&mut s, 1, decline).unwrap();
    let kills = expand_actions_with(&s, 0, &EndAttack);
    assert_eq!(kills.len(), 2);
    assert_eq!(s.active_player, 0);
    assert!(s.unit_index(troll).is_some());
    for choice in kills {
        assert!(matches!(choice,Action::OrderKillTrigger{victim_id,..} if victim_id==victim));
        let mut branch = s.clone();
        act(&mut branch, 0, choice).unwrap();
        assert!(branch.unit_index(troll).is_none() && branch.unit_index(victim).is_none());
        assert_eq!(branch.active_player, 1);
        assert!(!branch.has_pending_response());
    }
}
