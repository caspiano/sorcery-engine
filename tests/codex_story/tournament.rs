// Optional event rules from Death Blow, Setup and Tournament Rules.
use sorcery_engine::session::Player;
use super::*;
use sorcery_engine::effects::{deal_damage_simultaneously, deal_damage_to_unit_id};
use sorcery_engine::session::{
    Choice, DeckChoice, GameConfig, GameFormat, Session, TournamentRules,
};

fn setup(first_player: u8) -> GameConfig {
    let mut pack = deck("Sorcerer");
    pack.atlas = ["Valley", "Pond", "Spire", "Wasteland"].map(card).repeat(3);
    pack.spellbook = ["Bosk Troll", "Zap!", "Brown Bears", "Blink"]
        .map(card)
        .repeat(6);
    GameConfig {
        references: [None; 2],
        decks: [pack.clone(), pack],
        seed: 771,
        first_player: Player::try_from(first_player).unwrap(),
        format: GameFormat::Limited,
        tournament: Default::default(),
    }
}

fn look() -> TournamentRules {
    TournamentRules {
        second_player_look: true,
        ..Default::default()
    }
}

#[track_caller]
fn reply(game: &mut Session, seat: u8, action: Action) {
    let player = seat.try_into().unwrap();
    let decision = game.decision(player).expect("chooser");
    game.check_projection(&decision).unwrap();
    let choices = &decision.observation().visible_choices;
    let index = choices
        .iter()
        .position(|&a| a == action)
        .unwrap_or_else(|| panic!("player {seat} missing {action:?} in {choices:?}"));
    game.submit(player, &decision, Choice::Visible(index))
        .unwrap();
}

#[test]
fn only_the_second_player_can_inspect_one_pile_after_both_mulligans() {
    for first in 0..=1 {
        let second = 1 - first;
        let viewer = second.try_into().unwrap();
        let opponent = first.try_into().unwrap();
        let mut regular = Session::new(setup(first)).unwrap();
        let redraw = Action::Mulligan {
            count: 2,
            indices: [0, 3, 0],
        };
        reply(&mut regular, first, Action::KeepHand);
        reply(&mut regular, second, redraw);
        assert_eq!(regular.state().turn, 1);
        for deck in [None, Some(DeckChoice::Atlas), Some(DeckChoice::Spellbook)] {
            for bottom in [false, true] {
                let mut game = Session::new(setup(first).tournament(look())).unwrap();
                reply(&mut game, first, Action::KeepHand);
                let choose = Action::ChooseDeck { deck };
                assert!(!game.state().actions(Player::try_from(second).unwrap()).contains(&choose));
                reply(&mut game, second, redraw);
                assert_eq!(game.state().turn, 0);
                assert_eq!(game.state().action_player(), second);
                assert!(game.decision(opponent).is_none());
                let mut state = game.state().clone();
                assert!(state.apply(Player::try_from(first).unwrap(), choose).is_err());
                assert!(
                    state
                        .apply(Player::try_from(second).unwrap(), Action::ChooseBottom { bottom })
                        .is_err()
                );
                let own = &regular.state().players[usize::from(second)];
                let mut atlas = own.atlas.clone();
                let mut spells = own.spellbook.clone();
                let unseen = game.observe(viewer);
                assert!(unseen.known_atlas.is_none() && unseen.known_spellbook.is_none());
                let before_other = game.observe(opponent);
                let before_public = game.observe_spectator();
                reply(&mut game, second, choose);
                if let Some(deck) = deck {
                    assert_eq!(game.observe(opponent), before_other);
                    assert_eq!(game.observe_spectator(), before_public);
                    let view = game.observe(viewer);
                    let pile: &mut [CardId] = match deck {
                        DeckChoice::Atlas => {
                            assert!(view.known_spellbook.is_none());
                            assert_eq!(view.known_atlas.unwrap().top, atlas.last().copied());
                            &mut atlas
                        }
                        DeckChoice::Spellbook => {
                            assert!(view.known_atlas.is_none());
                            assert_eq!(view.known_spellbook.unwrap().top, spells.last().copied());
                            &mut spells
                        }
                    };
                    assert!(!game.state().actions(Player::try_from(second).unwrap()).contains(&choose));
                    assert!(game.state().clone().apply(Player::try_from(second).unwrap(), choose).is_err());
                    reply(&mut game, second, Action::ChooseBottom { bottom });
                    if bottom {
                        pile.rotate_right(1);
                    }
                }
                let after = &game.state().players[usize::from(second)];
                assert_eq!(after.hand, own.hand);
                assert_eq!(after.atlas, atlas);
                assert_eq!(after.spellbook, spells);
                assert_eq!(game.state().turn, 1);
                assert_eq!(game.state().action_player(), first);
                assert_eq!(game.state().actions(Player::try_from(first).unwrap()), regular.state().actions(Player::try_from(first).unwrap()));
            }
        }
    }
}

