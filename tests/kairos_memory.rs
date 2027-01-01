//! Kairos returns every archived card to its recorded state. That includes every effect that
//! applied to the card, and whether it had used an ability (FAQ).
use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{kill_unit_id, summon_token_at};
use sorcery_engine::engine::{Action, Activation, DeckSpec, apply_action_with, check_state_based_with, create_game_in_format};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{Artifact, Aura, GameFormat, GameState, Phase, Site, Unit};

const KAIROS: &str = "Kairos the Archivist";

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap_or_else(|| panic!("unknown card: {name}"))
}

/// Player 0 has the turn and controls a Valley on every square but 1 and 5. Their Avatar is at 2.
fn realm() -> GameState {
    let deck = || DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![card("Valley"); 15],
        spellbook: vec![card("Foot Soldier"); 30],
        collection: vec![],
    };
    let mut state = create_game_in_format([deck(), deck()], 7, 0, GameFormat::Constructed);
    (state.phase, state.turn) = (Phase::Main, 3);
    for (sq, site) in state.sites.iter_mut().enumerate() {
        *site = (![1, 5].contains(&sq)).then(|| Site::played(card("Valley"), 0, sq as u8));
    }
    for (player, sq) in [(0, 2), (1, 19)] {
        let avatar = state.players[player].avatar_unit_id;
        unit_mut(&mut state, avatar).sq = sq;
        state.players[player].hand.clear();
        state.gain_mana(player as u8, 20);
    }
    state
}

fn unit_mut(state: &mut GameState, id: u16) -> &mut Unit {
    let index = state.unit_index(id).unwrap();
    &mut state.units[index]
}

fn unit(state: &GameState, id: u16) -> Unit {
    state.units[state.unit_index(id).expect("in the realm")]
}

/// A card of its own, not a token, so it has somewhere to come back from.
fn put(state: &mut GameState, name: &str, player: u8, sq: u8) -> u16 {
    let id = summon_token_at(state, name, player, sq, Region::Surface).unwrap();
    let unit = unit_mut(state, id);
    (unit.entered_turn, unit.card) = (1, card(name));
    id
}

fn artifact(state: &mut GameState, name: &str, sq: u8, carried_by: Option<u16>) -> u16 {
    let id = state.alloc_id();
    state.artifacts.push(Artifact {
        id, card: card(name), owner: 0, controller: 0, sq, region: Region::Surface, carried_by, tapped: false, facing: 0,
    });
    id
}

fn actions(state: &GameState) -> Vec<Action> {
    expand_actions_with(state, 0, &StaticScriptRegistry::build())
}

fn act(state: &mut GameState, action: Action) {
    apply_action_with::<false, _>(state, 0, action, &StaticScriptRegistry::build(), &mut Vec::new())
        .unwrap_or_else(|error| panic!("{action:?}: {error}"));
}

fn settle(state: &mut GameState) {
    check_state_based_with::<false, _>(state, &StaticScriptRegistry::build(), &mut Vec::new());
}

fn cast_kairos(state: &mut GameState) -> u16 {
    state.players[0].hand.insert(0, card(KAIROS));
    act(state, Action::CastMinion { hand_idx: 0, sq: 12, region: Region::Surface });
    state.units.iter().find(|unit| unit.card == card(KAIROS)).unwrap().id
}

fn restore(state: &mut GameState, kairos: u16) {
    kill_unit_id(state, kairos);
    settle(state);
    assert!(state.unit_index(kairos).is_none());
}

fn empties(goblet: u16) -> impl Fn(&Action) -> bool {
    move |action| matches!(action, Action::ActivateAbility { source_id, ability: Activation::SpendPower(_) } if *source_id == goblet)
}

