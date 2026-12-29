//! Rulings found by comparing games with a second engine. One test for each correction.

use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{conjure_artifact_for, summon_token_at};
use sorcery_engine::engine::{
    Action,
    Activation,
    AttackTarget,
    CardinalDirection,
    DeckChoice,
    DeckSpec,
    HandChoice,
    apply_action_with,
    check_state_based,
    create_game_in_format,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{GameFormat, GameState, Phase, Site, Unit};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap_or_else(|| panic!("missing card {name}"))
}

/// Player 0 owns squares 0 to 9 and player 1 the rest, all Valleys.
fn realm() -> GameState {
    let deck = || DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![card("Valley"); 15],
        spellbook: vec![card("Foot Soldier"); 30],
        collection: vec![],
    };
    let mut state = create_game_in_format([deck(), deck()], 7, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for sq in 0..20u8 {
        state.sites[usize::from(sq)] = Some(Site::played(card("Valley"), u8::from(sq >= 10), sq));
    }
    for (player, sq) in [(0usize, 0u8), (1, 19)] {
        let id = state.players[player].avatar_unit_id;
        unit_mut(&mut state, id).sq = sq;
        state.players[player].hand.clear();
        state.gain_mana(player as u8, 15);
    }
    check_state_based(&mut state);
    state
}

fn unit_mut(state: &mut GameState, id: u16) -> &mut Unit {
    let index = state.unit_index(id).unwrap();
    &mut state.units[index]
}

fn unit(state: &GameState, id: u16) -> &Unit {
    &state.units[state.unit_index(id).unwrap()]
}

fn put(state: &mut GameState, name: &str, owner: u8, sq: u8, region: Region) -> u16 {
    let id = summon_token_at(state, name, owner, sq, region).unwrap();
    unit_mut(state, id).entered_turn = 1;
    id
}

fn site(state: &mut GameState, name: &str, sq: u8) {
    let owner = state.sites[usize::from(sq)].map_or(0, |site| site.controller);
    state.sites[usize::from(sq)] = Some(Site::played(card(name), owner, sq));
}

fn actions(state: &GameState, player: u8) -> Vec<Action> {
    expand_actions_with(state, player, &StaticScriptRegistry::build())
}

fn act(state: &mut GameState, player: u8, action: Action) {
    let offers = actions(state, player);
    assert!(offers.contains(&action), "{action:?} not in {offers:?}");
    apply_action_with::<true, _>(state, player, action, &StaticScriptRegistry::build(), &mut Vec::new()).unwrap();
}

fn void(sq: u8) -> Loc {
    Loc { sq, region: Region::Void }
}

/// Player 0's unit moves to `sq` and then attacks `target` there.
fn move_and_attack(state: &mut GameState, attacker_id: u16, sq: u8, target: u16) {
    act(state, 0, Action::MoveUnit { unit_id: attacker_id, dest: surface(sq) });
    act(state, 0, Action::ChooseMoveAttack { attacker_id, target: Some(AttackTarget::Unit(target)) });
}

fn printed(source_id: u16, target_sq: Option<u8>, target: u16) -> Action {
    Action::ActivateAbility {
        source_id,
        ability: Activation::Printed { slot: 0, target_sq, target_unit: Some(target) },
    }
}

// Each void square is its own location, so a step between two of them enters the void again.
#[test]
fn phase_assassin_gains_stealth_whenever_it_enters_a_void_location() {
    let mut state = realm();
    state.sites[11] = None;
    state.sites[12] = None;
    let assassin = put(&mut state, "Phase Assassin", 0, 11, Region::Void);
    assert!(unit(&state, assassin).stealth, "summoned into the void");
    unit_mut(&mut state, assassin).stealth = false;
    act(&mut state, 0, Action::MoveUnit { unit_id: assassin, dest: void(12) });
    assert!(unit(&state, assassin).stealth, "from one void square to another");
}

#[test]
fn varistus_kills_enemies_where_he_is_summoned_into_the_void() {
    let mut state = realm();
    state.sites[12] = None;
    let enemy = put(&mut state, "Phase Assassin", 1, 12, Region::Void);
    put(&mut state, "Varistus the Evictor", 0, 12, Region::Void);
    check_state_based(&mut state);
    assert!(state.unit_index(enemy).is_none());
}


