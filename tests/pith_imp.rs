use sorcery_engine::engine::CastSource;
use sorcery_engine::actions::expand_actions_without_hooks;
use sorcery_engine::cards::card_by_name;
use sorcery_engine::engine::{Action, DeckSpec, apply_action_with, create_game_in_format, ResponseTarget, CastTarget};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn realm() -> GameState {
    realm_with_driver()
}

fn realm_with_driver() -> GameState {
    let deck = || DeckSpec {
        collection: Vec::new(),
        avatar: card_by_name("Avatar of Earth").unwrap(),
        spellbook: vec![],
        atlas: vec![],
    };
    let mut state = create_game_in_format(
        [deck(), deck()], 17, 0, GameFormat::Constructed,     );
    state.phase = Phase::Main;
    state.turn = 3;
    state.players[0]
        .hand
        .push(card_by_name("Pith Imp").unwrap());
    for (sq, slot) in state.sites.iter_mut().enumerate() {
        *slot = Some(Site::played(card_by_name("Spire").unwrap(), 0, sq as u8));
    }
    state
}

fn cast(state: &mut GameState) {
    let action = Action::CastMinion {
        hand_idx: 0,
        sq: 2,
        region: Region::Surface,
    };
    assert!(expand_actions_without_hooks(state, 0).contains(&action));
    apply_action_with::<false, _>(
        state,
        0,
        action,
        &StaticScriptRegistry::build(),
        &mut Vec::new(),
    )
    .unwrap();
}

#[test]
fn pith_imp_steals_a_spell_into_its_own_zone_and_returns_it_on_leaving() {
    let mut state = realm();
    let stolen = card_by_name("Bone Spear").unwrap();
    let site = card_by_name("Valley").unwrap();
    state.players[1].hand.push(stolen);
    state.players[1].hand.push(site);
    cast(&mut state);
    let imp = state
        .units
        .iter()
        .find(|unit| unit.card.def().name == "Pith Imp")
        .unwrap()
        .id;
    assert!(!state.players[1].hand.contains(&stolen));
    assert!(state.players[1].hand.contains(&site));
    assert!(!state.players[0].hand.contains(&stolen));
    assert_eq!(state.pith_imp_spells(imp, 0).collect::<Vec<_>>(), [stolen]);
    assert_eq!(state.pith_imp_spells(imp, 1).count(), 0);
    let mut cloned = state.clone();
    let index = cloned.unit_index(imp).unwrap();
    cloned.remove_unit(index);
    assert!(cloned.players[1].hand.contains(&stolen));
    assert!(!state.players[1].hand.contains(&stolen));
}

#[test]
fn pith_imp_does_not_steal_a_site_when_opponent_has_no_spells() {
    let mut state = realm();
    let site = card_by_name("Valley").unwrap();
    state.players[1].hand.push(site);
    cast(&mut state);
    assert_eq!(state.players[1].hand.len(), 1);
    assert_eq!(state.players[1].hand[0], site);
    assert!(!state.has_pending_response());
}

#[test]
fn pith_imp_declares_x_and_arcane_barrage_goes_to_its_owners_cemetery() {
    use sorcery_engine::grid::CardinalDirection::East;

    let mut state = realm();
    let spell = card_by_name("Arcane Barrage").unwrap();
    state.players[1].hand.push(spell);
    cast(&mut state);
    let imp = state.units.iter().find(|unit| unit.card.def().name == "Pith Imp").unwrap().id;
    let enemy = state.unit_index(state.players[1].avatar_unit_id).unwrap();
    state.units[enemy].sq = 3;
    let life = state.units[enemy].life;
    let action = Action::CastSpell { source: CastSource::Stolen(0), caster_id: imp, target: CastTarget::MagicWithX { x: 2 } };
    assert!(!expand_actions_without_hooks(&state, 0).contains(&action));
    let imp_index = state.unit_index(imp).unwrap();
    state.units[imp_index].extra_keywords.0 |= sorcery_engine::cards::Keywords::SPELLCASTER;
    assert!(expand_actions_without_hooks(&state, 0).contains(&action));
    let registry = StaticScriptRegistry::build();
    let before = format!("{state:?}");
    for invalid in [
        Action::CastSpell { source: CastSource::Stolen(0), caster_id: state.players[0].avatar_unit_id, target: CastTarget::MagicWithX { x: 2 } },
        Action::CastSpell { source: CastSource::Stolen(0), caster_id: imp, target: CastTarget::MagicWithX { x: u16::MAX } },
    ] {
        assert!(
            apply_action_with::<false, _>(&mut state, 0, invalid, &registry, &mut Vec::new()).is_err()
        );
        assert_eq!(format!("{state:?}"), before);
    }
    for action in [action, Action::ChooseDirection { direction: East }] {
        apply_action_with::<false, _>(&mut state, 0, action, &registry, &mut Vec::new()).unwrap();
    }
    assert_eq!(state.avatar_of(1).unwrap().life, life - 2);
    assert!(state.players[1].cemetery.contains(&spell));
    assert!(!state.players[0].cemetery.contains(&spell));
}

