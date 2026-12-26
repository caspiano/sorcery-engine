use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::observation::observe_for_policy;
use sorcery_engine::effects::{HookKind, TraceHit, summon_token_at};
use sorcery_engine::engine::{
    Action, CastSource, CastTarget, DeckChoice, DeckSpec, apply_action_with,
    create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm(avatar: &str) -> GameState {
    let deck = |avatar| DeckSpec {
        avatar: card(avatar),
        spellbook: vec![card("Bosk Troll"); 8],
        atlas: vec![card("Valley"); 8],
        collection: vec![],
    };
    let mut state = create_game_in_format(
        [deck(avatar), deck("Sorcerer")],
        1,
        0,
        GameFormat::Constructed,
    );
    state.phase = Phase::Main;
    state.turn = 5;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Valley"), 0, sq as u8));
    }
    state
}

fn minion(state: &mut GameState, name: &str, player: u8, sq: u8) -> u16 {
    let id = summon_token_at(state, name, player, sq, Region::Surface).unwrap();
    let index = state.unit_index(id).unwrap();
    state.units[index].entered_turn = 0;
    id
}

fn act(state: &mut GameState, registry: &StaticScriptRegistry, action: Action) -> Vec<TraceHit> {
    let player = state.action_player();
    let mut trace = Vec::new();
    apply_action_with::<true, _>(state, player, action, registry, &mut trace)
        .unwrap_or_else(|message| panic!("{action:?}: {message}"));
    trace
}

fn plundered(state: &GameState, index: usize, target: CastTarget) -> Action {
    Action::CastSpell {
        source: CastSource::Plundered(index),
        caster_id: state.players[0].avatar_unit_id,
        target,
    }
}

fn river_cast(cemetery_idx: usize, region: Region, target_sq: Option<u8>) -> Action {
    Action::CastPlunderedSiteMagic {
        cemetery_idx,
        at: Loc { sq: 3, region },
        target_sq,
    }
}

fn plunder_at_river(
    state: &mut GameState,
    registry: &StaticScriptRegistry,
    spell: CardId,
    second: CardId,
) {
    state.players[1].spellbook = [second, spell].into_iter().collect();
    state.sites[3] = Some(Site::played(card("River of Flame"), 0, 3));
    state.sites[2] = Some(Site::played(card("Valley"), 1, 2));
    let attacker = minion(state, "Captain Baldassare", 0, 2);
    act(
        state,
        registry,
        Action::AttackSite {
            attacker_id: attacker,
            sq: 2,
        },
    );
}

fn place_artifact(state: &mut GameState, name: &str, at: Loc) -> u16 {
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card(name),
        owner: 0,
        controller: 0,
        sq: at.sq,
        region: at.region,
        carried_by: None,
        facing: 0,
        tapped: false,
    });
    id
}

