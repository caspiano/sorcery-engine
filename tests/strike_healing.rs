use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{NoopRegistry, summon_token_at};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_without_hooks, create_game_in_format, strike_unit,
};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let deck = || DeckSpec {
        avatar: card("Sorcerer"),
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
    state.turn = 5;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card("Valley"), u8::from(sq == 8), sq as u8));
    }
    for (player, sq) in [(0, 0), (1, 19)] {
        let slot = state
            .unit_index(state.players[player].avatar_unit_id)
            .unwrap();
        state.units[slot].sq = sq;
        state.units[slot].life = 10;
    }
    state
}

fn spawn(state: &mut GameState, name: &str, owner: u8, sq: u8) -> u16 {
    let id = summon_token_at(state, name, owner, sq, Region::Surface).unwrap();
    let index = state.unit_index(id).unwrap();
    state.units[index].entered_turn = state.turn - 1;
    id
}

fn act(state: &mut GameState, action: Action) {
    let player = state.action_player();
    assert!(
        expand_actions_with(state, player, &NoopRegistry).contains(&action),
        "{action:?}"
    );
    apply_action_without_hooks(state, player, action).unwrap_or_else(|error| panic!("{action:?}: {error}"));
}

#[test]
fn each_printed_healing_strike_heals_against_minions_and_avatars() {
    for (name, damage) in [
        ("Blood Ravens", 1),
        ("Daperyll Vampire", 4),
        ("Renatus Trueblood", 4),
        ("Sir Galahad", 3),
        ("Vampire Bats", 2),
    ] {
        let mut state = realm();
        let attacker_id = spawn(&mut state, name, 0, 7);
        let mut avatar_fight = state.clone();
        let avatar_id = avatar_fight.players[1].avatar_unit_id;
        let avatar_slot = avatar_fight.unit_index(avatar_id).unwrap();
        avatar_fight.units[avatar_slot].sq = 7;
        act(
            &mut avatar_fight,
            Action::AttackUnit {
                attacker_id,
                target_id: avatar_id,
            },
        );
        assert_eq!(
            avatar_fight.avatar_of(1).unwrap().life,
            10 - damage,
            "{name}"
        );
        assert_eq!(
            avatar_fight.avatar_of(0).unwrap().life,
            10 + damage,
            "{name}"
        );

        let target_id = spawn(&mut state, "Bosk Troll", 1, 7);
        act(
            &mut state,
            Action::AttackUnit {
                attacker_id,
                target_id,
            },
        );
        assert_eq!(state.avatar_of(0).unwrap().life, 10 + damage, "{name}");
        if name == "Blood Ravens" {
            assert!(state.unit_index(attacker_id).is_none());
        }
    }
}

#[test]
fn healing_uses_damage_after_prevention_and_respects_source_silence() {
    let mut state = realm();
    let attacker_id = spawn(&mut state, "Daperyll Vampire", 0, 7);
    let target_id = spawn(&mut state, "Bosk Troll", 1, 7);
    let maidens = spawn(&mut state, "Shield Maidens", 1, 6);
    let maidens_slot = state.unit_index(maidens).unwrap();
    state.units[maidens_slot].tapped = true;
    let target_slot = state.unit_index(target_id).unwrap();
    state.units[target_slot].power_mod = 5;
    let attack = Action::AttackUnit {
        attacker_id,
        target_id,
    };
    let mut warded = state.clone();
    warded.units[target_slot].ward = true;
    act(&mut warded, attack);
    assert_eq!(warded.avatar_of(0).unwrap().life, 10);
    assert!(!warded.units[warded.unit_index(target_id).unwrap()].ward);

    let mut silenced = state.clone();
    let source = silenced.unit_index(attacker_id).unwrap();
    silenced.units[source].silenced = true;
    act(&mut silenced, attack);
    assert_eq!(silenced.avatar_of(0).unwrap().life, 10);

    act(&mut state, attack);
    assert_eq!(state.units[state.unit_index(target_id).unwrap()].damage, 3);
    assert_eq!(state.avatar_of(0).unwrap().life, 13);
}

#[test]
fn bare_strikes_heal_but_undefended_sites_and_deaths_door_do_not() {
    let mut state = realm();
    let source = spawn(&mut state, "Daperyll Vampire", 0, 8);
    let mut site = state.clone();
    act(
        &mut site,
        Action::AttackSite {
            attacker_id: source,
            sq: 8,
        },
    );
    assert_eq!(site.avatar_of(1).unwrap().life, 6);
    assert_eq!(site.avatar_of(0).unwrap().life, 10);

    let target = spawn(&mut state, "Bosk Troll", 1, 8);
    let mut deaths_door = state.clone();
    let avatar = deaths_door
        .unit_index(deaths_door.players[0].avatar_unit_id)
        .unwrap();
    deaths_door.units[avatar].life = 0;
    deaths_door.units[avatar].deaths_door = true;
    strike_unit(&mut deaths_door, source, target);
    assert_eq!(deaths_door.avatar_of(0).unwrap().life, 0);

    strike_unit(&mut state, source, target);
    assert_eq!(state.avatar_of(0).unwrap().life, 14);
}