#[test]
fn terminal_stolen_arcane_barrage_reaches_its_owners_cemetery_once() {
    use sorcery_engine::cards::Keywords;
    use sorcery_engine::grid::CardinalDirection::East;

    let registry = StaticScriptRegistry::build();
    let spell = card_by_name("Arcane Barrage").unwrap();
    let mut state = realm_with_driver();
    state.players[1].hand.push(spell);
    cast(&mut state);
    let imp = state
        .units
        .iter_mut()
        .find(|unit| unit.card.def().name == "Pith Imp")
        .unwrap();
    imp.extra_keywords.0 |= Keywords::SPELLCASTER;
    let caster_id = imp.id;
    let enemy = state.unit_index(state.players[1].avatar_unit_id).unwrap();
    state.units[enemy].sq = 3;
    state.units[enemy].life = 0;
    state.units[enemy].deaths_door = true;
    state.units[enemy].door_turn = 1;
    let cast = Action::CastSpell { source: CastSource::Stolen(0), caster_id, target: CastTarget::MagicWithX { x: 2 } };
    let fire = Action::ChooseDirection { direction: East };
    assert!(expand_actions_without_hooks(&state, 0).contains(&cast));
    apply_action_with::<false, _>(&mut state, 0, cast, &registry, &mut Vec::new()).unwrap();
    assert_eq!(state.pending_projectile_source(), Some(spell));
    assert!(state.players[1].cemetery.is_empty());
    apply_action_with::<false, _>(&mut state, 0, fire, &registry, &mut Vec::new()).unwrap();

    assert_eq!(state.phase, Phase::Over);
    assert_eq!(state.winner, Some(0));
    assert!(!state.has_pending_response());
    assert_eq!(state.pending_projectile_source(), None);
    assert_eq!(state.players[1].cemetery.as_slice(), &[spell]);
    assert!(!state.players[0].cemetery.contains(&spell));
    assert!(!state.players[1].hand.contains(&spell));
    assert_eq!(state.pith_imp_spells(caster_id, 0).count(), 0);
}

#[test]
fn stolen_border_militia_waits_for_site_choice_before_returning_to_its_owner() {
    use sorcery_engine::cards::Keywords;

    let card = |name| card_by_name(name).unwrap();
    let militia = card("Border Militia");
    let registry = StaticScriptRegistry::build();
    let mut state = realm_with_driver();
    state.players[1].hand.push(militia);
    cast(&mut state);
    let imp = state.units.iter_mut().find(|unit| unit.card == card("Pith Imp")).unwrap();
    imp.extra_keywords.0 |= Keywords::SPELLCASTER;
    let imp = imp.id;
    state.sites[4] = Some(Site::played(card("Valley"), 0, 4));
    state.sites[5] = Some(Site::played(card("Mock Court"), 0, 5));
    state.sites[7].as_mut().unwrap().controller = 1;
    assert!(state.pay_mana(0, (state.available_mana(0) - 4) as u8));
    let cast = Action::CastSpell { source: CastSource::Stolen(0), caster_id: imp, target: CastTarget::Magic { target_sq: None, target_unit: None } };
    let respond = |state: &mut GameState, player, action| {
        apply_action_with::<false, _>(state, player, action, &registry, &mut Vec::new())
    };
    assert!(expand_actions_without_hooks(&state, 0).contains(&cast));
    respond(&mut state, 0, cast).unwrap();
    assert_eq!(state.pith_imp_spells(imp, 0).count(), 0);
    assert!(state.players.iter().all(|seat| seat.cemetery.is_empty()));
    let choices = expand_actions_without_hooks(&state, 0);
    assert_eq!(choices.len(), 4);
    let before = format!("{state:?}");
    assert!(respond(&mut state, 1, choices[0]).is_err());
    assert_eq!(format!("{state:?}"), before);
    respond(&mut state, 0, choices[0]).unwrap();
    assert!(!state.has_pending_response());
    assert!(state.players[0].cemetery.is_empty());
    assert_eq!(state.players[1].cemetery.as_slice(), &[militia]);
}