#[test]
fn a_post_mulligan_look_precedes_the_first_players_start_triggers() {
    for first in 0..=1 {
        let mut config = setup(first);
        config.decks[usize::from(first)].avatar = card("Seer");
        let mut game = Session::new(config.tournament(look())).unwrap();
        let second = 1 - first;
        // The order the host accepts the opening replies cannot change the chooser.
        reply(&mut game, second, Action::KeepHand);
        reply(&mut game, first, Action::KeepHand);
        for (player, turn) in [(second, 0), (first, 1)] {
            assert_eq!(game.state().turn, turn);
            assert_eq!(game.state().action_player(), player);
            reply(
                &mut game,
                player,
                Action::ChooseDeck {
                    deck: Some(DeckChoice::Spellbook),
                },
            );
            let view = game.observe(player.try_into().unwrap());
            let seat = &game.state().players[usize::from(player)];
            assert_eq!(
                view.known_spellbook.unwrap().top,
                seat.spellbook.last().copied()
            );
            reply(&mut game, player, Action::ChooseBottom { bottom: false });
        }
        assert_eq!(game.state().turn, 1);
        assert_eq!(game.state().action_player(), first);
        assert!(
            !game
                .state()
                .actions(Player::try_from(first).unwrap())
                .iter()
                .any(|action| matches!(action, Action::ChooseDeck { .. }))
        );
    }
}

#[test]
fn a_post_mulligan_look_cannot_open_an_empty_pile() {
    for count in [0, 1, 2] {
        let mut state = setup(0).tournament(look()).deal().unwrap();
        state.apply(Player::P0, Action::KeepHand).unwrap();
        state.players[1].atlas.clear();
        state.players[1].spellbook.truncate(count);
        state.apply(Player::P1, Action::KeepHand).unwrap();
        if count == 0 {
            assert_eq!(state.turn, 1);
            continue;
        }
        let empty = Action::ChooseDeck {
            deck: Some(DeckChoice::Atlas),
        };
        assert!(!state.actions(Player::P1).contains(&empty));
        assert!(state.apply(Player::P1, empty).is_err());
        let mut expected = state.players[1].spellbook.clone();
        expected.rotate_right(1);
        state
            .apply(
                Player::P1,
                Action::ChooseDeck {
                    deck: Some(DeckChoice::Spellbook),
                },
            )
            .unwrap();
        state
            .apply(Player::P1, Action::ChooseBottom { bottom: true })
            .unwrap();
        assert_eq!(state.players[1].spellbook, expected);
        assert_eq!(state.turn, 1);
    }
}

#[test]
fn ignoring_simultaneous_death_blows_still_awards_the_next_single_blow() {
    for first in 0..=1 {
        for victim in [0, 1] {
            for ignore in [false, true] {
                let rules = TournamentRules {
                    ignore_simultaneous_death_blows: ignore,
                    ..Default::default()
                };
                let mut state = setup(first).tournament(rules).deal().unwrap();
                state.apply(Player::try_from(first).unwrap(), Action::KeepHand).unwrap();
                state.apply(Player::try_from(1 - first).unwrap(), Action::KeepHand).unwrap();
                assert_eq!(state.turn, 1);
                state.turn = 3;
                state.phase = Phase::Main;
                let ids = [first, 1 - first].map(|p| {
                    let id = state.players[usize::from(p)].avatar_unit_id;
                    let avatar = unit_mut(&mut state, id);
                    avatar.life = 0;
                    avatar.deaths_door = true;
                    avatar.door_turn = 2;
                    avatar.id
                });
                let mut next = realm();
                next.clone_from(&state);
                deal_damage_simultaneously(&mut next, &ids, 1);
                assert_eq!(next.winner, None);
                assert_eq!(next.phase, if ignore { Phase::Main } else { Phase::Over });
                if ignore {
                    let id = next.players[victim].avatar_unit_id;
                    deal_damage_to_unit_id(&mut next, id, 1);
                    assert_eq!(next.phase, Phase::Over);
                    assert_eq!(next.winner, Some(1 - victim as u8));
                }
            }
        }
    }
}