// Codex, Rubble: "In all other ways, Rubble is treated the same as any other site."
#[test]
fn ruler_of_thul_strengthens_allies_on_rubble() {
    let mut state = realm();
    put(&mut state, "Ruler of Thul", 0, 7, Region::Surface);
    let ally = put(&mut state, "Foot Soldier", 0, 2, Region::Surface);
    let inland = put(&mut state, "Foot Soldier", 0, 6, Region::Surface);
    let power = |state: &GameState, id| state.effective_stats(unit(state, id)).0;
    assert_eq!(power(&state, ally), power(&state, inland) + 1);
    let mut rubble = Site::played(card("Rubble"), 0, 2);
    rubble.is_rubble = true;
    state.sites[2] = Some(rubble);
    check_state_based(&mut state);
    assert_eq!(power(&state, ally), power(&state, inland) + 1);
}


// Codex, Ward: "If a warded site or unit would be ... destroyed, the Ward breaks instead." Rubble is a site.
#[test]
fn destroying_warded_rubble_breaks_its_ward() {
    let warded_rubble = |state: &mut GameState, sq: u8| {
        let mut rubble = Site::played(card("Rubble"), 0, sq);
        rubble.is_rubble = true;
        rubble.ward = true;
        state.sites[usize::from(sq)] = Some(rubble);
    };
    let mut state = realm();
    warded_rubble(&mut state, 7);
    let asmodeus = put(&mut state, "Asmodeus", 0, 7, Region::Surface);
    unit_mut(&mut state, asmodeus).stealth = true;
    let ability = actions(&state, 0).into_iter()
        .find(|a| matches!(a, Action::ActivateAbility { source_id, .. } if *source_id == asmodeus)).unwrap();
    act(&mut state, 0, ability);
    assert!(state.sites[7].is_some_and(|site| site.is_rubble && !site.ward), "Asmodeus");

    let mut state = realm();
    all_elements(&mut state);
    warded_rubble(&mut state, 2);
    let target = put(&mut state, "Foot Soldier", 0, 2, Region::Surface);
    state.players[0].hand = vec![card("Raze")];
    let cast = actions(&state, 0).into_iter()
        .find(|a| matches!(a, Action::CastMagic { target_unit: Some(id), .. } if *id == target)).expect("a target for Raze");
    act(&mut state, 0, cast);
    assert!(state.sites[2].is_some_and(|site| site.is_rubble && !site.ward), "Raze");

    // The Roots "destroy everything".
    let mut state = realm();
    all_elements(&mut state);
    warded_rubble(&mut state, 7);
    site(&mut state, "Roots of Yggdrasil", 2);
    let target = put(&mut state, "Foot Soldier", 0, 2, Region::Surface);
    state.players[0].hand = vec![card("Raze")];
    let cast = actions(&state, 0).into_iter()
        .find(|a| matches!(a, Action::CastMagic { target_unit: Some(id), .. } if *id == target)).expect("a target for Raze");
    act(&mut state, 0, cast);
    assert!(state.sites[2].is_some_and(|site| site.is_rubble), "the Roots are gone");
    assert!(state.sites[7].is_some_and(|site| site.is_rubble && !site.ward), "Roots of Yggdrasil");
}

fn all_elements(state: &mut GameState) {
    for (sq, name) in [(3, "Observatory"), (4, "Observatory"), (5, "Active Volcano"), (6, "Active Volcano"), (8, "Pond"), (9, "Pond")] {
        site(state, name, sq);
    }
}

fn surface(sq: u8) -> Loc {
    Loc { sq, region: Region::Surface }
}


// A minion is at rest whether or not it is tapped, and is not at rest while it moves.
#[test]
fn stone_gaze_gorgons_disable_tapped_minions_and_spare_one_that_is_moving() {
    let mut state = realm();
    let resting = put(&mut state, "Foot Soldier", 1, 7, Region::Surface);
    unit_mut(&mut state, resting).tapped = true;
    let mover = put(&mut state, "Foot Soldier", 0, 12, Region::Surface);
    put(&mut state, "Stone-gaze Gorgons", 1, 6, Region::Surface);
    check_state_based(&mut state);
    assert!(unit(&state, resting).is_disabled());
    assert!(!unit(&state, mover).is_disabled());
    act(&mut state, 0, Action::MoveUnit { unit_id: mover, dest: surface(11) });
    assert!(!unit(&state, mover).is_disabled(), "it may still attack from where it stopped");
    let stay = actions(&state, 0).into_iter()
        .find(|action| matches!(action, Action::ChooseMoveAttack { target: None, .. }))
        .expect("a mover may decline to attack");
    act(&mut state, 0, stay);
    assert!(unit(&state, mover).is_disabled(), "at rest again");
}