#[test]
fn plundered_river_cast_waives_only_threshold_and_preserves_the_exact_opponent_occurrence() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm("Sorcerer");
    let pact = card("Pact with the Devil");
    state.players[0].hand.clear();
    state.players[0].hand.push(pact);
    state.players[0].spellbook.extend([card("Bone Spear"); 3]);
    state.players[1].cemetery.push(pact);
    plunder_at_river(&mut state, &registry, pact, card("Zap!"));
    place_artifact(
        &mut state,
        "Maddening Bells",
        Loc {
            sq: 4,
            region: Region::Underground,
        },
    );
    let cast = river_cast(1, Region::Surface, None);
    let choices = expand_actions_with(&state, 0, &registry);
    assert!(choices.contains(&cast));
    assert!(choices.contains(&river_cast(1, Region::Underground, None)));
    assert!(!choices.contains(&river_cast(1, Region::Underwater, None)));
    assert!(!choices.contains(&river_cast(2, Region::Surface, None)));
    assert!(!choices.contains(&river_cast(0, Region::Surface, None)));
    assert!(
        observe_for_policy(&state, 0u8.try_into().unwrap(), &registry)
            .visible_choices
            .contains(&cast)
    );
    let hand_cast = Action::CastSiteMagic {
        hand_idx: 0,
        sq: 3,
        region: Region::Surface,
        target_sq: None,
    };
    assert!(!choices.contains(&hand_cast));
    let before = state.available_mana(0);
    let cemetery = state.players[1].cemetery.clone();
    for refused in [
        hand_cast,
        river_cast(0, Region::Surface, None),
        river_cast(1, Region::Void, None),
        river_cast(2, Region::Surface, None),
    ] {
        assert!(
            apply_action_with::<false, _>(&mut state, 0, refused, &registry, &mut vec![])
                .is_err()
        );
        assert_eq!(state.players[1].cemetery, cemetery);
        assert_eq!(state.available_mana(0), before);
    }
    let mut only_printed_mana = state.clone();
    assert!(only_printed_mana.pay_mana(0, (before - 4).try_into().unwrap()));
    assert!(!expand_actions_with(&only_printed_mana, 0, &registry).contains(&cast));
    assert!(
        apply_action_with::<false, _>(&mut only_printed_mana, 0, cast, &registry, &mut vec![])
            .is_err()
    );
    assert_eq!(only_printed_mana.players[1].cemetery, cemetery);

    act(&mut state, &registry, cast);
    assert_eq!(state.available_mana(0), before - 6);
    assert_eq!(state.players[0].hand.as_slice(), &[pact]);
    assert_eq!(state.players[1].cemetery.as_slice(), &[pact, card("Zap!")]);
    assert_eq!(state.plundered_spell_at(0, 1), Some(card("Zap!")));
    act(
        &mut state,
        &registry,
        Action::ChooseSacrifice { sacrifice: true },
    );
    assert!(state.sites[3].unwrap().is_rubble);
    assert_eq!(
        state.players[0].cemetery.as_slice(),
        &[card("River of Flame")]
    );
    act(&mut state, &registry, Action::DeclareDrawSplit { sites: 0 });
    for _ in 0..3 {
        act(
            &mut state,
            &registry,
            Action::DrawChoice {
                deck: DeckChoice::Spellbook,
            },
        );
    }
    assert_eq!(
        state.players[1].cemetery.as_slice(),
        &[pact, card("Zap!"), pact]
    );
    assert_eq!(state.plundered_spell_at(0, 2), None);
    assert!(!state.has_pending_response());
}

#[test]
fn plundered_river_magic_validates_the_targets_declared_region() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm("Sorcerer");
    let explosion = card("Minor Explosion");
    plunder_at_river(&mut state, &registry, explosion, card("Zap!"));
    state.sites[4] = Some(Site::played(card("Pond"), 1, 4));
    let surface = river_cast(0, Region::Surface, Some(4));
    let underground = river_cast(0, Region::Underground, Some(4));
    let underground_land = river_cast(0, Region::Underground, Some(3));
    let choices = expand_actions_with(&state, 0, &registry);
    for legal in [surface, underground_land] {
        assert!(choices.contains(&legal));
    }
    assert!(!choices.contains(&underground));
    let mana = state.available_mana(0);
    assert!(
        apply_action_with::<false, _>(&mut state, 0, underground, &registry, &mut vec![])
            .is_err()
    );
    assert_eq!(
        state.players[1].cemetery.as_slice(),
        &[explosion, card("Zap!")]
    );
    assert_eq!(state.available_mana(0), mana);
    act(&mut state, &registry, underground_land);
    assert_eq!(state.available_mana(0), mana - 3);
    assert_eq!(
        state.players[1].cemetery.as_slice(),
        &[card("Zap!"), explosion]
    );
}

