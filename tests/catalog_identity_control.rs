use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{summon_token, summon_token_at};
use sorcery_engine::engine::{Action, DeckChoice, DeckSpec, Picks, apply_action_with, create_game_in_format, Activation};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site, Unit};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap_or_else(|| panic!("unknown card: {name}"))
}

fn unit(state: &GameState, id: u16) -> Unit {
    state.units[state.unit_index(id).unwrap()]
}

fn unit_mut(state: &mut GameState, id: u16) -> &mut Unit {
    let idx = state.unit_index(id).unwrap();
    &mut state.units[idx]
}

fn alive(state: &GameState, id: u16) -> bool {
    sorcery_engine::effects::unit_is_alive(state, id)
}

fn set_mana(state: &mut GameState, player: u8, amount: u16) {
    let current = state.available_mana(player);
    if current > amount {
        state.pay_mana(player, (current - amount) as u8);
    } else if amount > current {
        state.gain_mana(player, (amount - current) as u8);
    }
}

/// Sites cycle Valley, Spire, Arid Desert, Stream, so each element has five sources.
fn realm() -> GameState {
    let deck = || DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![card("Valley"); 15],
        spellbook: vec![card("Foot Soldier"); 30],
        collection: vec![],
    };
    let mut state = create_game_in_format([deck(), deck()], 7, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, site) in state.sites.iter_mut().enumerate() {
        let name = ["Valley", "Spire", "Arid Desert", "Stream"][sq % 4];
        *site = Some(Site::played(card(name), 0, sq as u8));
    }
    state.sites[19].as_mut().unwrap().controller = 1;
    let p0_av = state.players[0].avatar_unit_id;
    let p1_av = state.players[1].avatar_unit_id;
    unit_mut(&mut state, p0_av).sq = 0;
    unit_mut(&mut state, p1_av).sq = 19;
    state.players[0].hand.clear();
    state.players[1].hand.clear();
    set_mana(&mut state, 0, 20);
    set_mana(&mut state, 1, 20);
    state
}

fn registry() -> StaticScriptRegistry {
    StaticScriptRegistry::build()
}

fn apply(state: &mut GameState, player: u8, action: Action) -> Result<(), &'static str> {
    apply_action_with::<false, _>(state, player, action, &registry(), &mut Vec::new())
}

fn act(state: &mut GameState, player: u8, action: Action) {
    apply(state, player, action).unwrap_or_else(|e| panic!("{action:?}: {e}"));
}

fn actions(state: &GameState, player: u8) -> Vec<Action> {
    expand_actions_with(state, player, &registry())
}

fn put(state: &mut GameState, name: &str, player: u8, sq: u8, region: Region) -> u16 {
    let id = summon_token_at(state, name, player, sq, region).unwrap();
    unit_mut(state, id).entered_turn = 1;
    id
}

fn avatar(state: &GameState, player: u8) -> u16 {
    state.players[usize::from(player)].avatar_unit_id
}

fn surface(sq: u8) -> Loc {
    Loc { sq, region: Region::Surface }
}

fn square(state: &GameState, id: u16) -> u8 {
    unit(state, id).sq
}

fn play_site(state: &mut GameState, player: u8, name: &str, sq: u8) {
    state.sites[usize::from(sq)] = None;
    state.players[usize::from(player)].hand.push(card(name));
    let hand_idx = state.players[usize::from(player)].hand.iter().position(|&c| c == card(name)).unwrap();
    let avatar_idx = state.unit_index(avatar(state, player)).unwrap();
    state.units[avatar_idx].tapped = false;
    act(state, player, Action::AvatarPlaySite { hand_idx, sq });
}

fn pass_turn(state: &mut GameState) {
    act(state, state.active_player, Action::EndTurn);
    act(state, state.active_player, Action::DrawChoice { deck: DeckChoice::Spellbook });
}

fn attack(state: &mut GameState, attacker: u16, target: u16) {
    act(state, 0, Action::AttackUnit { attacker_id: attacker, target_id: target });
}