// Coy Nixie's controller picks between equally close steps, and the enemy steps there itself.
#[test]
fn coy_nixie_controller_picks_the_step_and_the_enemy_enters_the_site() {
    let mut state = realm();
    site(&mut state, "Troll Bridge", 7);
    state.sites[7].as_mut().unwrap().controller = 0;
    let nixie = put(&mut state, "Coy Nixie", 0, 6, Region::Surface);
    let enemy = put(&mut state, "Bosk Troll", 1, 12, Region::Surface);
    let offers = actions(&state, 0);
    assert!(!offers.contains(&printed(nixie, None, enemy)));
    assert!(offers.contains(&printed(nixie, Some(11), enemy)));
    act(&mut state, 0, printed(nixie, Some(7), enemy));
    assert_eq!(unit(&state, enemy).sq, 7);
    assert!(unit(&state, enemy).tapped);
    act(&mut state, 1, Action::ChooseHandCard { choice: HandChoice::DeclineDiscard });
    assert!(state.unit_index(enemy).is_none(), "Troll Bridge deals its damage");
}

// An Avatar is an ally, and a thrown unit enters the site where it lands.
#[test]
fn siege_giant_throws_its_avatar_and_the_landing_enters_the_site() {
    let mut state = realm();
    site(&mut state, "Troll Bridge", 13);
    let giant = put(&mut state, "Siege Giant", 0, 7, Region::Surface);
    let avatar = state.players[0].avatar_unit_id;
    unit_mut(&mut state, avatar).sq = 7;
    let life = unit(&state, avatar).life;
    act(&mut state, 0, Action::ActivateAbility {
        source_id: giant,
        ability: Activation::ThrowUnit { unit_id: avatar, sq: 13 },
    });
    assert_eq!(unit(&state, avatar).sq, 13);
    if state.has_pending_response() {
        act(&mut state, 0, Action::ChooseHandCard { choice: HandChoice::DeclineDiscard });
    }
    assert_eq!(unit(&state, avatar).life, life - 3, "Troll Bridge deals its damage");
}

// Units that deal the killing damage together share the credit.
#[test]
fn each_of_two_stygian_archers_raises_a_skeleton_from_a_shared_kill() {
    let mut state = realm();
    let first = put(&mut state, "Stygian Archers", 1, 12, Region::Surface);
    let second = put(&mut state, "Stygian Archers", 1, 12, Region::Surface);
    let attacker = put(&mut state, "Foot Soldier", 0, 7, Region::Surface);
    move_and_attack(&mut state, attacker, 12, first);
    let defender = 1 << state.unit_index(second).unwrap();
    act(&mut state, 1, Action::Defend { units: defender });
    for _ in 0..8 {
        if !state.has_pending_response() {
            break;
        }
        let player = state.action_player();
        let action = *actions(&state, player).last().unwrap();
        act(&mut state, player, action);
    }
    assert!(state.unit_index(attacker).is_none());
    let skeletons = state.units.iter().filter(|unit| unit.card == card("Skeleton") && unit.sq == 12).count();
    assert_eq!(skeletons, 2);
}

// The Start Phase untaps its controller's cards.
#[test]
fn tombstone_wardens_turns_back_untapped() {
    let mut state = realm();
    conjure_artifact_for(&mut state, "Tombstone Wardens", 0, 2, Region::Surface, None);
    act(&mut state, 0, Action::EndTurn);
    act(&mut state, 1, Action::DrawChoice { deck: DeckChoice::Spellbook });
    let warden = state.units.iter().find(|unit| unit.card == card("Tombstone Wardens")).unwrap().id;
    unit_mut(&mut state, warden).tapped = true;
    act(&mut state, 1, Action::EndTurn);
    act(&mut state, 0, Action::DrawChoice { deck: DeckChoice::Spellbook });
    assert!(!state.artifacts.iter().find(|item| item.card == card("Tombstone Wardens")).unwrap().tapped);
}