#[test]
fn orb_copies_plundered_river_pact_and_only_the_original_returns_to_its_owner() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm("Sorcerer");
    let pact = card("Pact with the Devil");
    let orb = card("Orb of Ba'al Berith");
    let river = card("River of Flame");
    plunder_at_river(&mut state, &registry, pact, card("Zap!"));
    let orb_id = place_artifact(
        &mut state,
        "Orb of Ba'al Berith",
        Loc {
            sq: 4,
            region: Region::Surface,
        },
    );
    state.players[0].spellbook.clear();
    state.players[0].spellbook.extend([card("Bone Spear"); 3]);
    let sacrifice = Action::ChooseSacrifice { sacrifice: true };
    let split = Action::DeclareDrawSplit { sites: 0 };
    let draw = Action::DrawChoice {
        deck: DeckChoice::Spellbook,
    };
    act(&mut state, &registry, river_cast(0, Region::Surface, None));
    act(&mut state, &registry, sacrifice);
    assert!(!state.artifacts.iter().any(|a| a.id == orb_id));
    assert!(!state.sites[3].unwrap().is_rubble);
    assert_eq!(state.players[0].cemetery.as_slice(), &[orb]);
    assert_eq!(state.players[1].cemetery.as_slice(), &[card("Zap!")]);
    act(&mut state, &registry, split);
    for _ in 0..3 {
        act(&mut state, &registry, draw);
    }
    assert!(state.players[1].cemetery.iter().all(|&card| card != pact));
    act(&mut state, &registry, sacrifice);
    assert!(state.sites[3].unwrap().is_rubble);
    act(&mut state, &registry, split);
    act(&mut state, &registry, draw);
    assert_eq!(state.phase, Phase::Over);
    assert_eq!(state.players[0].cemetery.as_slice(), &[orb, river]);
    assert_eq!(state.players[1].cemetery.as_slice(), &[card("Zap!"), pact]);
    assert!(!state.has_pending_response());
}

#[test]
fn river_plunders_warp_spasm_and_holds_its_owner_through_the_minion_choice() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm("Sorcerer");
    let warp = card("Warp Spasm");
    plunder_at_river(&mut state, &registry, warp, card("Zap!"));
    let ally = minion(&mut state, "Bosk Troll", 0, 14);
    let enemy = minion(&mut state, "Bosk Troll", 1, 13);
    let cast = river_cast(0, Region::Underground, None);
    let mut exhausted = state.clone();
    exhausted.next_id = 0;
    assert!(!expand_actions_with(&exhausted, 0, &registry).contains(&cast));
    assert!(apply_action_with::<false, _>(&mut exhausted, 0, cast, &registry, &mut vec![]).is_err());
    assert_eq!(exhausted.plundered_spell_at(0, 0), Some(warp));
    assert!(expand_actions_with(&state, 0, &registry).contains(&cast));
    let mana = state.available_mana(0);
    act(&mut state, &registry, cast);
    assert_eq!(state.available_mana(0), mana - 3);
    assert_eq!(state.players[1].cemetery.as_slice(), &[card("Zap!")]);
    let choice = Action::ChooseUnit { unit_id: ally };
    assert!(expand_actions_with(&state, 0, &registry).contains(&choice));
    assert!(apply_action_with::<false, _>(
        &mut state, 0, Action::ChooseUnit { unit_id: enemy }, &registry, &mut vec![],
    ).is_err());
    act(&mut state, &registry, choice);
    let unit = &state.units[state.unit_index(ally).unwrap()];
    assert_eq!(state.unit_attack(unit), 6);
    assert_eq!(state.players[1].cemetery.as_slice(), &[card("Zap!"), warp]);
    assert!(!state.players[0].cemetery.contains(&warp));
}

