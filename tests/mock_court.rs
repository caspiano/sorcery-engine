//! Mock Court: "Ordinary minions cost an additional (1) to summon." One that isn't paid for is
//! banished. The player who summons several at once pays for as many as they can, and chooses which.
use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::observation::observe;
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{Action, DeckSpec, SiteSelection, apply_action_with, create_game_with_first};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameState, Phase, Site};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

/// Every site is player 0's, whose Avatar stands on 2. Each of the last `courts` is a Mock Court.
fn realm(courts: usize) -> GameState {
    let decks = std::array::from_fn(|_| DeckSpec {
        avatar: card("Sorcerer"), atlas: vec![], spellbook: vec![], collection: vec![],
    });
    let mut state = create_game_with_first(decks, 1, 0);
    (state.phase, state.turn) = (Phase::Main, 5);
    for (sq, site) in state.sites.iter_mut().enumerate() {
        let name = match sq {
            _ if sq + courts >= 20 => "Mock Court",
            5 | 10 => "Spire",
            15 | 16 => "Arid Desert",
            17 => "Pond",
            _ => "Valley",
        };
        *site = Some(Site::played(card(name), 0, sq as u8));
    }
    state
}

fn offers(state: &GameState) -> Vec<Action> {
    expand_actions_with(state, state.action_player(), &StaticScriptRegistry::build())
}

#[track_caller]
fn act(state: &mut GameState, action: Action) {
    let offered = offers(state);
    assert!(offered.contains(&action), "{action:?} among {offered:?}");
    let player = state.action_player();
    apply_action_with::<false, _>(state, player, action, &StaticScriptRegistry::build(), &mut vec![]).unwrap();
}

fn leave_mana(state: &mut GameState, mana: u16) {
    let spare = state.available_mana(0) - mana;
    assert!(state.pay_mana(0, spare as u8));
}

fn cast(state: &mut GameState, name: &str, mana_left: u16, target_sq: Option<u8>, target_unit: Option<u16>) {
    let cost = card(name).def().cost.unwrap();
    leave_mana(state, mana_left + u16::from(cost));
    state.players[0].hand = vec![card(name)];
    let caster_id = state.players[0].avatar_unit_id;
    act(state, Action::CastMagic { hand_idx: 0, caster_id, target_sq, target_unit });
}

/// A choice of which sites get their minion.
fn sites(chosen: &[u8]) -> Action {
    Action::ChooseSites { sites: SiteSelection::Subset(chosen.iter().fold(0, |mask, sq| mask | 1 << sq)) }
}

#[track_caller]
fn assert_offers(state: &GameState, expected: &[&[u8]]) {
    let offered = offers(state);
    assert_eq!(offered.len(), expected.len(), "{offered:?}");
    for chosen in expected {
        assert!(offered.contains(&sites(chosen)), "{chosen:?} among {offered:?}");
    }
}

fn places(state: &GameState, name: &str) -> Vec<u8> {
    let mut found: Vec<_> = state.units.iter().filter(|unit| unit.card == card(name)).map(|unit| unit.sq).collect();
    found.sort_unstable();
    found
}

/// Casts Golden Dawn and deals these cards to squares 0, 1, 2 and so on.
fn golden_dawn(state: &mut GameState, dealt: &[&str], mana_left: u16) {
    state.players[0].spellbook = dealt.iter().rev().map(|name| card(name)).collect::<Vec<_>>().into();
    cast(state, "Golden Dawn", mana_left, None, None);
    for sq in 0..4 {
        let deal = Action::ChooseSquare { sq: Some(sq) };
        if offers(state).contains(&deal) {
            act(state, deal);
        }
    }
}

/// Puts the minions that entered together in the order offered.
fn order_entrants(state: &mut GameState) {
    while let Some(&first @ Action::OrderPassiveEntry { .. }) = offers(state).first() {
        act(state, first);
    }
    assert!(!state.has_pending_response());
}

const ROW: [&str; 5] = ["Wild Boars", "Autumn Unicorn", "Plague Rat", "Zap!", "Foot Soldier"];