#[test]
fn stygian_archers_shot_still_raises_one_skeleton() {
    let mut state = realm();
    let archers = put(&mut state, "Stygian Archers", 0, 5, Region::Surface);
    put(&mut state, "Foot Soldier", 1, 6, Region::Surface);
    act(&mut state, 0, Action::ShootRanged { unit_id: archers, direction: CardinalDirection::East });
    assert_eq!(state.units.iter().filter(|unit| unit.card == card("Skeleton")).count(), 1);
}

// Imposter gains the masked Avatar's abilities, Deathspeaker's cemetery copy included.
#[test]
fn imposter_masked_as_deathspeaker_casts_a_copy_of_a_dead_minion() {
    use sorcery_engine::engine::CastSource;
    let mut state = realm();
    let avatar = state.players[0].avatar_unit_id;
    unit_mut(&mut state, avatar).card = card("Imposter");
    state.players[0].collection.push(card("Deathspeaker"));
    state.players[1].cemetery.push(card("Scent Hounds"));
    let copies = |state: &GameState| {
        actions(state, 0).iter().any(|action| {
            matches!(action, Action::CastSpell { source: CastSource::BanishForCopy { .. }, .. })
        })
    };
    assert!(!copies(&state));
    act(&mut state, 0, Action::ActivateAbility {
        source_id: avatar,
        ability: Activation::BanishForAbilities { index: 0 },
    });
    assert!(copies(&state));
}

// A summoned minion enters, so Giant Shark swims to the Skeleton that Watery Grave makes.
#[test]
fn giant_shark_fights_the_skeleton_from_watery_grave() {
    let mut state = realm();
    for (sq, name) in [(2, "Watery Grave"), (3, "Spring River"), (4, "Spring River"), (8, "Spring River")] {
        site(&mut state, name, sq);
    }
    let shark = put(&mut state, "Giant Shark", 1, 4, Region::Surface);
    let drowner = put(&mut state, "Bosk Troll", 1, 8, Region::Surface);
    act(&mut state, 0, Action::EndTurn);
    act(&mut state, 1, Action::DrawChoice { deck: DeckChoice::Spellbook });
    unit_mut(&mut state, drowner).region = Region::Underwater;
    // The next action settles the drowning.
    act(&mut state, 1, Action::EndTurn);
    assert!(state.unit_index(drowner).is_none());
    for _ in 0..4 {
        let player = state.action_player();
        let Some(route) = actions(&state, player).into_iter().find(|a| matches!(a, Action::Pursue { .. })) else { break };
        act(&mut state, player, route);
    }
    assert!(!state.units.iter().any(|unit| unit.card == card("Skeleton")), "the Shark fought it");
    assert_eq!(unit(&state, shark).sq, 8);
}


use sorcery_engine::cards::Keywords;
use sorcery_engine::movement::MovePath;
// "Moves freely" makes the step away free. The minion still taps, and may take its own step too.
#[test]
fn updraft_ridge_gives_an_airborne_minion_a_free_step_and_still_taps_it() {
    let mut state = realm();
    site(&mut state, "Updraft Ridge", 2);
    let flyer = put(&mut state, "Sacred Scarabs", 0, 2, Region::Surface);
    assert!(state.unit_keywords(unit(&state, flyer)).has(Keywords::AIRBORNE));
    let walker = put(&mut state, "Foot Soldier", 0, 2, Region::Surface);
    let two = |id| Action::MoveByPath {
        unit_id: id,
        path: MovePath::from_steps(&[surface(7), surface(12)]).unwrap(),
        attack: None,
    };
    let offers = actions(&state, 0);
    assert!(!offers.contains(&two(walker)));
    act(&mut state, 0, two(flyer));
    assert_eq!(unit(&state, flyer).sq, 12);
    assert!(unit(&state, flyer).tapped);
}

#[test]
fn updraft_ridge_free_step_also_helps_a_defender() {
    let mut state = realm();
    site(&mut state, "Updraft Ridge", 12);
    let flyer = put(&mut state, "Sacred Scarabs", 1, 12, Region::Surface);
    let target = put(&mut state, "Foot Soldier", 1, 14, Region::Surface);
    let attacker = put(&mut state, "Foot Soldier", 0, 9, Region::Surface);
    move_and_attack(&mut state, attacker, 14, target);
    assert!(actions(&state, 1).contains(&Action::ChooseDefender { unit_id: flyer }));
}



