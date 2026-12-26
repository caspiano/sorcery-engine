use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};

use sorcery_engine::effects::{NoopRegistry, summon_token_at};
use sorcery_engine::engine::{
    Action, DeckChoice, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site, Unit};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}
fn realm() -> GameState {
    let deck = || DeckSpec {
        avatar: card_by_name("Avatar of Air").unwrap(),
        spellbook: vec![],
        atlas: vec![],
        collection: vec![],
    };
    let mut state = create_game_in_format([deck(), deck()], 17, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = Some(Site::played(card_by_name("Valley").unwrap(), 1, sq as u8));
    }
    for (player, square) in [(0, 19), (1, 18)] {
        let index = state
            .unit_index(state.players[player].avatar_unit_id)
            .unwrap();
        state.units[index].sq = square;
    }
    state
}

fn unit(state: &GameState, id: u16) -> &Unit {
    &state.units[state.unit_index(id).unwrap()]
}

fn act(state: &mut GameState, action: Action) -> Result<(), &'static str> {
    apply_action_with::<false, _>(
        state,
        state.active_player,
        action,
        &NoopRegistry,
        &mut vec![],
    )
}

fn hit(state: &mut GameState, killer: u16, target: u16) {
    sorcery_engine::engine::strike_unit(state, killer, target);
    sorcery_engine::engine::check_state_based(state);
}

#[test]
fn kill_banishment_removes_realm_copies_and_only_searches_the_owner() {
    let mut s = realm();
    let reaper = summon_token_at(&mut s, "Grim Reaper", 0, 6, Region::Surface).unwrap();
    let victim = summon_token_at(&mut s, "Apprentice Wizard", 1, 6, Region::Surface).unwrap();
    let copy = summon_token_at(&mut s, "Apprentice Wizard", 0, 8, Region::Surface).unwrap();
    let i = s.unit_index(victim).unwrap();
    s.units[i].controller = 0;
    let id = card("Apprentice Wizard");
    let spare = card("Zap!");
    for seat in &mut s.players {
        seat.hand = vec![id, spare, id];
        seat.spellbook = vec![spare, id, spare, id].into();
        seat.cemetery.push(id);
    }
    let mut control = s.clone();
    let i = control.unit_index(reaper).unwrap();
    control.units[i].silenced = true;
    hit(&mut control, reaper, victim);
    assert!(control.unit_index(copy).is_some());
    assert_eq!(control.players[1].hand.len(), 3);
    hit(&mut s, reaper, victim);
    assert!(s.unit_index(copy).is_none() && s.unit_index(victim).is_none());
    assert_eq!(s.players[1].hand, vec![spare]);
    assert_eq!(s.players[1].spellbook.as_slice(), &[spare, spare]);
    assert!(s.players[1].cemetery.is_empty());
    assert_eq!(
        s.players[1].banished.iter().filter(|&&c| c == id).count(),
        6
    );
    assert_eq!(s.players[0].hand.len(), 3);
    assert_eq!(s.players[0].spellbook.len(), 4);
    assert_eq!(s.players[0].cemetery.len(), 1);
}

#[test]
fn vengeance_offers_last_turn_killers_and_strikes_only_the_chosen_one() {
    let mut s = realm();
    s.sites[1] = Some(Site::played(card("Spire"), 1, 1));
    let mut choices = vec![];
    for sq in [5, 7] {
        let killer = summon_token_at(&mut s, "Hellhounds", 0, sq, Region::Surface).unwrap();
        let victim = summon_token_at(&mut s, "Apprentice Wizard", 1, sq, Region::Surface).unwrap();
        hit(&mut s, killer, victim);
        choices.push(Action::ChooseGenesisTarget {
            id: Some(killer),
            at: Some(Loc {
                sq,
                region: Region::Surface,
            }),
        });
    }
    s.players[1].spellbook = vec![card("Bitter Departed")].into();
    act(&mut s, Action::EndTurn).unwrap();
    act(
        &mut s,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
    )
    .unwrap();
    let mut expired = s.clone();
    let cast = Action::CastMinion {
        hand_idx: 0,
        sq: 6,
        region: Region::Surface,
    };
    act(&mut s, cast).unwrap();
    let offers = expand_actions_with(&s, 1, &NoopRegistry);
    for action in &choices {
        assert!(offers.contains(action), "{offers:?}");
    }
    let mut decline = s.clone();
    act(
        &mut decline,
        Action::ChooseGenesisTarget { id: None, at: None },
    )
    .unwrap();
    assert!(
        decline
            .units
            .iter()
            .any(|u| u.card == card("Bitter Departed") && u.sq == 6)
    );
    act(&mut s, choices[1]).unwrap();
    assert!(
        s.units
            .iter()
            .any(|u| u.card == card("Bitter Departed") && u.sq == 7)
    );
    for (i, action) in choices.iter().enumerate() {
        if let Action::ChooseGenesisTarget { id: Some(k), .. } = action {
            assert_eq!(unit(&s, *k).damage, if i == 1 { 2 } else { 0 });
        }
    }
    for player in [0, 1] {
        expired.players[player].spellbook.push(card("Zap!"));
        act(&mut expired, Action::EndTurn).unwrap();
        act(
            &mut expired,
            Action::DrawChoice {
                deck: DeckChoice::Spellbook,
            },
        )
        .unwrap();
    }
    act(&mut expired, cast).unwrap();
    assert!(
        !expand_actions_with(&expired, 1, &NoopRegistry)
            .iter()
            .any(|a| matches!(a, Action::ChooseGenesisTarget { .. }))
    );
}

#[test]
fn token_copy_disappears_without_entering_a_card_zone() {
    let mut s = realm();
    let killer = summon_token_at(&mut s, "Grim Reaper", 0, 6, Region::Surface).unwrap();
    let victim = summon_token_at(&mut s, "Foot Soldier", 1, 6, Region::Surface).unwrap();
    let copy = summon_token_at(&mut s, "Foot Soldier", 1, 9, Region::Surface).unwrap();
    hit(&mut s, killer, victim);
    assert!(s.unit_index(victim).is_none() && s.unit_index(copy).is_none());
    assert!(s.players[1].banished.is_empty() && s.players[1].cemetery.is_empty());
}