fn route_to(state: &GameState, id: u16, via: u8) -> Action {
    let wanted = surface(via);
    actions(state, 0)
        .into_iter()
        .find(|action| match action {
            Action::MoveByPath { unit_id, path, .. } => *unit_id == id && path.steps().next() == Some(wanted),
            _ => false,
        })
        .unwrap_or_else(|| panic!("no route for {id} through {via}"))
}

// --- Darkest Dungeon ---

/// The Dungeon sits at square 1. A Bosk Troll and the enemy Avatar share square 7, two
/// orthogonal steps away, so each unit has two equally short routes.
fn dungeon_realm(ally_card: &str) -> (GameState, u16, u16) {
    let mut state = realm();
    play_site(&mut state, 0, "Darkest Dungeon", 1);
    let ally = put(&mut state, ally_card, 0, 7, Region::Surface);
    let enemy = avatar(&state, 1);
    let own = avatar(&state, 0);
    unit_mut(&mut state, enemy).sq = 7;
    unit_mut(&mut state, own).sq = 15;
    (state, ally, enemy)
}

#[test]
fn darkest_dungeon_drags_the_ally_and_the_avatar_after_the_fight_along_routes_the_controller_picks() {
    let (mut state, ally, enemy) = dungeon_realm("Bosk Troll");
    attack(&mut state, ally, enemy);
    assert_eq!(square(&state, ally), 7, "nothing moves until a route is chosen");
    assert_eq!(unit(&state, enemy).life, 17, "the strike and its retaliation resolved first");
    assert!(unit(&state, ally).damage > 0);
    let offered = actions(&state, 0);
    assert!(state.has_pending_response());
    assert!(offered.iter().all(|a| matches!(a, Action::MoveByPath { unit_id, .. } if *unit_id == ally)));
    assert_eq!(offered.len(), 2, "two shortest routes for the striker");
    assert!(actions(&state, 1).is_empty(), "only the Dungeon's controller chooses");
    let pick = route_to(&state, ally, 2);
    act(&mut state, 0, pick);
    let offered = actions(&state, 0);
    assert!(offered.iter().all(|a| matches!(a, Action::MoveByPath { unit_id, .. } if *unit_id == enemy)));
    assert_eq!(square(&state, ally), 7, "the drag is all or nothing, so it waits for both choices");
    let pick = route_to(&state, enemy, 6);
    act(&mut state, 0, pick);
    assert_eq!([square(&state, ally), square(&state, enemy)], [1, 1]);
    assert!(!state.has_pending_response());
}

#[test]
fn darkest_dungeon_does_not_move_anyone_when_the_ally_dies_in_the_fight() {
    let (mut state, ally, enemy) = dungeon_realm("Foot Soldier");
    attack(&mut state, ally, enemy);
    assert!(!alive(&state, ally), "the Avatar's retaliation kills the Foot Soldier");
    assert_eq!(square(&state, enemy), 7);
    assert!(!state.has_pending_response());
}

#[test]
fn darkest_dungeon_moves_neither_unit_when_one_cannot_be_forced_there() {
    let (mut state, ally, enemy) = dungeon_realm("Bosk Troll");
    for sq in [0, 2, 6] {
        state.sites[sq] = None;
    }
    attack(&mut state, ally, enemy);
    assert_eq!([square(&state, ally), square(&state, enemy)], [7, 7]);
    assert!(!state.has_pending_response());
}

#[test]
fn darkest_dungeon_with_a_single_route_each_moves_both_without_a_choice() {
    let (mut state, ally, enemy) = dungeon_realm("Bosk Troll");
    unit_mut(&mut state, ally).sq = 2;
    unit_mut(&mut state, enemy).sq = 2;
    attack(&mut state, ally, enemy);
    assert!(!state.has_pending_response());
    assert_eq!([square(&state, ally), square(&state, enemy)], [1, 1]);
}