#[test]
fn kairos_empties_a_hemogoblet_when_its_minion_comes_back() {
    let mut state = realm();
    let avatar = state.players[0].avatar_unit_id;
    let goblet = artifact(&mut state, "Hemogoblet", 2, Some(avatar));
    let soldier = put(&mut state, "Foot Soldier", 0, 2);
    let kairos = cast_kairos(&mut state);
    act(&mut state, Action::ActivateAbility { source_id: goblet, ability: Activation::StorePower { unit_id: soldier } });
    assert!(state.unit_index(soldier).is_none());
    restore(&mut state, kairos);
    assert!(state.unit_index(soldier).is_some());
    assert!(!actions(&state).iter().any(empties(goblet)), "the goblet was empty");
}

#[test]
fn kairos_disables_a_hollow_one_again() {
    let mut state = realm();
    let hollow = put(&mut state, "Hollow One", 0, 7);
    let kairos = cast_kairos(&mut state);
    assert!(unit(&state, hollow).is_disabled());
    let soldier = put(&mut state, "Foot Soldier", 1, 6);
    kill_unit_id(&mut state, soldier);
    settle(&mut state);
    assert!(!unit(&state, hollow).is_disabled());
    restore(&mut state, kairos);
    assert!(unit(&state, hollow).is_disabled(), "it was recorded before anything died nearby");
}

#[test]
fn kairos_gives_frontier_settlers_their_ability_back() {
    let mut state = realm();
    let settlers = put(&mut state, "Frontier Settlers", 0, 6);
    let kairos = cast_kairos(&mut state);
    let play = |action: &Action| matches!(action, Action::ActivateAbility { source_id, ability: Activation::PlayAtlas { .. } } if *source_id == settlers);
    let first = actions(&state).into_iter().find(play).expect("a site to play");
    act(&mut state, first);
    assert!(unit(&state, settlers).tapped);
    restore(&mut state, kairos);
    assert!(!unit(&state, settlers).tapped);
    assert!(actions(&state).iter().any(play), "they had their ability");
}

fn cast_magic_on(state: &mut GameState, name: &str, target: u16) {
    state.players[0].hand.insert(0, card(name));
    let cast = actions(state).into_iter().find(|action| {
        matches!(action, Action::CastMagic { hand_idx: 0, target_unit: Some(id), .. } if *id == target)
    }).unwrap_or_else(|| panic!("no {name} on {target}"));
    act(state, cast);
}

fn end_turn(state: &mut GameState) {
    let player = state.active_player;
    let mut reply = |state: &mut GameState, player: u8, action| {
        apply_action_with::<false, _>(state, player, action, &StaticScriptRegistry::build(), &mut Vec::new()).unwrap();
    };
    reply(state, player, Action::EndTurn);
    while state.phase != Phase::Main {
        let player = state.action_player();
        let first = expand_actions_with(state, player, &StaticScriptRegistry::build())[0];
        reply(state, player, first);
    }
}

// The Snail's copy ends after Kairos recorded it. He still has to know which card it is.
#[test]
fn kairos_finds_an_assimilator_snail_after_its_copy_ends() {
    let mut state = realm();
    let snail = put(&mut state, "Assimilator Snail", 0, 7);
    state.players[0].cemetery.push(card("Foot Soldier"));
    act(&mut state, Action::ActivateAbility { source_id: snail, ability: Activation::CopyDeadMinion { owner: 0, index: 0 } });
    assert_eq!(unit(&state, snail).card, card("Foot Soldier"));
    let kairos = cast_kairos(&mut state);
    for _ in 0..2 {
        end_turn(&mut state);
    }
    assert_eq!(unit(&state, snail).card, card("Assimilator Snail"));
    restore(&mut state, kairos);
    assert_eq!(unit(&state, snail).card, card("Foot Soldier"), "it was recorded as a copy");
    for _ in 0..2 {
        end_turn(&mut state);
    }
    assert_eq!(unit(&state, snail).card, card("Assimilator Snail"), "and the copy still ends");
}