#[test]
fn stolen_dispel_reserves_space_in_the_original_owners_cemetery() {
    use sorcery_engine::cards::Keywords;
    use sorcery_engine::state::Aura;

    let [first, replay] = [(); 2].map(|()| {
        let mut state = realm_with_driver();
        let dispel = card_by_name("Dispel").unwrap();
        let flood = card_by_name("Flood").unwrap();
        state.players[1].hand.push(dispel);
        cast(&mut state);
        state.sites[4] = Some(Site::played(card_by_name("Valley").unwrap(), 0, 4));
        let imp = state.units.iter_mut().find(|unit| unit.card.def().name == "Pith Imp").unwrap();
        imp.extra_keywords.0 |= Keywords::SPELLCASTER;
        let action = Action::CastSpell { source: CastSource::Stolen(0), caster_id: imp.id, target: CastTarget::Magic { target_sq: Some(3), target_unit: None } };
        let id = state.alloc_id();
        state.auras.push(Aura {
            mesmerism: None,
            animation: None,
            copied_from: None,
            id,
            card: flood,
            owner: 1,
            controller: 1,
            sq_mask: 1 << 3,
            entered_turn: 3,
            entered_at: 1,
            border: None,
        });
        assert!(expand_actions_without_hooks(&state, 0).contains(&action));
        let filler = card_by_name("Zap!").unwrap();
        for _ in 0..64 {
            state.players[0].cemetery.push(filler);
            state.players[1].cemetery.push(filler);
        }
        let registry = StaticScriptRegistry::build();
        let respond = |state: &mut GameState| {
            apply_action_with::<false, _>(state, 0, action, &registry, &mut Vec::new())
        };
        assert!(expand_actions_without_hooks(&state, 0).contains(&action));
        respond(&mut state).unwrap();
        assert_eq!(&state.players[1].cemetery[64..], &[flood, dispel], "a Magic goes there once it has resolved");
        assert_eq!(state.players[0].cemetery.as_slice(), &[filler; 64]);
        assert!(state.auras.is_empty());
        (state.players[1].cemetery.to_vec(), state.available_mana(0))
    });
    assert_eq!(first, replay);

}