#[test]
fn captains_plunder_keeps_exact_cemetery_occurrences_and_normal_mana_and_ownership() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm("Sorcerer");
    let captain = minion(&mut state, "Captain Baldassare", 0, 2);
    let defender = minion(&mut state, "Bosk Troll", 1, 2);
    let zap_target = minion(&mut state, "Bosk Troll", 1, 13);
    let zap = card("Zap!");
    let hellhounds = card("Hellhounds");
    state.players[1].cemetery.push(zap);
    state.players[1].spellbook = [card("Bosk Troll"), hellhounds, zap, zap]
        .into_iter()
        .collect();

    let trace = act(
        &mut state,
        &registry,
        Action::AttackUnit {
            attacker_id: captain,
            target_id: defender,
        },
    );
    let plundered_cards: Vec<_> = trace
        .iter()
        .filter_map(|hit| {
            (hit.hook_kind
                == HookKind::SpellbookDiscard {
                    source: card("Captain Baldassare"),
                })
            .then_some(hit.card)
        })
        .collect();
    assert_eq!(plundered_cards, [zap, zap, hellhounds]);
    assert!(state.unit_index(captain).is_none() && state.unit_index(defender).is_none());
    assert_eq!(
        state.players[1].cemetery.as_slice(),
        [zap, zap, zap, hellhounds, card("Bosk Troll")]
    );
    for viewer in [0u8, 1] {
        let observed = observe_for_policy(&state, viewer.try_into().unwrap(), &registry);
        assert_eq!(observed.players[1].plundered_cemetery, [1, 2, 3]);
    }

    let target = CastTarget::Magic {
        target_sq: Some(13),
        target_unit: Some(zap_target),
    };
    let older_copy = plundered(&state, 0, target);
    assert!(!expand_actions_with(&state, 0, &registry).contains(&older_copy));
    assert!(
        apply_action_with::<false, _>(&mut state, 0, older_copy, &registry, &mut vec![])
            .is_err()
    );
    let cast = plundered(&state, 1, target);
    let mut broke = state.clone();
    let mana = broke.available_mana(0);
    assert!(broke.pay_mana(0, mana.try_into().unwrap()));
    assert!(
        apply_action_with::<false, _>(&mut broke, 0, cast, &registry, &mut vec![]).is_err()
    );
    assert_eq!(broke.players[1].cemetery, state.players[1].cemetery);

    let before = state.available_mana(0);
    for _ in 0..2 {
        assert!(expand_actions_with(&state, 0, &registry).contains(&cast));
        act(&mut state, &registry, cast);
    }
    assert_eq!(state.available_mana(0), before - 2);
    assert_eq!(state.units[state.unit_index(zap_target).unwrap()].damage, 2);
    assert_eq!(state.plundered_spell_at(0, 1), Some(hellhounds));
    assert!(!expand_actions_with(&state, 0, &registry).contains(&cast));

    let summon = plundered(
        &state,
        1,
        CastTarget::minion(Loc {
            sq: 2,
            region: Region::Surface,
        }),
    );
    assert!(expand_actions_with(&state, 0, &registry).contains(&summon));
    act(&mut state, &registry, summon);
    let unit = state
        .units
        .iter()
        .find(|unit| unit.card == hellhounds)
        .unwrap();
    assert_eq!((unit.owner, unit.controller), (1, 0));
    assert_eq!(
        state.players[1].cemetery.as_slice(),
        [zap, card("Bosk Troll"), zap, zap]
    );
    assert!(
        state.players[0]
            .cemetery
            .contains(&card("Captain Baldassare"))
    );
    assert_eq!(state.plundered_spell_at(0, 1), None);
}