#[test]
fn golden_dawn_lets_the_player_choose_which_minions_to_pay_for() {
    let mut state = realm(1);
    golden_dawn(&mut state, &ROW, 2);
    assert_offers(&state, &[&[0, 1, 2], &[0, 1, 4], &[1, 2, 4]]);
    assert!(state.units.iter().all(|unit| unit.is_avatar), "they enter together");
    for viewer in 0..2 {
        let seen = observe(&state, viewer.try_into().unwrap(), &StaticScriptRegistry::build()).revealed_spells;
        assert_eq!(seen, ["Wild Boars", "Autumn Unicorn", "Plague Rat", "Foot Soldier"].map(card));
    }
    assert_eq!(state.pending_choice_source(sorcery_engine::session::Player::P0, sites(&[1, 2, 4])), Some(card("Golden Dawn")));
    act(&mut state, sites(&[1, 2, 4]));
    order_entrants(&mut state);
    assert!(places(&state, "Wild Boars").is_empty());
    assert_eq!((places(&state, "Autumn Unicorn"), places(&state, "Plague Rat"), places(&state, "Foot Soldier")), (vec![1], vec![2], vec![4]));
    assert_eq!(state.players[0].banished.as_slice(), [card("Wild Boars")]);
    assert_eq!(state.available_mana(0), 0);
}

#[test]
fn golden_dawn_asks_nothing_when_all_or_none_can_be_paid_for() {
    for (mana, entered) in [(3, 3), (0, 0)] {
        let mut state = realm(1);
        golden_dawn(&mut state, &ROW, mana);
        order_entrants(&mut state);
        let ordinary: usize = ["Wild Boars", "Plague Rat", "Foot Soldier"].iter().map(|name| places(&state, name).len()).sum();
        assert_eq!((ordinary, places(&state, "Autumn Unicorn")), (entered, vec![1]), "{mana} mana");
        assert_eq!(state.available_mana(0), 0);
    }
}

#[test]
fn two_mock_courts_charge_twice_for_each_minion() {
    let mut state = realm(2);
    golden_dawn(&mut state, &ROW, 3);
    assert_offers(&state, &[&[0, 1], &[1, 2], &[1, 4]]);
    act(&mut state, sites(&[1, 4]));
    order_entrants(&mut state);
    assert_eq!((places(&state, "Foot Soldier"), state.available_mana(0)), (vec![4], 1));
}

#[test]
fn a_minion_that_cannot_enter_is_not_paid_for() {
    let mut state = realm(1);
    state.sites[0] = Some(Site::played(card("Gnome Hollows"), 0, 0));
    golden_dawn(&mut state, &["Roaming Monster", "Zap!", "Plague Rat", "Zap!", "Zap!"], 1);
    assert!(!state.has_pending_response(), "only 1 minion can enter");
    assert_eq!((places(&state, "Roaming Monster"), places(&state, "Plague Rat")), (vec![], vec![2]));
    assert_eq!(state.players[0].banished.as_slice(), [card("Roaming Monster")]);
    assert_eq!(state.available_mana(0), 0);
}

fn master_necromancer(state: &mut GameState, mana_left: u16) {
    leave_mana(state, 5 + mana_left);
    state.players[0].hand = vec![card("Master Necromancer")];
    act(state, Action::CastMinion { hand_idx: 0, sq: 7, region: Region::Surface });
}

#[test]
fn master_necromancer_lets_the_player_choose_where_the_skeletons_go() {
    let mut state = realm(1);
    master_necromancer(&mut state, 2);
    assert_offers(&state, &[&[2, 6], &[2, 8], &[2, 12], &[6, 8], &[6, 12], &[8, 12]]);
    act(&mut state, sites(&[8, 12]));
    assert!(!state.has_pending_response());
    assert_eq!((places(&state, "Skeleton"), state.available_mana(0)), (vec![8, 12], 0));

    for (mana, skeletons) in [(4, vec![2, 6, 8, 12]), (0, vec![])] {
        let mut state = realm(1);
        master_necromancer(&mut state, mana);
        assert!(!state.has_pending_response());
        assert_eq!(places(&state, "Skeleton"), skeletons);
    }
}

/// The site she entered sees her arrive after her Genesis.
#[test]
fn master_necromancer_arrives_once_the_skeletons_are_chosen() {
    let mut state = realm(1);
    state.sites[7] = Some(Site::played(card("Bottomless Pit"), 0, 7));
    master_necromancer(&mut state, 1);
    let unit_id = state.units.last().unwrap().id;
    act(&mut state, Action::OrderGenesis { unit_id });
    assert_eq!(places(&state, "Master Necromancer"), [7]);
    act(&mut state, sites(&[6]));
    assert_eq!((places(&state, "Master Necromancer"), places(&state, "Skeleton")), (vec![], vec![6]));
    assert!(!state.has_pending_response());
}