#[test]
fn pith_imp_can_cast_stolen_dodge_roll_during_an_attack() {
    use sorcery_engine::cards::Keywords;
    use sorcery_engine::ecs::observation::{StolenCast, observe_for_policy, resolve_stolen_cast};
    use sorcery_engine::grid::Loc;

    let mut state = realm();
    let roll = card_by_name("Dodge Roll").unwrap();
    state.players[1].hand.push(roll);
    cast(&mut state);
    let imp = state.units.iter().find(|unit| unit.card.def().name == "Pith Imp").unwrap().id;
    let index = state.unit_index(imp).unwrap();
    state.units[index].extra_keywords.0 |= Keywords::SPELLCASTER;
    for sq in [1, 3] {
        state.sites[sq] = Some(Site::played(card_by_name("Stream").unwrap(), 0, sq as u8));
    }
    state.active_player = 1;
    state.turn += 1;
    let attacker = state.players[1].avatar_unit_id;
    let index = state.unit_index(attacker).unwrap();
    state.units[index].sq = 2;
    let target = state.players[0].avatar_unit_id;
    let registry = StaticScriptRegistry::build();
    let mut trace = Vec::new();
    apply_action_with::<false, _>(&mut state, 1, Action::AttackUnit { attacker_id: attacker, target_id: target }, &registry, &mut trace).unwrap();
    let response = Action::CastResponse { source: CastSource::Stolen(0), caster_id: imp, target: ResponseTarget::AttackedAlly };
    assert!(expand_actions_without_hooks(&state, 0).contains(&response));
    assert_eq!(sorcery_engine::engine::offered_spell(&state, 0, response), Some(roll));
    assert_eq!(sorcery_engine::engine::offered_spell(&state, 1, response), None);
    let viewer = 0.try_into().unwrap();
    let view = observe_for_policy(&state, viewer, &registry);
    assert!(!view.visible_choices.contains(&response));
    let [choice] = view.stolen_choices.as_slice() else { panic!("expected one stolen response") };
    assert_eq!((choice.card, choice.imp, choice.cast), (roll, imp, StolenCast::Response(ResponseTarget::AttackedAlly)));
    let resolved = resolve_stolen_cast(&state, viewer, *choice, &registry).unwrap();
    assert_eq!(resolved, response);
    apply_action_with::<false, _>(&mut state, 0, resolved, &registry, &mut trace).unwrap();
    let evade = Action::Evade { dest: Some(Loc { sq: 3, region: Region::Surface }) };
    apply_action_with::<false, _>(&mut state, 0, evade, &registry, &mut trace).unwrap();
    assert!(state.players[1].cemetery.contains(&roll));
    assert!(!state.players[0].cemetery.contains(&roll));
    assert_eq!(state.avatar_of(0).unwrap().life, 20);
}

#[test]
fn kythera_gives_the_victim_a_choice_only_between_spells() {
    use sorcery_engine::state::Artifact;
    let mut state = realm();
    let first = card_by_name("Bone Spear").unwrap();
    let second = card_by_name("Lash").unwrap();
    let site = card_by_name("Valley").unwrap();
    state.players[1].hand.push(site);
    state.players[1].hand.push(first);
    state.players[1].hand.push(second);
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card_by_name("Kythera Mechanism").unwrap(),
        owner: 1,
        controller: 1,
        sq: 3,
        region: Region::Surface,
        carried_by: None,
        facing: 0,
        tapped: false,
    });
    // Carry Kythera so its controller's choice overrides the random selection.
    let avatar = state.players[1].avatar_unit_id;
    state.artifacts.last_mut().unwrap().carried_by = Some(avatar);
    cast(&mut state);
    assert!(state.has_pending_response());
    assert_eq!(state.action_player(), 1);
    assert!(expand_actions_without_hooks(&state, 0).is_empty());
    let options = expand_actions_without_hooks(&state, 1);
    let view = sorcery_engine::ecs::observation::observe_for_policy(
        &state, 1u8.try_into().unwrap(), &StaticScriptRegistry::build(),
    );
    assert_eq!(view.visible_choices, options);
    let slots: Vec<_> = view.random.unwrap().options.into_iter().map(|option| option.selection).collect();
    assert_eq!(slots, [1, 2].map(|hand_idx| {
        sorcery_engine::ecs::observation::RandomSelection::OwnSpell { hand_idx }
    }));
    assert_eq!(
        options,
        [
            Action::ChooseRandomOutcome { outcome: 0 },
            Action::ChooseRandomOutcome { outcome: 1 }
        ]
    );
    apply_action_with::<false, _>(
        &mut state,
        1,
        options[1],
        &StaticScriptRegistry::build(),
        &mut Vec::new(),
    )
    .unwrap();
    let imp = state
        .units
        .iter()
        .find(|unit| unit.card.def().name == "Pith Imp")
        .unwrap()
        .id;
    assert_eq!(state.pith_imp_spells(imp, 0).collect::<Vec<_>>(), [second]);
    assert_eq!(state.players[1].hand.as_slice(), &[site, first]);
}

#[test]
fn stolen_spells_return_on_death_and_banish() {
    for death in [true, false] {
        let first = removed_imp(death);
        let replay = removed_imp(death);
        #[cfg(feature = "serde")]
        assert_eq!(
            sorcery_engine::ecs::snapshot::capture_death_parity(&first),
            sorcery_engine::ecs::snapshot::capture_death_parity(&replay),
        );
        #[cfg(not(feature = "serde"))]
        assert_eq!(first.players[1].hand, replay.players[1].hand);
    }
}