#[cfg(feature = "serde")]
#[test]
fn a_replay_resumes_the_private_look_with_the_event_rules_intact() {
    use sorcery_engine::session::Replay;
    let rules = TournamentRules {
        ignore_simultaneous_death_blows: true,
        ..look()
    };
    let mut game = Session::recording(setup(1).tournament(rules), "event").unwrap();
    reply(&mut game, 1, Action::KeepHand);
    reply(&mut game, 0, Action::KeepHand);
    reply(
        &mut game,
        0,
        Action::ChooseDeck {
            deck: Some(DeckChoice::Atlas),
        },
    );
    let saved = serde_json::to_vec(game.replay().unwrap()).unwrap();
    let replay: Replay = serde_json::from_slice(&saved).unwrap();
    let mut restored = replay.restore("event").unwrap();
    assert_eq!(restored.state().tournament, rules);
    for session in [&mut game, &mut restored] {
        reply(session, 0, Action::ChooseBottom { bottom: true });
    }
    assert_eq!(
        sorcery_engine::ecs::snapshot::capture(restored.state()),
        sorcery_engine::ecs::snapshot::capture(game.state())
    );
    let regular = Session::recording(setup(1), "event").unwrap();
    let legacy = serde_json::to_value(regular.replay().unwrap()).unwrap();
    assert!(legacy.get("tournament").is_none());
    let log: Replay = serde_json::from_value(legacy).unwrap();
    assert_eq!(
        log.restore("event").unwrap().state().tournament,
        TournamentRules::default()
    );
}

// Written before the rules moved into GameConfig. Only the card IDs are filled in.
#[cfg(feature = "serde")]
fn old_log() -> serde_json::Value {
    let deck = serde_json::json!({
        "avatar": card("Magician"),
        "atlas": [],
        "spellbook": vec![card("Grey Wolves"); 60],
        "collection": [],
    });
    serde_json::json!({
        "schema": 1,
        "build": "event",
        "config": {
            "decks": [deck, deck],
            "seed": 17,
            "first_player": 0,
            "format": { "variant": "Constructed" },
        },
        "tournament": { "second_player_look": true, "ignore_simultaneous_death_blows": false },
        "steps": [
            { "revision": 0, "viewer": 0, "choice": { "Visible": 0 } },
            { "revision": 1, "viewer": 1, "choice": { "Visible": 0 } },
            { "revision": 2, "viewer": 1, "choice": { "Visible": 1 } },
        ],
    })
}

#[cfg(feature = "serde")]
#[test]
fn a_log_with_rules_beside_the_config_restores_and_is_written_back_unchanged() {
    use sorcery_engine::session::Replay;
    let load = |log: &serde_json::Value| {
        serde_json::from_value::<Replay>(log.clone()).unwrap().restore("event")
    };
    let restored = load(&old_log()).unwrap();
    assert_eq!(restored.state().tournament, look());
    // The third reply declined the look, which only these rules offer.
    assert_eq!((restored.revision(), restored.state().turn), (3, 1));
    // Builds without the config field must still find the rules.
    assert_eq!(serde_json::to_value(restored.replay().unwrap()).unwrap(), old_log());

    let mut plain = old_log();
    plain.as_object_mut().unwrap().remove("tournament");
    assert!(load(&plain).is_err(), "the standard opening ends after two replies");
    plain["steps"].as_array_mut().unwrap().pop();
    let restored = load(&plain).unwrap();
    assert_eq!(restored.state().tournament, TournamentRules::default());
    assert_eq!(serde_json::to_value(restored.replay().unwrap()).unwrap(), plain);
}

#[cfg(feature = "serde")]
#[test]
fn a_log_cannot_state_two_different_sets_of_rules() {
    use sorcery_engine::session::Replay;
    let beside = old_log()["tournament"].clone();
    let load = |inside: &serde_json::Value, beside: Option<&serde_json::Value>| {
        let mut log = old_log();
        log["config"]["tournament"] = inside.clone();
        match beside {
            Some(rules) => log["tournament"] = rules.clone(),
            None => drop(log.as_object_mut().unwrap().remove("tournament")),
        }
        serde_json::from_value::<Replay>(log)
    };
    // A config serialized on its own carries the rules inside.
    for log in [load(&beside, None), load(&beside, Some(&beside))] {
        assert_eq!(log.unwrap().restore("event").unwrap().state().tournament, look());
    }
    // An explicit standard choice conflicts too.
    for inside in [serde_json::json!({}), serde_json::json!({ "ignore_simultaneous_death_blows": true })] {
        let error = load(&inside, Some(&beside)).err().unwrap().to_string();
        assert!(error.contains("two different sets of tournament rules"), "{error}");
    }
}

#[test]
fn a_study_deal_uses_the_configured_event_rules() {
    let state = setup(0).tournament(look()).deal_for_study().unwrap();
    assert_eq!(state.tournament, look());
    assert_eq!(setup(0).tournament, TournamentRules::default());
}