#[test]
fn darkest_dungeon_is_spent_by_the_first_strike_and_a_fight_at_the_dungeon_moves_nobody() {
    let (mut state, ally, enemy) = dungeon_realm("Bosk Troll");
    unit_mut(&mut state, ally).sq = 1;
    unit_mut(&mut state, enemy).sq = 1;
    attack(&mut state, ally, enemy);
    assert!(!state.has_pending_response());
    assert_eq!([square(&state, ally), square(&state, enemy)], [1, 1]);
    let second = put(&mut state, "Bosk Troll", 0, 6, Region::Surface);
    unit_mut(&mut state, enemy).sq = 6;
    attack(&mut state, second, enemy);
    assert_eq!([square(&state, second), square(&state, enemy)], [6, 6], "the watch is one-shot");
}

#[test]
fn darkest_dungeon_drags_a_ranged_striker_and_the_struck_avatar_from_where_each_stands() {
    use sorcery_engine::grid::CardinalDirection;
    let mut state = realm();
    play_site(&mut state, 0, "Darkest Dungeon", 1);
    let shooter = put(&mut state, "Sissi Marksmen", 0, 2, Region::Surface);
    let enemy = avatar(&state, 1);
    let own = avatar(&state, 0);
    unit_mut(&mut state, enemy).sq = 7;
    unit_mut(&mut state, own).sq = 15;
    act(&mut state, 0, Action::ShootRanged { unit_id: shooter, direction: CardinalDirection::North });
    assert_eq!(unit(&state, enemy).life, 18, "the shot landed");
    let offered = actions(&state, 0);
    assert!(
        offered.iter().all(|a| matches!(a, Action::MoveByPath { unit_id, .. } if *unit_id == enemy)),
        "the shooter has one route, so only the Avatar's two routes are offered: {offered:?}"
    );
    assert_eq!(offered.len(), 2);
    let pick = route_to(&state, enemy, 6);
    act(&mut state, 0, pick);
    assert_eq!([square(&state, shooter), square(&state, enemy)], [1, 1]);
}

#[test]
fn darkest_dungeon_ignores_minion_victims_and_enemy_strikes_and_lapses_at_end_of_turn() {
    let (mut state, ally, enemy) = dungeon_realm("Bosk Troll");
    let victim = put(&mut state, "Foot Soldier", 1, 7, Region::Surface);
    unit_mut(&mut state, enemy).sq = 12;
    attack(&mut state, ally, victim);
    act(&mut state, 1, Action::Defend { units: Picks::NONE });
    assert!(!alive(&state, victim));
    assert_eq!(square(&state, ally), 7, "a minion is not an Avatar");
    pass_turn(&mut state);
    let raider = put(&mut state, "Bosk Troll", 1, 7, Region::Surface);
    let own = avatar(&state, 0);
    unit_mut(&mut state, own).sq = 7;
    act(&mut state, 1, Action::AttackUnit { attacker_id: raider, target_id: own });
    assert_eq!([square(&state, raider), square(&state, own)], [7, 7]);
    pass_turn(&mut state);
    unit_mut(&mut state, enemy).sq = 7;
    unit_mut(&mut state, ally).sq = 7;
    unit_mut(&mut state, ally).tapped = false;
    attack(&mut state, ally, enemy);
    assert_eq!([square(&state, ally), square(&state, enemy)], [7, 7], "the watch lasted for one turn");
}

// --- Assimilator Snail ---

fn snail_action(snail: u16, owner: u8, idx: usize) -> Action {
    Action::ActivateAbility {
        source_id: snail,
        ability: Activation::CopyDeadMinion { owner, index: idx },
    }
}

