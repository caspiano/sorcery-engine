use sorcery_engine::session::Player;
use sorcery_engine::engine::CemeteryCard;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::observation::observe_for_policy;
use sorcery_engine::effects::{HookKind, TraceHit, summon_token_at};
use sorcery_engine::engine::{
    Action, AttackTarget, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{Artifact, GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn surface(sq: u8) -> Loc {
    Loc {
        sq,
        region: Region::Surface,
    }
}

fn rescue(cemetery_idx: Option<usize>) -> Action {
    Action::ChooseCemeteryCard { card: cemetery_idx.map(|index| CemeteryCard { owner: 0, index }) }
}

fn unit(state: &mut GameState, name: &str, player: u8, sq: u8) -> u16 {
    let id = summon_token_at(state, name, player, sq, Region::Surface).unwrap();
    let slot = state.unit_index(id).unwrap();
    state.units[slot].entered_turn = 1;
    id
}

fn realm(attacker_sq: u8) -> (GameState, u16) {
    let decks = std::array::from_fn(|_| DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    });
    let mut state = create_game_in_format(decks, 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for (sq, name, owner) in [
        (0, "Spire", 0),
        (5, "Valley", 0),
        (6, "Forge", 0),
        (7, "Wizard's Den", 1),
        (8, "Valley", 1),
        (19, "Valley", 1),
    ] {
        state.sites[usize::from(sq)] = Some(Site::played(card(name), owner, sq));
    }
    for (player, sq) in [(0, 0), (1, 19)] {
        let id = state.players[player].avatar_unit_id;
        let slot = state.unit_index(id).unwrap();
        state.units[slot].sq = sq;
        state.units[slot].region = Region::Surface;
    }
    let attacker = unit(&mut state, "Dame Britomart", 0, attacker_sq);
    (state, attacker)
}

#[track_caller]
fn act(
    state: &mut GameState,
    player: u8,
    action: Action,
    registry: &StaticScriptRegistry,
) -> Vec<TraceHit> {
    assert!(
        expand_actions_with(state, player, registry).contains(&action),
        "{action:?}"
    );
    let mut trace = Vec::new();
    apply_action_with::<true, _>(state, player, action, registry, &mut trace).unwrap();
    trace
}

#[test]
fn paid_rescue_replaces_the_site_strike_and_returns_through_the_rescued_mortals_genesis() {
    let registry = StaticScriptRegistry::build();
    let (mut state, attacker) = realm(6);
    state.sites[7].as_mut().unwrap().ward = true;
    state.sites[5] = Some(Site::played(card("Bureau of Occult Control"), 1, 5));
    state.gain_mana(0, 5);
    let mana = state.available_mana(0);
    let wizard = card("Apprentice Wizard");
    let troll = card("Bosk Troll");
    state.players[0].cemetery.extend([troll, wizard, wizard]);
    state.players[1].cemetery.push(wizard);
    state.players[0].spellbook.push(card("Zap!"));
    state.players[1].hand.push(card("Lash"));
    let warriors = [5, 6].map(|sq| unit(&mut state, "Bosk Troll", 0, sq));
    let chains = state.alloc_id();
    state.artifacts.push(Artifact {
        id: chains,
        owner: 1,
        controller: 1,
        card: card("Chains of Prometheus"),
        sq: 8,
        region: Region::Surface,
        carried_by: None,
        facing: 0,
        tapped: false,
    });

    act(
        &mut state,
        0,
        Action::MoveUnit {
            unit_id: attacker,
            dest: surface(7),
        },
        &registry,
    );
    act(
        &mut state,
        0,
        Action::ChooseMoveAttack {
            attacker_id: attacker,
            target: Some(AttackTarget::Site),
        },
        &registry,
    );
    let offers = [rescue(Some(1)), rescue(Some(2)), rescue(None)];
    assert_eq!(expand_actions_with(&state, 0, &registry), offers);
    assert_eq!(
        observe_for_policy(&state, 0u8.try_into().unwrap(), &registry).visible_choices,
        offers
    );
    assert!(state.units[state.unit_index(attacker).unwrap()].tapped);
    let before = format!("{state:?}");
    for (player, action) in [(1, rescue(Some(1))), (0, rescue(Some(0)))] {
        assert!(
            apply_action_with::<true, _>(&mut state, player, action, &registry, &mut Vec::new())
                .is_err()
        );
    }
    assert_eq!(format!("{state:?}"), before);
    act(&mut state, 0, rescue(Some(2)), &registry);
    assert_eq!(state.available_mana(0), mana);
    assert_eq!(
        state.players[0].cemetery.as_slice(),
        [troll, wizard, wizard]
    );
    assert!(state.sites[7].unwrap().ward);

    let pay = Action::ChoosePayment { pay: true };
    let decline = Action::ChoosePayment { pay: false };
    assert_eq!(expand_actions_with(&state, 0, &registry), [pay, decline]);
    let mut declined = state.clone();
    act(&mut declined, 0, decline, &registry);
    assert!(declined.sites[7].unwrap().successfully_attacked);
    assert!(!declined.sites[7].unwrap().ward);
    assert_eq!(
        declined.players[1].cemetery.as_slice(),
        [wizard, card("Lash")]
    );
    assert_eq!(
        declined.players[0].cemetery.as_slice(),
        [troll, wizard, wizard]
    );
    assert_eq!(declined.available_mana(0), mana);

    #[cfg(feature = "serde")]
    {
        use sorcery_engine::ecs::snapshot::attempt_for_parity;
        let mut replay = state.clone();
        let left = attempt_for_parity(&mut state, 1, 0, pay, &registry);
        let right = attempt_for_parity(&mut replay, 1, 0, pay, &registry);
        assert_eq!(left, right);
        assert_eq!(left["result"]["variant"], "Advanced");
        assert_eq!(left["boundary"], "waiting");
    }
    #[cfg(not(feature = "serde"))]
    act(&mut state, 0, pay, &registry);
    assert_eq!(state.available_mana(0), mana - 2);
    assert_eq!(state.players[0].cemetery.as_slice(), [troll, wizard]);
    assert_eq!(state.players[1].cemetery.as_slice(), [wizard]);
    assert_eq!(
        expand_actions_with(&state, 0, &registry),
        warriors.map(|unit_id| Action::ChooseUnit { unit_id })
    );
    act(
        &mut state,
        0,
        Action::ChooseUnit {
            unit_id: warriors[0],
        },
        &registry,
    );
    assert_eq!(state.players[0].hand.as_slice(), [card("Zap!")]);
    assert_eq!(state.players[1].hand.as_slice(), [card("Lash")]);
    assert!(state.sites[7].unwrap().ward);
    assert!(!state.sites[7].unwrap().successfully_attacked);
    assert_eq!(state.avatar_of(1).unwrap().life, 20);
    assert!(
        state
            .units
            .iter()
            .any(|unit| unit.card == wizard && unit.sq == 7 && unit.controller == 0)
    );
    assert!(!state.has_pending_response());
}

#[test]
fn defense_prevents_the_replacement_and_the_undefended_branch_can_decline_it() {
    let registry = StaticScriptRegistry::build();
    let (mut state, attacker) = realm(7);
    let defender = unit(&mut state, "Bosk Troll", 1, 7);
    let defend_slot = state.unit_index(defender).unwrap();
    state.players[0].cemetery.push(card("Apprentice Wizard"));
    state.players[1].hand.push(card("Lash"));
    act(
        &mut state,
        0,
        Action::AttackSite {
            attacker_id: attacker,
            sq: 7,
        },
        &registry,
    );
    assert!(!expand_actions_with(&state, 1, &registry).contains(&rescue(None)));
    let mut undefended = state.clone();
    act(
        &mut state,
        1,
        Action::Defend {
            units: 1 << defend_slot,
        },
        &registry,
    );
    assert!(
        state.players[0]
            .cemetery
            .contains(&card("Apprentice Wizard"))
    );
    assert!(!state.sites[7].unwrap().successfully_attacked);
    assert_eq!(state.avatar_of(1).unwrap().life, 20);
    assert!(!state.has_pending_response());

    act(&mut undefended, 1, Action::Defend { units: 0 }, &registry);
    assert_eq!(
        expand_actions_with(&undefended, 0, &registry),
        [rescue(Some(0)), rescue(None)]
    );
    act(&mut undefended, 0, rescue(None), &registry);
    assert!(undefended.sites[7].unwrap().successfully_attacked);
    assert!(undefended.avatar_of(1).unwrap().life < 20);
    assert_eq!(undefended.players[1].cemetery.as_slice(), [card("Lash")]);
    assert!(!undefended.has_pending_response());
}

#[test]
fn a_zero_power_site_strike_can_be_replaced_by_an_untaxed_rescue() {
    let registry = StaticScriptRegistry::build();
    let (mut state, attacker) = realm(7);
    let slot = state.unit_index(attacker).unwrap();
    state.units[slot].power_mod = -10;
    state.players[0].cemetery.push(card("Foot Soldier"));
    assert_eq!(state.unit_attack(&state.units[slot]), 0);
    act(
        &mut state,
        0,
        Action::AttackSite {
            attacker_id: attacker,
            sq: 7,
        },
        &registry,
    );
    let trace = act(&mut state, 0, rescue(Some(0)), &registry);
    assert!(trace.iter().any(|hit| {
        hit.card == card("Dame Britomart")
            && hit.hook_kind == HookKind::SiteAttackReplacement { sq: 7 }
    }));
    assert!(
        state
            .units
            .iter()
            .any(|unit| unit.card == card("Foot Soldier") && unit.sq == 7)
    );
    assert!(state.players[0].cemetery.is_empty());
    assert!(!state.sites[7].unwrap().successfully_attacked);
    assert!(!state.has_pending_response());
}

#[test]
fn rescue_replaces_the_attack_with_a_mortal_from_the_swapped_pile() {
    let registry = StaticScriptRegistry::build();
    let (mut state, attacker) = realm(7);
    state.sites[5] = Some(Site::played(card("Mismanaged Mortuary"), 0, 5));
    state.players[1].cemetery.push(card("Foot Soldier"));
    let before = state.avatar_of(1).unwrap().life;
    act(&mut state, 0, Action::AttackSite { attacker_id: attacker, sq: 7 }, &registry);
    let selected = Action::ChooseCemeteryCard { card: Some(CemeteryCard { owner: 1, index: 0 }) };
    assert_eq!(state.actions(Player::P0), [selected, rescue(None)]);
    act(&mut state, 0, selected, &registry);
    let rescued = state.units.iter().find(|u| u.card == card("Foot Soldier")).unwrap();
    assert_eq!((rescued.controller, rescued.owner, rescued.sq), (0, 1, 7));
    assert_eq!(state.avatar_of(1).unwrap().life, before);
    assert!(state.players[1].cemetery.is_empty());
}

#[test]
fn only_a_britomart_with_her_ability_offers_a_rescue() {
    let registry = StaticScriptRegistry::build();
    for (name, silenced, rescues) in [("Dame Britomart", false, true), ("Dame Britomart", true, false), ("Foot Soldier", false, false)] {
        let (mut state, britomart) = realm(6);
        let attacker = if name == "Dame Britomart" { britomart } else { unit(&mut state, name, 0, 6) };
        let slot = state.unit_index(attacker).unwrap();
        state.units[slot].silenced = silenced;
        state.players[0].cemetery.push(card("Apprentice Wizard"));
        act(&mut state, 0, Action::MoveUnit { unit_id: attacker, dest: surface(7) }, &registry);
        let attack = Action::ChooseMoveAttack { attacker_id: attacker, target: Some(AttackTarget::Site) };
        act(&mut state, 0, attack, &registry);
        let offered = expand_actions_with(&state, 0, &registry).contains(&rescue(Some(0)));
        assert_eq!(offered, rescues, "{name}, silenced: {silenced}");
    }
}