#[test]
fn exhausted_entity_ids_refuse_a_minion_cast_before_payment() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm_with_driver();
    let action = Action::CastMinion {
        hand_idx: 0,
        sq: 2,
        region: Region::Surface,
    };
    assert!(expand_actions_without_hooks(&state, 0).contains(&action));
    state.next_id = 0;
    let before = format!("{state:?}");
    assert!(!expand_actions_without_hooks(&state, 0).contains(&action));
    let mut trace = Vec::new();
    assert_eq!(
        apply_action_with::<true, _>(&mut state, 0, action, &registry, &mut trace),
        Err("entity IDs exhausted"),
    );
    assert!(trace.is_empty());
    assert_eq!(format!("{state:?}"), before);
}

fn removed_imp(death: bool) -> GameState {
    use sorcery_engine::effects::{banish_minion, deal_damage_to_unit_id};
    use sorcery_engine::engine::check_state_based_with;
    let mut state = realm_with_driver();
    let stolen = card_by_name("Bone Spear").unwrap();
    state.players[1].hand.push(stolen);
    cast(&mut state);
    let imp = state
        .units
        .iter()
        .find(|unit| unit.card.def().name == "Pith Imp")
        .unwrap()
        .id;
    if death {
        deal_damage_to_unit_id(&mut state, imp, 2);
        check_state_based_with::<false, _>(
            &mut state,
            &StaticScriptRegistry::build(),
            &mut Vec::new(),
        );
    } else {
        banish_minion(&mut state, imp, false);
    }
    assert!(state.unit_index(imp).is_none());
    assert!(state.players[1].hand.contains(&stolen));
    assert!(!state.players[1].cemetery.contains(&stolen));
    state
}

#[test]
fn only_spellcaster_pith_imp_can_cast_its_stolen_magic() {
    use sorcery_engine::actions::expand_actions_with;
    use sorcery_engine::cards::Keywords;
    let mut state = realm();
    let research = card_by_name("Research").unwrap();
    state.players[1].hand.push(research);
    state.players[0]
        .spellbook
        .push(card_by_name("Bone Spear").unwrap());
    state.players[0]
        .spellbook
        .push(card_by_name("Bone Spear").unwrap());
    cast(&mut state);
    let imp = state
        .units
        .iter()
        .find(|unit| unit.card.def().name == "Pith Imp")
        .unwrap()
        .id;
    let registry = StaticScriptRegistry::build();
    assert!(
        !expand_actions_with(&state, 0, &registry)
            .iter()
            .any(|action| matches!(action, Action::CastSpell { source: CastSource::Stolen(_), target: CastTarget::Magic { .. }, .. }))
    );
    let index = state.unit_index(imp).unwrap();
    state.units[index].extra_keywords.0 |= Keywords::SPELLCASTER;
    let action = expand_actions_with(&state, 0, &registry)
        .into_iter()
        .find(|action| matches!(action, Action::CastSpell { source: CastSource::Stolen(_), target: CastTarget::Magic { .. }, .. }))
        .expect("stolen Research can be cast by the Imp");
    apply_action_with::<false, _>(&mut state, 0, action, &registry, &mut Vec::new()).unwrap();
    assert!(state.players[1].cemetery.contains(&research));
    assert!(!state.players[0].cemetery.contains(&research));
    assert_eq!(state.players[0].spellbook.len(), 0);
    assert_eq!(state.pith_imp_spells(imp, 0).count(), 0);
    let index = state.unit_index(imp).unwrap();
    state.remove_unit(index);
    assert!(!state.players[1].hand.contains(&research));
}