// "If Redcap Powries haven't attacked by the end of your turn, they die."
#[test]
fn redcap_powries_that_moved_and_then_attacked_live() {
    let mut state = realm();
    site(&mut state, "Arid Desert", 8);
    state.sites[8].as_mut().unwrap().controller = 1;
    let powries = put(&mut state, "Redcap Powries", 0, 7, Region::Surface);
    act(&mut state, 0, Action::MoveUnit { unit_id: powries, dest: surface(8) });
    act(&mut state, 0, Action::ChooseMoveAttack { attacker_id: powries, target: Some(AttackTarget::Site) });
    if actions(&state, 1).contains(&Action::Defend { units: 0 }) {
        act(&mut state, 1, Action::Defend { units: 0 });
    }
    act(&mut state, 0, Action::EndTurn);
    assert!(state.unit_index(powries).is_some());
}

// "After her first attack each turn, Bladedancer may take a step. When she does, she may attack a unit there."
#[test]
fn bladedancer_that_moved_and_then_attacked_steps_afterwards() {
    let mut state = realm();
    let avatar = state.units.iter().find(|u| u.is_avatar && u.controller == 0).unwrap().id;
    unit_mut(&mut state, avatar).card = card("Bladedancer");
    unit_mut(&mut state, avatar).sq = 6;
    let first = put(&mut state, "Foot Soldier", 1, 7, Region::Surface);
    put(&mut state, "Foot Soldier", 1, 8, Region::Surface);
    move_and_attack(&mut state, avatar, 7, first);
    if actions(&state, 1).contains(&Action::Defend { units: 0 }) {
        act(&mut state, 1, Action::Defend { units: 0 });
    }
    assert!(state.unit_index(first).is_none());
    let steps = actions(&state, 0);
    assert!(
        steps.iter().any(|a| matches!(a, Action::MoveByPath { unit_id, path, .. }
            if *unit_id == avatar && path.destination() == Some(surface(8)))),
        "{steps:?}"
    );
}


// Landmass and Overflow let you play a site, and the site's own text says where it may go.
#[test]
fn landmass_plays_sites_where_their_own_text_allows() {
    use sorcery_engine::engine::Placement;
    for name in ["Cornerstone", "Mirage", "Heirloom Lost"] {
        let mut state = realm();
        all_elements(&mut state);
        for sq in [15, 14, 13] {
            state.sites[sq] = None;
        }
        // An Elite or Unique site of the opponent's.
        site(&mut state, "Dark Tower", 18);
        site(&mut state, "The Colour Out of Space", 17);
        let elite = |s: &Site| matches!(s.card.def().rarity, sorcery_engine::cards::Rarity::Elite | sorcery_engine::cards::Rarity::Unique);
        let water = card(name).def().is_water_site;
        state.players[0].atlas.clear();
        state.players[0].atlas.push(card(name));
        state.players[0].hand = vec![card(if water { "Overflow" } else { "Landmass" })];
        let caster_id = state.players[0].avatar_unit_id;
        act(&mut state, 0, Action::CastMagic { hand_idx: 0, caster_id, target_sq: None, target_unit: None });
        let offered: Vec<u8> = actions(&state, 0).into_iter().filter_map(|a| match a {
            Action::ChoosePlacement { placement: Some(Placement::Hand { sq, .. }) } => Some(sq),
            _ => None,
        }).collect();
        // Square 15 is an empty corner that touches none of player 0's sites.
        let expected = |sq: u8| match name {
            "Cornerstone" => sq == 15,
            "Mirage" => sq < 10,
            _ => state.sites[usize::from(sq)].as_ref().is_some_and(elite),
        };
        let want: Vec<u8> = (0..20).filter(|&sq| expected(sq)).collect();
        assert!(!want.is_empty() && want.iter().all(|sq| offered.contains(sq)), "{name}: {offered:?} should include {want:?}");
        let sq = want[0];
        let before = state.sites[usize::from(sq)];
        act(&mut state, 0, Action::ChoosePlacement { placement: Some(Placement::Hand { hand_idx: 0, sq }) });
        assert_eq!(state.sites[usize::from(sq)].unwrap().card, card(name));
        match name {
            "Mirage" => assert_eq!(state.players[0].hand, [before.unwrap().card]),
            "Heirloom Lost" => {
                let old = before.unwrap();
                assert_eq!(state.sites[usize::from(sq)].unwrap().controller, old.controller);
                assert!(state.players[usize::from(old.owner)].banished.contains(&old.card));
            }
            _ => {}
        }
    }
}