#[test]
fn invasion_lets_the_player_choose_where_the_foot_soldiers_land() {
    for (mana, options) in [(1, vec![vec![6], vec![7], vec![11]]), (2, vec![vec![6, 7], vec![6, 11], vec![7, 11]]), (3, vec![]), (0, vec![])] {
        let mut state = realm(1);
        for sq in [6, 7, 11, 12] {
            state.sites[sq].as_mut().unwrap().controller = 1;
        }
        summon_token_at(&mut state, "Autumn Unicorn", 1, 12, Region::Surface).unwrap();
        leave_mana(&mut state, 6 + mana);
        state.players[0].hand = vec![card("Invasion")];
        act(&mut state, Action::CastAura { hand_idx: 0, anchor_sq: 6 });
        act(&mut state, Action::EndTurn);
        if options.is_empty() {
            assert_eq!(places(&state, "Foot Soldier"), if mana == 3 { vec![6, 7, 11] } else { vec![] });
        } else {
            assert_offers(&state, &options.iter().map(Vec::as_slice).collect::<Vec<_>>());
            assert_eq!(state.active_player, 0);
            let last = options.last().unwrap();
            act(&mut state, sites(last));
            assert_eq!(&places(&state, "Foot Soldier"), last);
        }
        assert_eq!(state.active_player, 1, "the turn ends");
    }
}

#[test]
fn midland_army_lets_the_player_choose_where_the_foot_soldiers_go() {
    let mut state = realm(1);
    let army = summon_token_at(&mut state, "Midland Army", 0, 6, Region::Surface).unwrap();
    sorcery_engine::effects::deal_damage_to_unit_id(&mut state, army, 7);
    state.sites[1] = None;
    cast(&mut state, "Zap!", 3, Some(6), Some(army));
    assert_offers(&state, &[&[5, 6, 7], &[5, 6, 11], &[5, 7, 11], &[6, 7, 11]]);
    act(&mut state, sites(&[6, 7, 11]));
    assert!(state.unit_index(army).is_none() && !state.has_pending_response());
    assert_eq!((places(&state, "Foot Soldier"), state.available_mana(0)), (vec![6, 7, 11], 0));
}

#[test]
fn undead_ambush_lets_the_player_choose_where_the_skeletons_go() {
    let mut state = realm(1);
    let enemy = summon_token_at(&mut state, "Autumn Unicorn", 1, 5, Region::Surface).unwrap();
    cast(&mut state, "Undead Ambush", 1, Some(5), Some(enemy));
    assert_offers(&state, &[&[0], &[6], &[10]]);
    act(&mut state, sites(&[10]));
    assert_eq!((places(&state, "Skeleton"), state.available_mana(0)), (vec![10], 0));
}

#[test]
fn rat_king_lets_the_player_choose_which_rats_to_pay_for() {
    let mut state = realm(1);
    state.players[0].spellbook = ["Foot Soldier", "Plague Rat", "Plague Rat"].map(card).to_vec().into();
    leave_mana(&mut state, 3 + 1);
    state.players[0].hand = vec![card("Rat King")];
    act(&mut state, Action::CastMinion { hand_idx: 0, sq: 7, region: Region::Surface });
    for sq in [2, 6] {
        act(&mut state, Action::SummonRevealed { card: card("Plague Rat"), sq, region: Region::Surface });
    }
    assert_offers(&state, &[&[2], &[6]]);
    act(&mut state, sites(&[6]));
    assert!(!state.has_pending_response());
    assert_eq!((places(&state, "Plague Rat"), state.available_mana(0)), (vec![6], 0));
    assert_eq!(state.players[0].banished.as_slice(), [card("Plague Rat")]);
}

/// Both go to one site, so the player names the card.
#[test]
fn harvest_festival_lets_the_player_choose_which_townsfolk_to_pay_for() {
    let folk = ["Eltham Townsfolk", "Serava Townsfolk"];
    for (paid, unpaid) in [(0, 1), (1, 0)] {
        let mut state = realm(1);
        state.players[0].collection.extend(folk.map(card));
        cast(&mut state, "Harvest Festival", 1, Some(1), None);
        let summon = |name| Action::SummonRevealed { card: card(name), sq: 1, region: Region::Surface };
        assert_eq!(offers(&state), folk.map(summon));
        act(&mut state, summon(folk[paid]));
        assert!(!state.has_pending_response());
        assert_eq!((places(&state, folk[paid]), places(&state, folk[unpaid])), (vec![1], vec![]));
        assert_eq!(state.players[0].banished.as_slice(), [card(folk[unpaid])]);
        assert_eq!(state.available_mana(0), 0);
    }
}