#[test]
fn assimilator_snail_banishes_a_dead_minion_and_copies_it_until_its_next_turn() {
    let mut state = realm();
    let snail = put(&mut state, "Assimilator Snail", 0, 6, Region::Surface);
    state.players[1].cemetery.push(card("Fireball"));
    state.players[1].cemetery.push(card("Bosk Troll"));
    let offered: Vec<Action> = actions(&state, 0)
        .into_iter()
        .filter(|a| matches!(a, Action::ActivateAbility { ability: Activation::CopyDeadMinion { .. }, .. }))
        .collect();
    assert_eq!(offered, vec![snail_action(snail, 1, 1)], "only the dead minion is offered");
    assert!(actions(&state, 1).iter().all(|a| !matches!(a, Action::ActivateAbility { ability: Activation::CopyDeadMinion { .. }, .. })));

    for invalid in [snail_action(snail, 2, 1), snail_action(snail, 1, usize::MAX), snail_action(snail, 1, 0)] {
        assert!(apply(&mut state, 0, invalid).is_err());
    }
    act(&mut state, 0, snail_action(snail, 1, 1));
    let copy = unit(&state, snail);
    assert_eq!(copy.card, card("Bosk Troll"));
    assert_eq!(copy.physical_card(), card("Assimilator Snail"));
    assert_eq!(state.unit_power(&copy), 3);
    assert_eq!(state.players[1].cemetery.as_slice(), &[card("Fireball")]);
    assert_eq!(state.players[1].banished.as_slice(), &[card("Bosk Troll")]);
    state.players[0].cemetery.push(card("Bosk Troll"));
    assert!(
        actions(&state, 0).iter().all(|a| !matches!(a, Action::ActivateAbility { ability: Activation::CopyDeadMinion { .. }, .. })),
        "once per turn"
    );

    pass_turn(&mut state);
    assert_eq!(unit(&state, snail).card, card("Bosk Troll"), "still a copy on the opponent's turn");
    pass_turn(&mut state);
    let back = unit(&state, snail);
    assert_eq!(back.card, card("Assimilator Snail"));
    assert_eq!(back.physical_card(), card("Assimilator Snail"));
}

#[test]
fn assimilator_snail_copy_that_dies_sends_the_snail_to_the_cemetery() {
    let mut state = realm();
    let snail = put(&mut state, "Assimilator Snail", 0, 6, Region::Surface);
    state.players[0].cemetery.push(card("Bosk Troll"));
    act(&mut state, 0, snail_action(snail, 0, 0));
    let enemy = put(&mut state, "Bosk Troll", 1, 6, Region::Surface);
    let own = unit_mut(&mut state, snail);
    own.damage = 2;
    act(&mut state, 0, Action::AttackUnit { attacker_id: snail, target_id: enemy });
    assert!(!alive(&state, snail));
    assert!(state.players[0].cemetery.contains(&card("Assimilator Snail")));
    assert!(!state.players[0].cemetery.contains(&card("Bosk Troll")));
}

// --- Seasoned Sellsword ---

fn sellsword_actions(state: &GameState, player: u8) -> Vec<Action> {
    actions(state, player)
        .into_iter()
        .filter(|a| matches!(a, Action::ActivateAbility { ability: Activation::DiscardForControl { .. }, .. }))
        .collect()
}

#[test]
fn seasoned_sellsword_is_bought_by_a_nearby_avatar_for_a_discard_and_stays_bought() {
    let mut state = realm();
    let sword = put(&mut state, "Seasoned Sellsword", 0, 3, Region::Surface);
    state.players[1].hand.push(card("Bosk Troll"));
    state.players[1].hand.push(card("Fireball"));
    let enemy = avatar(&state, 1);
    unit_mut(&mut state, enemy).sq = 4;
    pass_turn(&mut state);
    let offered = sellsword_actions(&state, 1);
    assert_eq!(offered.len(), 3, "one offer per card in hand, the turn's draw included");
    let pay = Activation::DiscardForControl { unit_id: sword, hand_idx: 1 };
    assert_eq!(offered[1], Action::activate(enemy, pay));
    assert!(apply(&mut state, 1, Action::activate(sword, pay)).is_err());
    act(&mut state, 1, offered[1]);
    assert_eq!(unit(&state, sword).controller, 1);
    assert_eq!(unit(&state, sword).owner, 0);
    assert_eq!(state.players[1].hand.len(), 2);
    assert!(!state.players[1].hand.contains(&card("Fireball")));
    assert!(state.players[1].cemetery.contains(&card("Fireball")));
    pass_turn(&mut state);
    assert_eq!(unit(&state, sword).controller, 1, "control is permanent");
    let own = avatar(&state, 0);
    unit_mut(&mut state, own).sq = 2;
    state.players[0].hand.push(card("Bosk Troll"));
    let hand = state.players[0].hand.len();
    assert_eq!(sellsword_actions(&state, 0).len(), hand, "the original controller may buy it back");
}