#[test]
fn stolen_pact_reaches_its_owners_cemetery_after_the_final_draw_trigger() {
    use sorcery_engine::actions::expand_actions_with;
    use sorcery_engine::cards::Keywords;
    use sorcery_engine::effects::summon_token_at;
    use sorcery_engine::engine::DeckChoice;
    use sorcery_engine::state::Artifact;

    let mut state = realm();
    for sq in [0, 1, 4] {
        state.sites[sq] = Some(Site::played(card_by_name("Active Volcano").unwrap(), 0, sq as u8));
    }
    let pact = card_by_name("Pact with the Devil").unwrap();
    state.players[1].hand.push(pact);
    state.players[0].spellbook.extend([card_by_name("Bone Spear").unwrap(); 3]);
    cast(&mut state);
    let imp = state.units.iter().find(|unit| unit.card.def().name == "Pith Imp").unwrap().id;
    let index = state.unit_index(imp).unwrap();
    state.units[index].extra_keywords.0 |= Keywords::SPELLCASTER;
    let strongest = [5, 6, 7, 8].map(|sq| summon_token_at(&mut state, "Bosk Troll", 0, sq, Region::Surface).unwrap());
    let id = state.alloc_id();
    state.artifacts.push(Artifact { id, card: card_by_name("Chains of Prometheus").unwrap(), owner: 0,
        controller: 0, sq: 2, region: Region::Surface, carried_by: None, tapped: false, facing: 0 });
    let registry = StaticScriptRegistry::build();
    let act = |state: &mut GameState, action| {
        assert!(expand_actions_with(state, 0, &registry).contains(&action));
        apply_action_with::<false, _>(state, 0, action, &registry, &mut Vec::new()).unwrap();
    };
    act(&mut state, Action::CastSpell { source: CastSource::Stolen(0), caster_id: imp, target: CastTarget::Magic { target_sq: None, target_unit: None } });
    assert!(!state.players[1].cemetery.contains(&pact));
    act(&mut state, Action::ChooseSacrifice { sacrifice: true });
    assert!(state.unit_index(imp).is_none());
    assert!(!state.players[1].hand.contains(&pact));
    act(&mut state, Action::DeclareDrawSplit { sites: 0 });
    for unit_id in strongest[..3].iter().copied() {
        act(&mut state, Action::DrawChoice { deck: DeckChoice::Spellbook });
        assert!(!state.players[1].cemetery.contains(&pact));
        act(&mut state, Action::ChooseUnit { unit_id });
    }

    assert_eq!(state.players[1].cemetery.as_slice(), &[pact]);
    assert!(!state.players[0].cemetery.contains(&pact));
    assert_eq!(state.players[0].hand.len(), 3);
    assert!(!state.has_pending_response());
}

#[test]
fn pith_imp_random_choice_finishes_before_site_entry_trigger() {
    use sorcery_engine::effects::{ScriptRegistry, SiteMovementHook, deal_damage_to_unit_id};
    use sorcery_engine::grid::Loc;
    use sorcery_engine::state::Artifact;
    struct Hazard;
    fn damage(
        state: &mut GameState,
        _site: Site,
        unit: u16,
        _from: Option<Loc>,
        _to: Loc,
        _final: bool,
    ) {
        deal_damage_to_unit_id(state, unit, 2);
    }
    impl ScriptRegistry for Hazard {
        fn site_movement(&self, card: sorcery_engine::cards::CardId) -> Option<SiteMovementHook> {
            (card.def().name == "Spire").then_some(damage)
        }
    }
    let mut state = realm();
    let first = card_by_name("Bone Spear").unwrap();
    let second = card_by_name("Lash").unwrap();
    state.players[1].hand.push(first);
    state.players[1].hand.push(second);
    let carrier = *state.avatar_of(1).unwrap();
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card_by_name("Kythera Mechanism").unwrap(),
        owner: 1,
        controller: 1,
        sq: carrier.sq,
        region: carrier.region,
        carried_by: Some(carrier.id),
        facing: 0,
        tapped: false,
    });
    let action = Action::CastMinion {
        hand_idx: 0,
        sq: 2,
        region: Region::Surface,
    };
    apply_action_with::<false, _>(&mut state, 0, action, &Hazard, &mut Vec::new()).unwrap();
    let imp = state
        .units
        .iter()
        .find(|unit| unit.card.def().name == "Pith Imp")
        .unwrap()
        .id;
    assert_eq!(state.units[state.unit_index(imp).unwrap()].damage, 0);
    assert_eq!(state.players[1].hand.len(), 2);
    apply_action_with::<false, _>(
        &mut state,
        0,
        Action::OrderGenesis { unit_id: imp },
        &Hazard,
        &mut Vec::new(),
    )
    .unwrap();
    apply_action_with::<false, _>(
        &mut state,
        1,
        Action::ChooseRandomOutcome { outcome: 0 },
        &Hazard,
        &mut Vec::new(),
    )
    .unwrap();
    assert!(state.unit_index(imp).is_none());
    assert!(state.players[1].hand.contains(&first));
    assert!(state.players[1].hand.contains(&second));
}