#[test]
fn kairos_taps_no_minion_beside_a_false_idol() {
    let mut state = realm();
    artifact(&mut state, "False Idol", 7, None);
    let soldier = put(&mut state, "Foot Soldier", 0, 7);
    unit_mut(&mut state, soldier).tapped = true;
    let kairos = cast_kairos(&mut state);
    for _ in 0..2 {
        end_turn(&mut state);
    }
    assert!(!unit(&state, soldier).tapped);
    let hand = state.players[1].hand.len();
    state.players[0].hand.clear();
    restore(&mut state, kairos);
    assert!(unit(&state, soldier).tapped);
    end_turn(&mut state);
    let drawn = state.players[1].hand.len() - hand;
    assert!(drawn <= 1, "only the card for the turn, not {drawn}");
}

// The Frog has taken the Soldier's place, and the Soldier is banished.
#[test]
fn kairos_returns_an_artifact_whose_bearer_is_another_card_now() {
    let mut state = realm();
    for sq in [10, 15] {
        state.sites[sq] = Some(Site::played(card("Pond"), 0, sq as u8));
    }
    let soldier = put(&mut state, "Foot Soldier", 1, 7);
    let toolbox = artifact(&mut state, "Toolbox", 7, Some(soldier));
    let kairos = cast_kairos(&mut state);
    cast_magic_on(&mut state, "Pollimorph", soldier);
    assert_ne!(unit(&state, soldier).card, card("Foot Soldier"));
    sorcery_engine::effects::move_unit_to(&mut state, soldier, 8, Region::Surface);
    restore(&mut state, kairos);
    let toolbox = state.artifacts.iter().find(|artifact| artifact.id == toolbox).unwrap();
    assert_eq!((toolbox.sq, toolbox.carried_by), (7, None));
    assert_eq!(unit(&state, soldier).sq, 8);
}

// FAQ AYzs1yzagvbEjpvZ5FmdZX: "The test for inclusion in the archive is if the effect is currently applying to a
// card in the realm." Dream-Quest can put an Omphalos or a site to sleep, and neither is a unit (FAQ dadbf02c).
#[test]
fn kairos_wakes_a_spellcaster_that_is_not_a_unit_or_puts_it_back_to_sleep() {
    for site in [false, true] {
        let mut state = realm();
        let omphalos = artifact(&mut state, "Char Omphalos", 6, None);
        state.sites[7] = Some(Site { entered_at: 7, ..Site::played(card("River of Flame"), 0, 7) });
        state.sites[8] = Some(Site::played(card("Observatory"), 0, 8));
        let dream = |state: &mut GameState| {
            state.players[0].hand.insert(0, card("Dream-Quest"));
            let cast = actions(state).into_iter().find(|action| matches!(action, Action::CastMagic { hand_idx: 0, .. }));
            act(state, cast.expect("Dream-Quest"));
            act(state, if site { Action::ChooseSquare { sq: Some(7) } } else { Action::ChooseArtifact { artifact_id: Some(omphalos) } });
        };
        let mut later = state.clone();
        let kairos = cast_kairos(&mut later);
        dream(&mut later);
        assert_eq!(later.scheduled_wake_searches(0), 1);
        restore(&mut later, kairos);
        assert_eq!(later.scheduled_wake_searches(0), 0, "it was recorded awake");

        dream(&mut state);
        let fire = state.thresholds_of(0).fire;
        let kairos = cast_kairos(&mut state);
        let river = state.sites[7].take().unwrap().card;
        let slot = state.artifacts.iter().position(|artifact| artifact.id == omphalos).unwrap();
        let char_omphalos = state.artifacts.remove(slot).card;
        state.players[0].cemetery.extend([river, char_omphalos]);
        settle(&mut state);
        restore(&mut state, kairos);
        assert_eq!(state.thresholds_of(0).fire, fire, "a site recorded asleep gives no threshold");
        let book = state.players[0].spellbook.len();
        end_turn(&mut state);
        assert_eq!(book - state.players[0].spellbook.len(), usize::from(site), "an Omphalos recorded asleep draws nothing");
    }
}

