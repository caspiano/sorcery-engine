use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::card_by_name;
use sorcery_engine::effects::{NoopRegistry, summon_token_at};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region, bit};
use sorcery_engine::state::{Artifact, Aura, GameFormat, GameState, Phase, Site};

fn setup() -> GameState {
    let deck = || DeckSpec {
        avatar: card_by_name("Sorcerer").unwrap(),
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
    state.turn = 2;
    for (square, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(
            card_by_name("Valley").unwrap(),
            0,
            square as u8,
        ));
    }
    state
}

fn troll(state: &mut GameState, owner: u8, square: u8) -> u16 {
    let id = summon_token_at(state, "Bosk Troll", owner, square, Region::Surface).unwrap();
    let slot = state.unit_index(id).unwrap();
    state.units[slot].entered_turn = 1;
    id
}

fn stealthy_troll(state: &mut GameState, square: u8) -> u16 {
    let id = troll(state, 0, square);
    let slot = state.unit_index(id).unwrap();
    state.units[slot].stealth = true;
    state.units[slot].power_mod = 5;
    id
}

fn equip(state: &mut GameState, bearer: u16) {
    let unit = state.units[state.unit_index(bearer).unwrap()];
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id,
        card: card_by_name("Truesight Crossbow").unwrap(),
        owner: unit.owner,
        controller: unit.controller,
        sq: unit.sq,
        region: unit.region,
        carried_by: Some(bearer),
        facing: 0,
        tapped: false,
    });
}

fn rain(state: &mut GameState, square: u8) {
    let id = state.alloc_id();
    state.auras.push(Aura {
        mesmerism: None,
        id,
        card: card_by_name("Acid Rain").unwrap(),
        owner: 0,
        controller: 0,
        sq_mask: bit(square),
        entered_turn: 1,
        entered_at: 1,
        border: None,
        animation: None,
        copied_from: None,
    });
}

#[track_caller]
fn act(state: &mut GameState, player: u8, action: Action) {
    assert!(
        expand_actions_with(state, player, &NoopRegistry).contains(&action),
        "missing {action:?}"
    );
    apply_action_with::<false, _>(state, player, action, &NoopRegistry, &mut vec![]).unwrap();
}

#[track_caller]
fn refuse(state: &mut GameState, player: u8, action: Action) {
    assert!(!expand_actions_with(state, player, &NoopRegistry).contains(&action));
    let before = format!("{state:?}");
    assert!(
        apply_action_with::<false, _>(state, player, action, &NoopRegistry, &mut vec![]).is_err()
    );
    assert_eq!(format!("{state:?}"), before);
}

#[test]
fn crossbow_bearer_alone_can_defend_a_stealth_attack() {
    let mut original = setup();
    let attacker = stealthy_troll(&mut original, 6);
    let target = troll(&mut original, 1, 6);
    let bearer = troll(&mut original, 1, 7);
    let other = troll(&mut original, 1, 6);
    let attack = Action::AttackUnit {
        attacker_id: attacker,
        target_id: target,
    };
    let defense = |unit| Action::Defend {
        units: 1 << original.unit_index(unit).unwrap(),
    };

    for (crossbow, acid) in [(false, false), (true, true), (true, false)] {
        let mut state = original.clone();
        if crossbow {
            equip(&mut state, bearer);
        }
        if acid {
            rain(&mut state, 7);
        }
        // Silence of the unit still permits abilities granted by equipment.
        let slot = state.unit_index(bearer).unwrap();
        state.units[slot].silenced = true;
        act(&mut state, 0, attack);

        if !crossbow || acid {
            assert!(!state.has_pending_response());
            assert!(state.unit_index(target).is_none());
            let attacker = state.units[state.unit_index(attacker).unwrap()];
            assert!(!attacker.stealth);
            continue;
        }
        assert_eq!(state.action_player(), 1);
        assert!(state.units[state.unit_index(attacker).unwrap()].stealth);
        refuse(&mut state, 1, defense(other));
        refuse(&mut state, 0, defense(bearer));
        act(&mut state, 1, defense(bearer));
        assert_eq!(state.units[state.unit_index(bearer).unwrap()].sq, 6);
        assert!(state.units[state.unit_index(attacker).unwrap()].stealth);
        act(&mut state, 1, Action::StayInFight { stay: false });
        assert!(state.unit_index(bearer).is_none());
        assert_eq!(state.units[state.unit_index(target).unwrap()].damage, 0);
        assert!(!state.units[state.unit_index(attacker).unwrap()].stealth);
    }
}

#[test]
fn crossbow_bearer_alone_can_intercept_until_the_mover_strikes() {
    let mut original = setup();
    let mover = stealthy_troll(&mut original, 5);
    let bearer = troll(&mut original, 1, 6);
    let other = troll(&mut original, 1, 6);
    let step = Action::MoveUnit {
        unit_id: mover,
        dest: Loc {
            sq: 6,
            region: Region::Surface,
        },
    };
    let pass_attack = Action::ChooseMoveAttack {
        attacker_id: mover,
        target: None,
    };
    let intercept = |id| Action::Intercept { unit_id: Some(id) };

    let mut ordinary = original.clone();
    act(&mut ordinary, 0, step);
    act(&mut ordinary, 0, pass_attack);
    assert!(!ordinary.has_pending_response());
    assert!(ordinary.units[ordinary.unit_index(mover).unwrap()].stealth);

    equip(&mut original, bearer);
    act(&mut original, 0, step);
    act(&mut original, 0, pass_attack);
    assert_eq!(original.action_player(), 1);
    refuse(&mut original, 1, intercept(other));
    refuse(&mut original, 0, intercept(bearer));
    act(&mut original, 1, intercept(bearer));
    assert!(original.unit_index(bearer).is_none());
    assert!(!original.units[original.unit_index(mover).unwrap()].stealth);
    // All interceptors must join before the fight. Losing Stealth on a
    // strike does not open another interception of the same move.
    refuse(&mut original, 1, intercept(other));
    assert!(!original.units[original.unit_index(other).unwrap()].tapped);
    assert!(!original.has_pending_response());
}