#[test]
fn stolen_magic_rejects_other_casters_and_invalid_target_without_mutation() {
    use sorcery_engine::cards::Keywords;
    let mut state = realm();
    let research = card_by_name("Research").unwrap();
    state.players[1].hand.push(research);
    cast(&mut state);
    let imp = state
        .units
        .iter()
        .find(|unit| unit.card.def().name == "Pith Imp")
        .unwrap()
        .id;
    let action = |caster_id, target_sq| Action::CastSpell { source: CastSource::Stolen(0), caster_id, target: CastTarget::Magic { target_sq, target_unit: None } };
    let registry = StaticScriptRegistry::build();
    assert!(
        apply_action_with::<false, _>(&mut state, 0, action(imp, None), &registry, &mut Vec::new())
            .is_err()
    );
    let index = state.unit_index(imp).unwrap();
    state.units[index].extra_keywords.0 |= Keywords::SPELLCASTER;
    let avatar = state.players[0].avatar_unit_id;
    assert!(
        apply_action_with::<false, _>(
            &mut state,
            0,
            action(avatar, None),
            &registry,
            &mut Vec::new()
        )
        .is_err()
    );
    assert!(
        apply_action_with::<false, _>(
            &mut state,
            0,
            action(imp, Some(5)),
            &registry,
            &mut Vec::new()
        )
        .is_err()
    );
    assert_eq!(
        state.pith_imp_spells(imp, 0).collect::<Vec<_>>(),
        [research]
    );
    assert!(!state.players[1].cemetery.contains(&research));
}

#[test]
fn pith_imp_can_cast_a_stolen_movement_magic() {
    use sorcery_engine::actions::expand_actions_with;
    use sorcery_engine::cards::Keywords;
    let mut state = realm();
    let card = card_by_name("Windblast").unwrap();
    state.players[1].hand.push(card);
    cast(&mut state);
    let imp = state
        .units
        .iter()
        .find(|unit| unit.card.def().name == "Pith Imp")
        .unwrap()
        .id;
    let index = state.unit_index(imp).unwrap();
    state.units[index].extra_keywords.0 |= Keywords::SPELLCASTER;
    let registry = StaticScriptRegistry::build();
    let action = expand_actions_with(&state, 0, &registry)
        .into_iter()
        .find(|action| matches!(action, Action::CastSpell { source: CastSource::Stolen(_), target: CastTarget::Movement(sorcery_engine::engine::MovementTarget::Direction(_)), .. }))
        .expect("stolen Windblast can be cast by the Imp");
    apply_action_with::<false, _>(&mut state, 0, action, &registry, &mut Vec::new()).unwrap();
    assert!(state.players[1].cemetery.contains(&card));
    assert_eq!(state.pith_imp_spells(imp, 0).count(), 0);
}

#[test]
fn lucky_charm_offers_only_sampled_spell_outcomes() {
    use sorcery_engine::state::Artifact;
    let mut found = false;
    for seed in 1..100 {
        let mut state = realm();
        state.seed = seed;
        state.players[1].hand.push(card_by_name("Valley").unwrap());
        state.players[1]
            .hand
            .push(card_by_name("Bone Spear").unwrap());
        state.players[1].hand.push(card_by_name("Lash").unwrap());
        let id = state.alloc_id();
        state.realm.artifacts.push(Artifact {
            id,
            card: card_by_name("Lucky Charm").unwrap(),
            owner: 0,
            controller: 0,
            sq: 2,
            region: Region::Surface,
            carried_by: Some(state.players[0].avatar_unit_id),
            facing: 0,
            tapped: false,
        });
        cast(&mut state);
        if state.has_pending_response() {
            assert_eq!(state.action_player(), 0);
            let options = expand_actions_without_hooks(&state, 0);
            assert_eq!(options.len(), 2);
            assert!(
                options
                    .iter()
                    .all(|choice| matches!(choice, Action::ChooseRandomOutcome { outcome: 0 | 1 }))
            );
            apply_action_with::<false, _>(
                &mut state,
                0,
                options[0],
                &StaticScriptRegistry::build(),
                &mut Vec::new(),
            )
            .unwrap();
            assert_eq!(state.players[1].hand.len(), 2);
            assert!(
                state.players[1]
                    .hand
                    .contains(&card_by_name("Valley").unwrap())
            );
            found = true;
            break;
        }
    }
    assert!(found);
}