// FAQ: "The Storyline isn't archived." What is dying when his Deathrite resolves still dies.
#[test]
fn kairos_does_not_save_what_dies_with_him() {
    for unharmed in [false, true] {
        let mut state = realm();
        let beast = put(&mut state, "Colicky Dragonettes", 1, 6);
        let kairos = cast_kairos(&mut state);
        unit_mut(&mut state, beast).sq = 7;
        kill_unit_id(&mut state, kairos);
        if !unharmed {
            kill_unit_id(&mut state, beast);
        }
        settle(&mut state);
        assert!(state.players[0].banished.contains(&card(KAIROS)));
        assert_eq!(state.unit_index(beast).is_some(), unharmed);
        assert_eq!(state.players[1].cemetery.contains(&card("Colicky Dragonettes")), !unharmed);
        if unharmed {
            assert_eq!(unit(&state, beast).sq, 6);
        }
    }
}

// The dying unit is a new one. The card that Kairos recorded returns as the unit it was then.
#[test]
fn kairos_returns_a_card_whose_later_unit_dies_with_him() {
    let mut state = realm();
    let soldier = put(&mut state, "Foot Soldier", 1, 6);
    let kairos = cast_kairos(&mut state);
    let later = state.alloc_id();
    let recast = unit_mut(&mut state, soldier);
    (recast.id, recast.sq) = (later, 7);
    kill_unit_id(&mut state, kairos);
    kill_unit_id(&mut state, later);
    settle(&mut state);
    assert!(state.unit_index(later).is_none());
    assert_eq!(unit(&state, soldier).sq, 6);
    assert!(state.players[1].cemetery.is_empty());
}

// Codex, Stealth: an ability costs Stealth when the storyline empties. Casting Kairos put that on the storyline, and
// the recorded caster still had Stealth.
#[test]
fn kairos_returns_stealth_that_the_recorded_storyline_was_about_to_end() {
    let mut state = realm();
    let witch = put(&mut state, "Sea Witch", 0, 7);
    unit_mut(&mut state, witch).stealth = true;
    state.players[0].hand.insert(0, card(KAIROS));
    let cast = actions(&state).into_iter().find(|action| {
        matches!(action, Action::CastMinionWithCaster { hand_idx: 0, caster_id, .. } if *caster_id == witch)
    });
    act(&mut state, cast.expect("the witch casts Kairos"));
    let kairos = state.units.iter().find(|unit| unit.card == card(KAIROS)).unwrap().id;
    assert!(!unit(&state, witch).stealth);
    restore(&mut state, kairos);
    sorcery_engine::engine::finish_action::<false, _>(&mut state, &StaticScriptRegistry::build(), &mut Vec::new());
    assert!(unit(&state, witch).stealth);
}

// The Drought was there last, so the sites are dry in the picture. The Flood comes back after it.
#[test]
fn kairos_returns_a_flood_beneath_a_later_drought() {
    let mut state = realm();
    for (name, entered_at) in [("Flood", 1), ("Drought", 2)] {
        let id = state.alloc_id();
        state.auras.push(Aura {
            id, card: card(name), owner: 0, controller: 0, sq_mask: 1 << 6 | 1 << 7 | 1 << 11 | 1 << 12, entered_turn: 1,
            entered_at, border: None, mesmerism: None, animation: None, copied_from: None,
        });
    }
    let kairos = cast_kairos(&mut state);
    assert_eq!(state.thresholds_of(0).water, 0);
    let flood = state.auras.remove(0);
    state.players[0].cemetery.push(flood.card);
    restore(&mut state, kairos);
    assert_eq!(state.auras.len(), 2);
    assert_eq!(state.thresholds_of(0).water, 0);
}
