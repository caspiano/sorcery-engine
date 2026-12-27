use sorcery_engine::engine::ResponseTarget;
use sorcery_engine::actions::expand_actions_without_hooks;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::{observation::observe_for_policy};
use sorcery_engine::effects::{NoopRegistry, summon_token_at};
use sorcery_engine::engine::{
    Action, CastSource, DeckChoice, DeckSpec, apply_action_without_hooks, create_game_in_format,
};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm(first: u8) -> GameState {
    let decks = std::array::from_fn(|_| DeckSpec {
        avatar: card("Avatar of Earth"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    });
    let mut state =
        create_game_in_format(decks, 1, first, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        let player = u8::from(matches!(sq, 7 | 12 | 13 | 14));
        *site = Some(Site::played(card("Valley"), player, sq as u8));
    }
    for (player, sq) in [(0, 0), (1, 14)] {
        let avatar = state.players[player].avatar_unit_id;
        let index = state.unit_index(avatar).unwrap();
        state.units[index].sq = sq;
        state.units[index].region = Region::Surface;
    }
    state
}

fn summon(state: &mut GameState, name: &str, player: u8, sq: u8) -> u16 {
    let id = summon_token_at(state, name, player, sq, Region::Surface).unwrap();
    let index = state.unit_index(id).unwrap();
    state.units[index].entered_turn = state.turn - 1;
    id
}

fn play(state: &mut GameState, player: u8, action: Action) {
    assert!(
        expand_actions_without_hooks(state, player).contains(&action),
        "missing {action:?} for {player}"
    );
    apply_action_without_hooks(state, player, action).unwrap();
}

fn attack_site(state: &mut GameState) -> u16 {
    let attacker = summon(state, "Hellhounds", 0, 12);
    play(
        state,
        0,
        Action::AttackSite {
            attacker_id: attacker,
            sq: 12,
        },
    );
    attacker
}

fn defend(state: &mut GameState, id: u16) {
    let units = 1 << state.unit_index(id).unwrap();
    play(state, 1, Action::Defend { units });
}

fn valor(source: CastSource, caster_id: u16, defender_id: u16) -> Action {
    Action::CastResponse { source, caster_id, target: ResponseTarget::Defender(defender_id) }
}

#[test]
fn valor_offers_only_arrived_defenders_and_boosts_power_before_the_fight() {
    let mut state = realm(0);
    state.players[1].hand.extend([card("Valor"), card("Valor")]);
    let defender = summon(&mut state, "Common Cottagers", 1, 7);
    let other = summon(&mut state, "Common Cottagers", 1, 13);
    let caster = state.players[1].avatar_unit_id;
    let cast = valor(CastSource::Hand(0), caster, defender);

    let attacker = attack_site(&mut state);
    assert!(!expand_actions_without_hooks(&state, 1).contains(&cast));
    assert!(apply_action_without_hooks(&mut state, 1, cast).is_err());
    defend(&mut state, defender);
    assert_eq!(state.units[state.unit_index(defender).unwrap()].sq, 12);
    let offered = expand_actions_without_hooks(&state, 1);
    assert!(offered.contains(&cast));
    assert_eq!(sorcery_engine::engine::offered_spell(&state, 1, cast), Some(card("Valor")));
    let unrelated = valor(CastSource::Hand(0), caster, other);
    assert!(!offered.contains(&unrelated));
    assert!(apply_action_without_hooks(&mut state, 1, unrelated).is_err());
    assert!(apply_action_without_hooks(&mut state, 0, cast).is_err());
    assert_eq!(expand_actions_without_hooks(&state, 1), offered);

    play(&mut state, 1, cast);
    let unit = &state.units[state.unit_index(defender).unwrap()];
    assert_eq!((state.unit_attack(unit), state.unit_defence(unit)), (6, 6));
    assert!(state.unit_index(attacker).is_some());
    play(&mut state, 1, Action::PassDefenseResponses);
    assert!(state.unit_index(attacker).is_none());
    assert!(state.unit_index(defender).is_some());
    assert_eq!(state.players[1].cemetery.as_slice(), &[card("Valor")]);
    assert_eq!(state.players[1].hand.as_slice(), &[card("Valor")]);
    assert!(!state.has_pending_response());

    play(&mut state, 0, Action::EndTurn);
    let unit = &state.units[state.unit_index(defender).unwrap()];
    assert_eq!(state.unit_attack(unit), 2);
}

#[test]
fn valor_is_unavailable_in_main_and_when_a_unit_fights_in_its_own_defense() {
    let mut state = realm(0);
    state.players[0].hand.push(card("Valor"));
    state.players[1].hand.push(card("Valor"));
    assert!(!expand_actions_without_hooks(&state, 0).iter().any(|action| matches!(
        action,
        Action::CastMagic { hand_idx: 0, .. }
            | Action::CastSpell {
                source: CastSource::Hand(0),
                ..
            }
    )));
    let target = summon(&mut state, "Common Cottagers", 1, 12);
    let attacker = summon(&mut state, "Hellhounds", 0, 12);
    play(
        &mut state,
        0,
        Action::AttackUnit {
            attacker_id: attacker,
            target_id: target,
        },
    );
    let caster = state.players[1].avatar_unit_id;
    assert!(apply_action_without_hooks(&mut state, 1, valor(CastSource::Hand(0), caster, target)).is_err());
    assert!(
        state.players[1]
            .cemetery
            .iter()
            .all(|&card_id| card_id != card("Valor"))
    );
}

#[test]
fn a_private_valor_uses_the_omphalos_slot_and_resumes_the_defense() {
    let mut state = realm(1);
    state.players[1].hand.push(card("Algor Omphalos"));
    play(
        &mut state,
        1,
        Action::CastArtifact {
            hand_idx: 0,
            sq: 14,
            region: Region::Surface,
        },
    );
    let holder = state.artifacts.last().unwrap().id;
    state.players[1].spellbook.push(card("Valor"));
    state.players[0].spellbook.push(card("Toolbox"));
    play(&mut state, 1, Action::EndTurn);
    play(
        &mut state,
        0,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
    );
    let defender = summon(&mut state, "Common Cottagers", 1, 7);
    let attacker = attack_site(&mut state);
    defend(&mut state, defender);

    let cast = valor(CastSource::Private(0), holder, defender);
    assert_eq!(state.private_spell_at(holder, 0, 1), Some(card("Valor")));
    assert_eq!(state.private_spell_at(holder, 0, 0), None);
    assert!(
        observe_for_policy(&state, 1u8.try_into().unwrap(), &NoopRegistry)
            .visible_choices
            .contains(&cast)
    );
    assert!(
        !observe_for_policy(&state, 0u8.try_into().unwrap(), &NoopRegistry)
            .visible_choices
            .contains(&cast)
    );
    play(&mut state, 1, cast);

    assert!(state.unit_index(attacker).is_none());
    assert!(state.unit_index(defender).is_some());
    assert_eq!(state.players[1].cemetery.as_slice(), &[card("Valor")]);
    assert!(state.players[1].hand.is_empty());
    assert_eq!(state.private_spell_at(holder, 0, 1), None);
}

#[test]
fn sturmgeist_can_cancel_valor_and_the_paid_spell_and_fight_still_finalize() {
    let mut state = realm(0);
    state.players[1].hand.push(card("Valor"));
    let caster = summon(&mut state, "Apprentice Wizard", 1, 17);
    summon(&mut state, "Sturmgeist", 0, 17);
    let defender = summon(&mut state, "Common Cottagers", 1, 7);
    let attacker = attack_site(&mut state);
    defend(&mut state, defender);
    play(&mut state, 1, valor(CastSource::Hand(0), caster, defender));

    assert!(state.unit_index(caster).is_none());
    assert!(state.unit_index(defender).is_none());
    assert!(state.unit_index(attacker).is_some());
    assert_eq!(
        state.players[1]
            .cemetery
            .iter()
            .filter(|&&id| id == card("Valor"))
            .count(),
        1
    );
    assert!(!state.has_pending_response());
}

#[test]
fn enchantress_can_animate_before_valor_changes_defender_power() {
    let mut state = realm(0);
    let caster = state.players[1].avatar_unit_id;
    let caster_index = state.unit_index(caster).unwrap();
    state.units[caster_index].card = card("Enchantress");
    let aura_id = state.alloc_id();
    state.auras.push(sorcery_engine::state::Aura {
        animation: None,
        copied_from: None,
        mesmerism: None,
        owner: 1,
        id: aura_id,
        card: card("Flood"),
        controller: 1,
        sq_mask: [8, 9, 13, 14]
            .into_iter()
            .map(sorcery_engine::grid::bit)
            .sum(),
        entered_turn: 4,
        entered_at: 0,
        border: None,
    });
    state.players[1].hand.push(card("Valor"));
    let defender = summon(&mut state, "Common Cottagers", 1, 7);
    let attacker = attack_site(&mut state);
    defend(&mut state, defender);
    play(&mut state, 1, valor(CastSource::Hand(0), caster, defender));

    assert!(state.players[1].hand.is_empty());
    assert!(state.players[1].cemetery.is_empty());
    let unit = &state.units[state.unit_index(defender).unwrap()];
    assert_eq!(state.unit_attack(unit), 2);
    play(
        &mut state,
        1,
        Action::AnimateAura {
            aura_id: Some(aura_id),
        },
    );

    assert!(state.unit_index(aura_id).is_some());
    assert!(state.unit_index(attacker).is_none());
    assert!(state.unit_index(defender).is_some());
    assert_eq!(state.players[1].cemetery.as_slice(), &[card("Valor")]);
}