#[test]
fn seasoned_sellsword_is_not_offered_to_an_avatar_that_is_not_nearby() {
    let mut state = realm();
    put(&mut state, "Seasoned Sellsword", 0, 8, Region::Surface);
    state.players[1].hand.push(card("Bosk Troll"));
    pass_turn(&mut state);
    assert!(sellsword_actions(&state, 1).is_empty());
}

#[test]
fn seasoned_sellsword_may_be_paid_for_even_by_its_current_controller() {
    let mut state = realm();
    let sword = put(&mut state, "Seasoned Sellsword", 0, 1, Region::Surface);
    state.players[0].hand.push(card("Bosk Troll"));
    let offered = sellsword_actions(&state, 0);
    assert_eq!(offered.len(), 1);
    act(&mut state, 0, offered[0]);
    assert_eq!(unit(&state, sword).controller, 0);
    assert!(state.players[0].hand.is_empty());
}

// --- Puppet Master ---

fn cast_minion(state: &mut GameState, player: u8, name: &str, sq: u8) -> u16 {
    state.players[usize::from(player)].hand.push(card(name));
    let hand_idx = (state.players[usize::from(player)].hand.len() - 1) as u8;
    act(state, player, Action::CastMinion { hand_idx, sq, region: Region::Surface });
    state.units.iter().find(|u| u.card == card(name) && u.sq == sq && u.controller == player).map(|u| u.id).unwrap()
}

#[test]
fn puppet_master_takes_tapped_minions_here_until_it_leaves_the_realm() {
    let mut state = realm();
    let tapped = put(&mut state, "Bosk Troll", 1, 6, Region::Surface);
    let ready = put(&mut state, "Bosk Troll", 1, 6, Region::Surface);
    let elsewhere = put(&mut state, "Bosk Troll", 1, 7, Region::Surface);
    unit_mut(&mut state, tapped).tapped = true;
    unit_mut(&mut state, elsewhere).tapped = true;
    let master = cast_minion(&mut state, 0, "Puppet Master", 6);
    assert_eq!(unit(&state, tapped).controller, 0);
    assert_eq!(unit(&state, ready).controller, 1);
    assert_eq!(unit(&state, elsewhere).controller, 1);
    assert_eq!(unit(&state, tapped).owner, 1);

    pass_turn(&mut state);
    assert_eq!(unit(&state, tapped).controller, 0, "control lasts across turns");
    pass_turn(&mut state);
    sorcery_engine::effects::kill_unit_id(&mut state, master);
    sorcery_engine::engine::check_state_based_with::<false, _>(&mut state, &registry(), &mut Vec::new());
    assert!(!alive(&state, master));
    assert_eq!(unit(&state, tapped).controller, 1, "control returns when the master leaves");
}

// --- Peace Offering ---

#[test]
fn peace_offering_given_to_the_other_player_bars_their_attacks_on_their_next_turn_only() {
    let mut state = realm();
    let offering = put(&mut state, "Peace Offering", 0, 18, Region::Surface);
    let mine = put(&mut state, "Bosk Troll", 0, 14, Region::Surface);
    let theirs = put(&mut state, "Bosk Troll", 1, 14, Region::Surface);
    let enemy = avatar(&state, 1);
    unit_mut(&mut state, enemy).sq = 15;
    act(&mut state, 0, Action::MoveUnit { unit_id: offering, dest: surface(19) });
    let choices = actions(&state, 0);
    assert!(choices.contains(&Action::ChooseEntity { entity_id: Some(offering) }));
    assert!(choices.contains(&Action::ChooseEntity { entity_id: None }));
    act(&mut state, 0, Action::ChooseEntity { entity_id: Some(offering) });
    assert_eq!(unit(&state, offering).controller, 1);

    pass_turn(&mut state);
    let attacks: Vec<Action> = actions(&state, 1)
        .into_iter()
        .filter(|a| matches!(a, Action::AttackUnit { attacker_id, .. } | Action::AttackSite { attacker_id, .. } if *attacker_id == theirs))
        .collect();
    assert!(attacks.is_empty(), "no attacks on anything the giver controls: {attacks:?}");
    assert!(apply(&mut state, 1, Action::AttackUnit { attacker_id: theirs, target_id: mine }).is_err());
    pass_turn(&mut state);
    pass_turn(&mut state);
    let later = apply(&mut state, 1, Action::AttackUnit { attacker_id: theirs, target_id: mine });
    assert!(later.is_ok(), "truce lapsed: {later:?}");
}