/// Summon each player's dead minion with a Boneyard on square 7, player 1's first.
fn boneyard(state: &mut GameState, theirs: &str, ours: &str) {
    state.sites[7] = None;
    state.players[0].hand = vec![card("Boneyard")];
    state.players[1].cemetery.push(card(theirs));
    state.players[0].cemetery.push(card(ours));
    act(state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 7 });
    for player in [1, 0] {
        let choice = actions(state, player).into_iter()
            .find(|a| matches!(a, Action::ChoosePlacement { placement: Some(_) })).expect("a dead minion to summon");
        act(state, player, choice);
    }
}

// Codex, Simultaneous Triggers: every trigger resolves, so a Genesis still happens when sites act too.
#[test]
fn a_genesis_resolves_beside_a_site_that_acts_on_the_entry() {
    // The Giant covers a Dark Alley wherever it lands on the Boneyard.
    let mut state = realm();
    for sq in [1, 2, 3, 6, 8, 11, 12, 13] {
        site(&mut state, "Dark Alley", sq);
    }
    boneyard(&mut state, "Master Necromancer", "Mountain Giant");
    settle_orders(&mut state);
    assert_eq!(state.units.iter().filter(|u| u.card == card("Skeleton")).count(), 4);

    // Raise Dead on an enemy's Briar Patch.
    let mut state = realm();
    all_elements(&mut state);
    site(&mut state, "Briar Patch", 12);
    state.players[0].hand = vec![card("Raise Dead")];
    state.players[0].cemetery.push(card("Master Necromancer"));
    let caster_id = state.players[0].avatar_unit_id;
    let cast = actions(&state, 0).into_iter()
        .find(|a| matches!(a, Action::CastMagic { caster_id: id, .. } if *id == caster_id)).expect("Raise Dead");
    act(&mut state, 0, cast);
    act(&mut state, 0, Action::RaiseMinion { dest: surface(12) });
    settle_orders(&mut state);
    let necromancer = state.units.iter().find(|u| u.card == card("Master Necromancer")).unwrap();
    assert_eq!((necromancer.sq, necromancer.damage), (12, 1));
    assert_eq!(state.units.iter().filter(|u| u.card == card("Skeleton")).count(), 4);
}