#[test]
fn stolen_blink_chooses_the_ally_after_casting() {
    let mut state = realm();
    state.players[1].hand.push(card_by_name("Blink").unwrap());
    cast(&mut state);
    let imp = state.units.iter_mut().find(|u| u.card == card_by_name("Pith Imp").unwrap()).unwrap();
    imp.extra_keywords.0 |= sorcery_engine::cards::Keywords::SPELLCASTER;
    let action = Action::CastSpell { source: CastSource::Stolen(0), caster_id: imp.id, target: CastTarget::Magic { target_sq: None, target_unit: None } };
    let offers: Vec<_> = expand_actions_without_hooks(&state, 0).into_iter()
        .filter(|a| matches!(a, Action::CastSpell { source: CastSource::Stolen(_), target: CastTarget::Magic { .. }, .. })).collect();
    assert_eq!(offers, [action]);
    apply_action_with::<false, _>(&mut state, 0, action, &StaticScriptRegistry::build(), &mut Vec::new()).unwrap();
    assert!(expand_actions_without_hooks(&state, 0).iter().any(|a| matches!(
        a, Action::Teleport { unit_id, .. } if *unit_id == state.players[0].avatar_unit_id
    )));
}

#[test]
fn blind_random_steal_preserves_spell_ordinals_without_leaking_hand_identities() {
    use sorcery_engine::ecs::observation::{RandomSelection, observe_for_policy};
    use sorcery_engine::state::Artifact;
    let registry = StaticScriptRegistry::build();
    let view = |labels: [&str; 3]| {
        let mut state = realm();
        state.players[1].hand.extend(labels.map(|label| card_by_name(label).unwrap()));
        let id = state.alloc_id();
        let avatar = state.avatar_of(0).unwrap();
        let (sq, bearer) = (avatar.sq, avatar.id);
        state.artifacts.push(Artifact {
            id, card: card_by_name("Kythera Mechanism").unwrap(), owner: 0, controller: 0,
            sq, region: Region::Surface, carried_by: Some(bearer), facing: 0, tapped: false,
        });
        cast(&mut state);
        assert_eq!(state.action_player(), 0);
        let private = observe_for_policy(&state, 1u8.try_into().unwrap(), &registry);
        assert!(private.random.is_none() && private.visible_choices.is_empty());
        let public = observe_for_policy(&state, 0u8.try_into().unwrap(), &registry);
        let options = &public.random.as_ref().expect("chooser sees the random decision").options;
        assert_eq!(options.len(), 2);
        for (ordinal, option) in (0..2).zip(options) {
            assert_eq!(option.selection, RandomSelection::BlindSpell { ordinal });
            assert_eq!(option.action, Action::ChooseRandomOutcome { outcome: ordinal });
        }
        assert_eq!(public.visible_choices, expand_actions_without_hooks(&state, 0));
        apply_action_with::<false, _>(&mut state, 0, public.visible_choices[1], &registry, &mut Vec::new()).unwrap();
        assert_eq!(state.players[1].hand.len(), 2);
        assert_eq!(state.players[1].hand[0], card_by_name(labels[0]).unwrap());
        assert_eq!(state.players[1].hand[1], card_by_name(labels[1]).unwrap());
        public
    };
    assert_eq!(view(["Bone Spear", "Valley", "Lash"]), view(["Zap!", "Pond", "Sewer Rats"]));
}