/// Both enter at once. Atlas Wanderers wait for the offering's question, and then still swap their site.
#[test]
fn atlas_wanderers_swap_their_site_after_a_peace_offering_is_answered() {
    for given in [true, false] {
        let mut state = realm();
        let offering = summon_token(&mut state, card("Peace Offering"), 1, 7, Region::Surface).unwrap();
        let wanderers = summon_token(&mut state, card("Atlas Wanderers"), 0, 8, Region::Surface).unwrap();
        let before = state.sites;
        sorcery_engine::engine::check_state_based(&mut state);
        act(&mut state, 1, Action::ChooseEntity { entity_id: given.then_some(offering) });
        assert_eq!(unit(&state, offering).controller, u8::from(!given));
        act(&mut state, 0, Action::ChooseSiteGenesisTarget { source_sq: 8, target_sq: 3 });
        assert_eq!([state.sites[3].unwrap().card, state.sites[8].unwrap().card], [before[8].unwrap().card, before[3].unwrap().card]);
        assert_eq!(square(&state, wanderers), 3);
        assert!(!state.has_unfinished_work() && actions(&state, 0).contains(&Action::EndTurn));
    }
}

#[test]
fn peace_offering_declined_leaves_it_in_place_and_everyone_free_to_attack() {
    let mut state = realm();
    let offering = put(&mut state, "Peace Offering", 0, 18, Region::Surface);
    let enemy = avatar(&state, 1);
    unit_mut(&mut state, enemy).sq = 15;
    act(&mut state, 0, Action::MoveUnit { unit_id: offering, dest: surface(19) });
    act(&mut state, 0, Action::ChooseEntity { entity_id: None });
    assert_eq!(unit(&state, offering).controller, 0);
    act(&mut state, 0, Action::ChooseMoveAttack { attacker_id: offering, target: None });
    let theirs = put(&mut state, "Bosk Troll", 1, 14, Region::Surface);
    let mine = put(&mut state, "Bosk Troll", 0, 14, Region::Surface);
    pass_turn(&mut state);
    assert!(actions(&state, 1).iter().any(|a| matches!(a, Action::AttackUnit { attacker_id, target_id } if *attacker_id == theirs && *target_id == mine)));
}

#[test]
fn puppet_master_and_peace_offering_are_airborne() {
    let mut state = realm();
    for name in ["Puppet Master", "Peace Offering"] {
        let id = put(&mut state, name, 0, 6, Region::Surface);
        assert!(state.unit_keywords(&unit(&state, id)).has(sorcery_engine::cards::Keywords::AIRBORNE), "{name}");
    }
}

#[test]
fn overlapping_puppet_masters_restore_the_original_controller_in_either_order() {
    let mut s = realm();
    let victim = put(&mut s, "Bosk Troll", 1, 6, Region::Surface);
    unit_mut(&mut s, victim).tapped = true;
    let first = cast_minion(&mut s, 0, "Puppet Master", 6);
    assert_eq!(unit(&s, victim).controller, 0);
    s.active_player = 1;
    for site in s.sites.iter_mut().flatten() { site.controller = 1; }
    let second = cast_minion(&mut s, 1, "Puppet Master", 6);
    assert_eq!(unit(&s, victim).controller, 1);
    for (early, late, expected) in [(first, second, 1), (second, first, 0)] {
        let mut branch = s.clone();
        for (master, control) in [(early, expected), (late, 1)] {
            sorcery_engine::effects::kill_unit_id(&mut branch, master);
            sorcery_engine::engine::check_state_based_with::<false, _>(&mut branch, &registry(), &mut vec![]);
            assert!(!alive(&branch, master));
            assert_eq!(unit(&branch, victim).controller, control, "removed {master} after {early}");
        }
    }
}