#[test]
fn captains_site_attack_grants_only_available_spells_and_expires_at_turn_handoff() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm("Deathspeaker");
    state.sites[7] = Some(Site::played(card("Valley"), 1, 7));
    let captain = minion(&mut state, "Captain Baldassare", 0, 7);
    let previous = card("Bosk Troll");
    let spell = card("Arcane Barrage");
    state.players[1].cemetery.push(previous);
    state.players[1].spellbook = [spell].into_iter().collect();

    act(
        &mut state,
        &registry,
        Action::AttackSite {
            attacker_id: captain,
            sq: 7,
        },
    );
    assert_eq!(state.players[1].cemetery.as_slice(), [previous, spell]);
    assert!(!state.decked_out);
    assert_eq!(state.plundered_spell_at(0, 1), Some(spell));

    let caster_id = state.players[0].avatar_unit_id;
    let remove_before = Action::CastSpell {
        source: CastSource::BanishForCopy { owner: 1, index: 0 },
        caster_id,
        target: CastTarget::minion(Loc {
            sq: 2,
            region: Region::Surface,
        }),
    };
    assert!(expand_actions_with(&state, 0, &registry).contains(&remove_before));
    act(&mut state, &registry, remove_before);
    assert_eq!(state.plundered_spell_at(0, 0), Some(spell));
    assert_eq!(state.plundered_spell_at(0, 1), None);
    assert!(state.players[1].banished.contains(&previous));

    let offered = plundered(&state, 0, CastTarget::MagicWithX { x: 1 });
    assert!(expand_actions_with(&state, 0, &registry).contains(&offered));
    act(&mut state, &registry, Action::EndTurn);
    assert_eq!(state.players[1].cemetery.as_slice(), [spell]);
    state.active_player = 0;
    state.phase = Phase::Main;
    assert!(!expand_actions_with(&state, 0, &registry).contains(&offered));
    assert!(
        apply_action_with::<false, _>(&mut state, 0, offered, &registry, &mut vec![]).is_err()
    );
}

#[test]
fn sea_raider_plunders_an_attack_kill_even_when_both_units_die() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm("Sorcerer");
    let raider = minion(&mut state, "Sea Raider", 0, 2);
    let defender = minion(&mut state, "Bosk Troll", 1, 2);
    let spell = card("Firebolts");
    state.players[1].spellbook = [card("Zap!"), spell].into_iter().collect();
    let attack = Action::AttackUnit {
        attacker_id: raider,
        target_id: defender,
    };

    let mut prevented = state.clone();
    let index = prevented.unit_index(defender).unwrap();
    prevented.units[index].ward = true;
    let trace = act(&mut prevented, &registry, attack);
    assert!(
        trace
            .iter()
            .all(|event| !matches!(event.hook_kind, HookKind::SpellbookDiscard { .. }))
    );
    assert!(prevented.unit_index(defender).is_some());
    assert_eq!(prevented.players[1].spellbook.len(), 2);

    let trace = act(&mut state, &registry, attack);
    assert!(trace.iter().any(|event| event.card == spell
        && event.hook_kind
            == HookKind::SpellbookDiscard {
                source: card("Sea Raider")
            }));
    assert!(state.unit_index(raider).is_none() && state.unit_index(defender).is_none());
    assert_eq!(state.players[1].spellbook.as_slice(), &[card("Zap!")]);
    assert_eq!(state.plundered_spell_at(0, 0), Some(spell));
    let cast = plundered(
        &state,
        0,
        CastTarget::Magic {
            target_sq: None,
            target_unit: None,
        },
    );
    assert!(expand_actions_with(&state, 0, &registry).contains(&cast));
}