// Land Deed FAQ: "You control the Rubble and your avatar will lose life if the Rubble takes damage, but the
// Rubble still doesn't provide mana." Mirror Realm FAQ, on controlled Rubble: "it can be attacked normally, you
// can play sites adjacent to it, it can be replaced by a site normally". Codex, Rubble: "controlled by no one".
#[test]
fn rubble_that_a_player_controls_plays_as_that_players_site() {
    let neutral = |state: &mut GameState, owner: u8, sq: u8| {
        state.sites[usize::from(sq)] = Some(Site { is_rubble: true, ..Site::played(card("Rubble"), owner, sq) });
    };
    let deed = |state: &mut GameState, bearer: u16| {
        let sq = unit(state, bearer).sq;
        conjure_artifact_for(state, "Land Deed", 0, sq, Region::Surface, Some(bearer));
        check_state_based(state);
    };

    // The Deed gives control, and only while it's there.
    let mut state = realm();
    neutral(&mut state, 1, 12);
    let bearer = put(&mut state, "Foot Soldier", 0, 12, Region::Surface);
    let (mana, affinity) = (state.available_mana(0), state.thresholds_of(0));
    assert!(state.site_owner_mask(0) & (1 << 12) == 0);
    deed(&mut state, bearer);
    assert!(state.site_owner_mask(0) & (1 << 12) != 0);
    assert_eq!((state.available_mana(0), state.thresholds_of(0)), (mana, affinity));
    assert!(state.site_owner_mask(1) & (1 << 12) == 0);
    state.artifacts.clear();
    check_state_based(&mut state);
    let rubble = state.sites[12].unwrap();
    assert!(rubble.is_rubble && state.site_owner_mask(0) & (1 << 12) == 0);

    // An enemy attacks it, and its controller loses the life.
    let mut state = realm();
    neutral(&mut state, 1, 5);
    let bearer = put(&mut state, "Foot Soldier", 1, 5, Region::Surface);
    unit_mut(&mut state, bearer).stealth = true;
    let raider = put(&mut state, "Raal Dromedary", 0, 6, Region::Surface);
    let raid = |state: &GameState| {
        let mut state = state.clone();
        act(&mut state, 0, Action::MoveUnit { unit_id: raider, dest: surface(5) });
        let attack = Action::ChooseMoveAttack { attacker_id: raider, target: Some(AttackTarget::Site) };
        actions(&state, 0).contains(&attack).then(|| {
            act(&mut state, 0, attack);
            if actions(&state, 1).contains(&Action::Defend { units: 0 }) {
                act(&mut state, 1, Action::Defend { units: 0 });
            }
            state.avatar_of(1).unwrap().life
        })
    };
    assert_eq!(raid(&state), None);
    let life = state.avatar_of(1).unwrap().life;
    deed(&mut state, bearer);
    assert_eq!(raid(&state), Some(life - 2));

    // The Worm keeps what it took, and its player builds next to it.
    let mut state = realm();
    neutral(&mut state, 1, 12);
    state.sites[13] = None;
    state.sites[8].as_mut().unwrap().controller = 1;
    assert!(state.legal_site_mask(0) & (1 << 13) == 0);
    put(&mut state, "Conqueror Worm", 0, 12, Region::Surface);
    act(&mut state, 0, Action::EndTurn);
    let site = state.sites[12].unwrap();
    assert!(!site.is_rubble && site.controller == 0 && state.site_owner_mask(0) & (1 << 12) != 0);
    // Square 13 is next to no other site of player 0's, and anyone may build on Rubble.
    assert!(state.legal_site_mask(0) & (1 << 13) != 0);
    assert!(state.legal_site_mask(1) & (1 << 12) != 0);

    // King Arthur: "Players can't control cards owned by other players."
    let mut state = realm();
    neutral(&mut state, 1, 12);
    let bearer = put(&mut state, "Foot Soldier", 0, 12, Region::Surface);
    deed(&mut state, bearer);
    let arthur = put(&mut state, "King Arthur", 0, 2, Region::Surface);
    check_state_based(&mut state);
    assert!(state.sites[12].unwrap().is_rubble);
    let index = state.unit_index(arthur).unwrap();
    state.units.remove(index);
    check_state_based(&mut state);
    assert!(state.site_owner_mask(0) & (1 << 12) != 0);

    // A Mirror Realm that copied Rubble costs its controller life too.
    let mut state = realm();
    state.sites[12] = Some(Site { copy_card: Some(card("Mirror Realm")), ..Site::played(card("Rubble"), 1, 12) });
    let raider = put(&mut state, "Raal Dromedary", 0, 7, Region::Surface);
    let life = state.avatar_of(1).unwrap().life;
    act(&mut state, 0, Action::MoveUnit { unit_id: raider, dest: surface(12) });
    act(&mut state, 0, Action::ChooseMoveAttack { attacker_id: raider, target: Some(AttackTarget::Site) });
    if actions(&state, 1).contains(&Action::Defend { units: 0 }) {
        act(&mut state, 1, Action::Defend { units: 0 });
    }
    assert_eq!(state.avatar_of(1).unwrap().life, life - 2);
}