#[test]
fn sea_raider_and_warp_credit_the_redirected_enemy_that_dies() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm("Sorcerer");
    for sq in [8, 9, 10] {
        state.sites[sq as usize] = Some(Site::played(card("Bonfire"), 0, sq));
    }
    let raider = minion(&mut state, "Sea Raider", 0, 2);
    let target = minion(&mut state, "Bosk Troll", 1, 2);
    let gawain = minion(&mut state, "Sir Gawain", 1, 3);
    let guard = state.unit_index(gawain).unwrap();
    state.units[guard].tapped = true;
    let zap = card("Zap!");
    state.players[1].spellbook = [zap; 4].into_iter().collect();
    state.players[0].hand = vec![card("Warp Spasm")];
    let caster_id = state.players[0].avatar_unit_id;
    act(
        &mut state,
        &registry,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: None,
            target_unit: None,
        },
    );
    act(
        &mut state,
        &registry,
        Action::ChooseUnit { unit_id: raider },
    );

    act(
        &mut state,
        &registry,
        Action::AttackUnit {
            attacker_id: raider,
            target_id: target,
        },
    );
    let choices = expand_actions_with(&state, 0, &registry);
    let raid = Action::OrderKillTrigger {
        source_id: raider,
        victim_id: gawain,
    };
    assert_eq!(choices.len(), 2, "{choices:?}");
    assert!(choices.contains(&raid));
    assert!(choices.iter().all(|choice| matches!(choice, Action::OrderKillTrigger { victim_id, .. } if *victim_id == gawain)));
    let mut trace = act(&mut state, &registry, raid);
    assert_eq!(state.action_player(), 1);
    trace.extend(act(&mut state, &registry, Action::DeclareDrawSplit { sites: 0 }));
    trace.extend(act(&mut state, &registry, Action::DrawChoice { deck: DeckChoice::Spellbook }));
    assert!(trace.iter().any(|event| event.card == zap
        && event.hook_kind
            == HookKind::SpellbookDiscard {
                source: card("Sea Raider")
            }));
    assert!(trace.iter().any(|event| matches!(event.hook_kind, HookKind::KillTrigger { victim_id, .. } if victim_id == gawain)));
    assert!(state.unit_index(gawain).is_none());
    assert_eq!(state.units[state.unit_index(target).unwrap()].damage, 0);
    assert!(!state.units[state.unit_index(raider).unwrap()].tapped);
}

#[test]
fn banished_discards_grant_no_permission_on_a_later_cemetery_slot() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm("Sorcerer");
    state.sites[7] = Some(Site::played(card("Valley"), 1, 7));
    state.sites[8] = Some(Site::played(card("Kor Crematory"), 0, 8));
    for sq in 0..3 {
        state.sites[sq] = Some(Site::played(card("Arid Desert"), 0, sq as u8));
    }
    let captain = minion(&mut state, "Captain Baldassare", 0, 7);
    state.players[1].spellbook = vec![card("Zap!")].into();
    act(&mut state, &registry, Action::AttackSite { attacker_id: captain, sq: 7 });
    assert_eq!(state.players[1].banished, [card("Zap!")]);
    assert!(state.players[1].cemetery.is_empty());
    state.sites[8] = Some(Site::played(card("Valley"), 0, 8));
    state.players[1].spellbook.push(card("Blink"));
    sorcery_engine::effects::mill_spellbook(&mut state, 1, 1);
    assert_eq!(state.players[1].cemetery.as_slice(), [card("Blink")]);
    assert_eq!(state.plundered_spell_at(0, 0), None);
}

#[test]
fn banishing_dead_minions_keeps_only_permissions_for_surviving_copies() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm("Sorcerer");
    state.sites[7] = Some(Site::played(card("Valley"), 1, 7));
    let captain = minion(&mut state, "Captain Baldassare", 0, 7);
    let defender = &mut state.players[1];
    defender.cemetery.extend([card("Foot Soldier"), card("Zap!")]);
    defender.spellbook = vec![card("Zap!"), card("Bosk Troll"), card("Zap!")].into();
    act(&mut state, &registry, Action::AttackSite { attacker_id: captain, sq: 7 });
    assert_eq!(state.plundered_spell_at(0, 3), Some(card("Bosk Troll")));
    state.sites[1] = None;
    state.players[0].hand = vec![card("Pillar of Zeiros")];
    act(&mut state, &registry, Action::AvatarPlaySite { hand_idx: 0, sq: 1 });
    assert_eq!(state.players[1].cemetery.as_slice(), [card("Zap!"); 3]);
    assert_eq!(state.players[1].banished, [card("Foot Soldier"), card("Bosk Troll")]);
    assert_eq!(state.plundered_spell_at(0, 0), None);
    for index in [1, 2] {
        assert_eq!(state.plundered_spell_at(0, index), Some(card("Zap!")));
    }
    assert_eq!(state.plundered_spell_at(0, 3), None);
}