// Codex, Rubble: "In all other ways, Rubble is treated the same as any other site." Roots of Yggdrasil FAQ, on
// destroyed Rubble: "Nothing (it turns into more Rubble, and thus doesn't change)."
#[test]
fn cards_treat_controlled_rubble_as_a_site() {
    let claimed = |state: &mut GameState, controller: u8, sq: u8| {
        let mut rubble = Site::played(card("Rubble"), controller, sq);
        rubble.owner = 1 - controller;
        state.sites[usize::from(sq)] = Some(rubble);
    };
    let with = |name: &str| {
        let mut state = realm();
        all_elements(&mut state);
        state.gain_mana(0, 20);
        state.players[0].hand = vec![card(name)];
        state
    };
    let cast_with = |state: &mut GameState, id: u16| {
        let cast = actions(state, 0).into_iter()
            .find(|a| matches!(a, Action::CastMagic { target_unit: Some(unit), .. } if *unit == id)).expect("an ally to choose");
        act(state, 0, cast);
    };

    // The strike of Ground Slam and Desecrate costs the Rubble's controller life.
    for (name, ally, power) in [("Ground Slam", "Raal Dromedary", 2), ("Desecrate", "Skeleton", 1)] {
        let mut state = with(name);
        claimed(&mut state, 1, 12);
        let ally = put(&mut state, ally, 0, 12, Region::Surface);
        let life = state.avatar_of(1).unwrap().life;
        cast_with(&mut state, ally);
        assert_eq!(state.avatar_of(1).unwrap().life, life - power, "{name}");
    }

    // Consecrate Wards it and may transform it.
    let mut state = with("Consecrate");
    claimed(&mut state, 0, 7);
    state.players[0].collection.push(card("Consecrated Ground"));
    let ally = put(&mut state, "Foot Soldier", 0, 7, Region::Surface);
    cast_with(&mut state, ally);
    act(&mut state, 0, Action::ChooseCard { card: Some(card("Consecrated Ground")) });
    let ground = state.sites[7].unwrap();
    assert!(ground.card == card("Consecrated Ground") && ground.ward && ground.controller == 0);

    // Consecrate FAQ: "If that site had no controller, no one will control the Consecrated Ground." When a Land
    // Deed that gave control leaves, the Ground is still a site: nobody builds on it, and Raze destroys it.
    let mut state = with("Consecrate");
    state.players[0].hand.push(card("Raze"));
    state.sites[7] = Some(Site { is_rubble: true, ..Site::played(card("Rubble"), 1, 7) });
    state.players[0].collection.push(card("Consecrated Ground"));
    let ally = put(&mut state, "Foot Soldier", 0, 7, Region::Surface);
    conjure_artifact_for(&mut state, "Land Deed", 0, 7, Region::Surface, Some(ally));
    check_state_based(&mut state);
    cast_with(&mut state, ally);
    act(&mut state, 0, Action::ChooseCard { card: Some(card("Consecrated Ground")) });
    state.artifacts.clear();
    check_state_based(&mut state);
    let ground = state.sites[7].as_mut().unwrap();
    assert!(ground.card == card("Consecrated Ground"));
    ground.ward = false;
    for player in [0, 1] {
        assert!(state.site_owner_mask(player) & (1 << 7) == 0 && state.legal_site_mask(player) & (1 << 7) == 0);
    }
    cast_with(&mut state, ally);
    assert_eq!(state.sites[7].unwrap().card, card("Rubble"));

    // The Great Drowning of Men floods the resulting Rubble. Corruptor Freak loses its Stealth when it deals damage.
    let mut state = with("The Great Drowning of Men");
    for sq in [3, 4, 5, 6] {
        site(&mut state, "Pond", sq);
    }
    claimed(&mut state, 1, 12);
    let soldier = put(&mut state, "Foot Soldier", 1, 12, Region::Surface);
    act(&mut state, 0, Action::CastAura { hand_idx: 0, anchor_sq: 12 });
    let freak = put(&mut state, "Corruptor Freak", 0, 7, Region::Surface);
    unit_mut(&mut state, freak).stealth = true;
    claimed(&mut state, 1, 7);
    let life = state.avatar_of(1).unwrap().life;
    act(&mut state, 0, Action::EndTurn);
    assert!(!unit(&state, freak).stealth);
    assert_eq!(state.avatar_of(1).unwrap().life, life - 2);
    act(&mut state, 1, Action::DrawChoice { deck: DeckChoice::Spellbook });
    act(&mut state, 1, Action::EndTurn);
    assert!(state.sites[12].unwrap().flooded_at.is_some() && state.unit_index(soldier).is_none());

    // Its controller keeps Rubble that something destroys.
    let mut state = with("Raze");
    claimed(&mut state, 1, 2);
    let target = put(&mut state, "Foot Soldier", 0, 2, Region::Surface);
    cast_with(&mut state, target);
    assert!(state.site_owner_mask(1) & (1 << 2) != 0);
}

fn settle_orders(state: &mut GameState) {
    for _ in 0..20 {
        let player = state.action_player();
        let Some(order) = actions(state, player).into_iter()
            .find(|a| matches!(a, Action::OrderSummonSite { .. } | Action::OrderGenesis { .. })) else { return };
        act(state, player, order);
    }
}
