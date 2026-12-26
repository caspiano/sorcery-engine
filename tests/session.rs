use sorcery_engine::session::*;

fn config() -> GameConfig {
    let deck = DeckSpec {
        avatar: card_by_name("Sorcerer").unwrap(),
        atlas: sorcery_engine::generated_cards::CARDS
            .iter()
            .filter(|c| !c.is_token && c.card_type == sorcery_engine::cards::CardType::Site)
            .take(30)
            .map(|c| CardId(c.id))
            .collect(),
        spellbook: vec![card_by_name("Grey Wolves").unwrap(); 60],
        collection: vec![],
    };
    GameConfig {
        references: [None; 2],
        decks: [deck.clone(), deck],
        seed: 17,
        first_player: 0,
        format: GameFormat::Constructed,
    }
}

#[test]
fn reject_malformed_deals_before_spawn() {
    let mut bad = config();
    bad.first_player = 2;
    assert!(matches!(bad.deal(), Err(SetupError::InvalidSeat(2))));
    for avatar in [CardId(u16::MAX), card_by_name("Valley").unwrap()] {
        let mut bad = config();
        bad.decks[1].avatar = avatar;
        assert!(matches!(
            bad.deal(),
            Err(SetupError::IllegalDeck { seat: 1, .. })
        ));
    }
    assert!(config().deal().is_ok());
}

#[test]
fn sorcerer_projection_covers_opening_and_first_turns() {
    use sorcery_engine::{StaticScriptRegistry, ecs::observation::observe_for_policy};
    let rules = StaticScriptRegistry::build();
    let mut state = config().deal().unwrap();
    let mut taps = 0;
    for step in 0..10 {
        let seat = if step < 2 {
            step
        } else {
            state.action_player()
        };
        let view = observe_for_policy(&state, seat.try_into().unwrap(), &rules);
        let actions = state.actions(seat);
        assert_eq!(view.visible_choices, actions);
        for &action in &actions {
            if matches!(action, Action::ActivateAbility { .. }) {
                state.clone().apply(seat, action).unwrap();
                taps += 1;
            }
        }
        state
            .apply(
                seat,
                if step < 2 {
                    Action::KeepHand
                } else {
                    actions[0]
                },
            )
            .unwrap();
    }
    assert!(taps >= 2);
}
fn keep(d: &Decision) -> Choice {
    Choice::Visible(
        d.observation()
            .visible_choices
            .iter()
            .position(|a| *a == Action::KeepHand)
            .unwrap(),
    )
}

#[test]
fn both_opening_orders_expire_delayed_and_foreign_replies() {
    for first in 0..2u8 {
        let mut game = Session::new(config()).unwrap();
        let p = Player::try_from(first).unwrap();
        let q = Player::try_from(1 - first).unwrap();
        assert_eq!(game.pending_players().count(), 2);
        let d = game.decision(p).unwrap();
        let delayed = game.decision(q).unwrap();
        assert_eq!(d.seat(), p);
        let mut other = Session::new(config()).unwrap();
        assert_eq!(other.submit(p, &d, keep(&d)), Err(SubmitError::Stale));
        assert_eq!(game.submit(q, &d, keep(&d)), Err(SubmitError::WrongViewer));
        assert_eq!(
            game.submit(p, &d, Choice::Visible(usize::MAX)),
            Err(SubmitError::InvalidChoice)
        );
        assert_eq!(
            game.submit(p, &d, Choice::Stolen(0)),
            Err(SubmitError::InvalidChoice)
        );
        assert_eq!(game.revision(), 0);
        assert_eq!(game.observe(p), *d.observation());
        game.submit(p, &d, keep(&d)).unwrap();
        assert_eq!(game.pending_players().collect::<Vec<_>>(), vec![q]);
        assert!(game.decision(p).is_none());
        assert_eq!(
            game.submit(q, &delayed, keep(&delayed)),
            Err(SubmitError::Stale)
        );
        let fresh = game.decision(q).unwrap();
        game.submit(q, &fresh, keep(&fresh)).unwrap();
        assert_eq!(game.revision(), 2);
        assert_eq!(game.pending_players().count(), 1);
    }
}

#[cfg(feature = "ecs-replay")]
#[test]
fn replay_only_accepted_replies_with_pinned_rules() {
    let mut game = Session::recording(config(), "fixture").unwrap();
    for i in 0..10 {
        let p = game.pending_players().next().unwrap();
        let d = game.decision(p).unwrap();
        assert!(d.is_supported());
        let choice = if i < 2 { keep(&d) } else { Choice::Visible(0) };
        game.submit(p, &d, choice).unwrap();
        assert!(game.submit(p, &d, choice).is_err());
    }
    let json = serde_json::to_value(game.replay().unwrap()).unwrap();
    assert_eq!(json["steps"].as_array().unwrap().len(), 10);
    let decode = |v| serde_json::from_value::<Replay>(v).unwrap();
    let restored = decode(json.clone()).restore("fixture").unwrap();
    assert_eq!(
        sorcery_engine::ecs::snapshot::capture(game.state()),
        sorcery_engine::ecs::snapshot::capture(restored.state())
    );
    assert!(decode(json.clone()).restore("other").is_err());
    for (path, n) in [
        ("/schema", 2),
        ("/steps/0/revision", 1),
        ("/steps/1/viewer", 2),
        ("/steps/2/choice/Visible", 999),
    ] {
        let mut bad = json.clone();
        *bad.pointer_mut(path).unwrap() = n.into();
        assert!(decode(bad).restore("fixture").is_err());
    }
}

#[test]
fn blind_atlas_locks_before_placement_and_expires_other_replies() {
    let p = 0.try_into().unwrap();
    let mut prior = None;
    for name in ["Valley", "Mirror Realm", "Rift Valley"] {
        let mut c = config();
        c.decks[0].avatar = card_by_name("Pathfinder").unwrap();
        c.decks[0].atlas = vec![card_by_name(name).unwrap()];
        let mut game = Session::for_study(c).unwrap();
        for n in 0..2u8 {
            let player = n.try_into().unwrap();
            let d = game.decision(player).unwrap();
            game.submit(player, &d, keep(&d)).unwrap();
        }
        let d = game.decision(p).unwrap();
        assert!(matches!(
            d.special_choices(),
            [SpecialChoice::CommitAtlas { .. }]
        ));
        assert_eq!(game.unrepresented_actions(&d), Ok(vec![]));
        let observed = (d.observation().clone(), d.special_choices().to_vec());
        if let Some(old) = prior {
            assert_eq!(observed, old);
        }
        prior = Some(observed);
        game.submit(p, &d, Choice::Special(0)).unwrap();
        assert_eq!(
            game.submit(p, &d, Choice::Special(0)),
            Err(SubmitError::Stale)
        );
        let placement = game.decision(p).unwrap();
        assert_eq!(game.unrepresented_actions(&placement), Ok(vec![]));
        assert!(placement.special_choices().is_empty());
        assert!(!placement.observation().visible_choices.is_empty());
        assert_eq!(
            game.submit(p, &placement, Choice::Special(0)),
            Err(SubmitError::InvalidChoice)
        );
        game.submit(p, &placement, Choice::Visible(0)).unwrap();
    }
}

#[cfg(feature = "ecs-replay")]
#[test]
fn wire_request_excludes_the_host_mapping_and_replays_atlas_commitment() {
    let mut c = config();
    c.decks[0].avatar = card_by_name("Pathfinder").unwrap();
    let mut game = Session::recording(c, "test").unwrap();
    for n in 0..2u8 {
        let p = n.try_into().unwrap();
        let d = game.decision(p).unwrap();
        game.submit(p, &d, keep(&d)).unwrap();
    }
    let p = 0.try_into().unwrap();
    let d = game.decision(p).unwrap();
    let json = serde_json::to_value(&d).unwrap();
    assert_eq!(json.as_object().unwrap().len(), 4);
    assert_eq!(json["revision"], 2);
    assert_eq!(json["view"]["viewer"], 0);
    assert_eq!(json["seat"], 0);
    assert!(json["special"][0]["CommitAtlas"].is_object());
    game.submit(p, &d, Choice::Special(0)).unwrap();
    let stored = serde_json::to_string(game.replay().unwrap()).unwrap();
    let mut restored = serde_json::from_str::<Replay>(&stored)
        .unwrap()
        .restore("test")
        .unwrap();
    assert_eq!(restored.observe(p), game.observe(p));
    let placement = restored.decision(p).unwrap();
    assert!(placement.special_choices().is_empty());
    restored.submit(p, &placement, Choice::Visible(0)).unwrap();
}

fn with_dragon(seat: usize) -> GameConfig {
    let mut setup = config();
    let dragon = card_by_name("Ignis Rex").unwrap();
    setup.decks[seat].avatar = card_by_name("Dragonlord").unwrap();
    setup.decks[seat].spellbook[0] = dragon;
    setup.references[seat] = Some(dragon);
    setup
}

#[test]
fn public_references_are_checked_outside_the_deck_and_shown_to_both_seats() {
    for seat in 0..2 {
        let setup = with_dragon(seat);
        let dragon = setup.references[seat].unwrap();
        setup.validate().unwrap();
        let session = Session::new(setup.clone()).unwrap();
        for viewer in 0..2u8 {
            let seen = session.observe(viewer.try_into().unwrap());
            assert_eq!(seen.players[seat].reference, Some(dragon));
            assert_eq!(seen.players[1 - seat].reference, None);
            assert_eq!(seen.players[seat].collection_count, 0);
        }
        let state = session.state();
        let p = &state.players[seat];
        assert_eq!(p.spellbook.iter().chain(p.hand.iter()).filter(|&&c| c == dragon).count(), 1);
        for reference in [None, card_by_name("Wyvern"), card_by_name("Valley"), Some(CardId(u16::MAX))] {
            let mut bad = setup.clone();
            bad.references[seat] = reference;
            assert!(matches!(bad.validate(), Err(SetupError::InvalidDeck { seat: failed, .. }) if failed == seat as u8));
            assert!(Session::new(bad.clone()).is_err());
            assert!(Session::for_study(bad).is_err());
        }
        let mut unexpected = setup;
        unexpected.references[1 - seat] = Some(dragon);
        assert!(unexpected.deal().is_err());
    }
}

#[cfg(feature = "ecs-replay")]
#[test]
fn replay_rechecks_and_restores_the_registered_reference() {
    let mut legacy = serde_json::to_value(config()).unwrap();
    assert!(legacy.get("references").is_none());
    let restored: GameConfig = serde_json::from_value(legacy.clone()).unwrap();
    assert_eq!(restored.references, [None; 2]);
    legacy["decks"][0]["avatar"] = serde_json::json!(card_by_name("Dragonlord").unwrap());
    assert!(Session::new(serde_json::from_value(legacy).unwrap()).is_err());

    let setup = with_dragon(1);
    let mut game = Session::recording(setup, "dragon").unwrap();
    let viewer = 1u8.try_into().unwrap();
    let d = game.decision(viewer).unwrap();
    game.submit(viewer, &d, keep(&d)).unwrap();
    let mut encoded = serde_json::to_value(game.replay().unwrap()).unwrap();
    let stored: Replay = serde_json::from_value(encoded.clone()).unwrap();
    let recovered = stored.restore("dragon").unwrap();
    assert_eq!(recovered.observe(viewer), game.observe(viewer));
    assert_eq!(recovered.revision(), 1);
    encoded["config"]["references"][1] = serde_json::Value::Null;
    let malformed: Replay = serde_json::from_value(encoded).unwrap();
    assert!(malformed.restore("dragon").is_err());
}

#[cfg(feature = "ecs-replay")]
#[test]
fn public_reference_data_must_be_plain_card_definitions() {
    use serde_json::{from_value, json};
    use sorcery_engine::deck::DeckRules;

    let setup = with_dragon(1);
    let avatar = setup.decks[1].avatar;
    let dragon = setup.references[1].unwrap();
    let recording = Session::recording(setup.clone(), "reference").unwrap();
    for (serial, mark) in [(0, 6), (15, 0), (15, 6)] {
        let annotated = |card: CardId| from_value::<CardId>(json!([card.0, serial, mark])).unwrap();
        let reference = Some(annotated(dragon));
        assert!(DeckRules::validate_reference(avatar, reference).is_err());
        assert!(DeckRules::validate_reference(annotated(avatar), Some(dragon)).is_err());

        let mut bad = setup.clone();
        bad.references[1] = reference;
        assert!(matches!(
            bad.validate(),
            Err(SetupError::InvalidDeck { seat: 1, .. })
        ));
        assert!(Session::for_study(bad).is_err());
        let mut encoded = json!(recording.replay().unwrap());
        encoded["config"]["references"][1] = json!(reference);
        let log: Replay = from_value(encoded).unwrap();
        assert!(matches!(
            log.restore("reference"),
            Err(ReplayError::Setup(SetupError::InvalidDeck { seat: 1, .. }))
        ));
    }
}

#[cfg(feature = "ecs-replay")]
#[test]
fn kairos_replay_regenerates_serials_without_accepting_them_in_deck_lists() {
    use serde_json::{from_value, json};
    use sorcery_engine::ecs::snapshot::capture;

    fn play(game: &mut Session, seat: u8, matches: impl Fn(&Action) -> bool) {
        let viewer = seat.try_into().unwrap();
        let decision = game.decision(viewer).unwrap();
        let index = decision
            .observation()
            .visible_choices
            .iter()
            .position(matches)
            .unwrap();
        game.submit(viewer, &decision, Choice::Visible(index))
            .unwrap();
    }

    // This seed deals both the Map and Kairos. Cast the Map on our second
    // turn and let Kairos record it after the seventh site is played.
    let mut setup = with_dragon(0);
    setup.seed = 300;
    let card = |name| card_by_name(name).unwrap();
    let map = card("Treasure Map [X=B2]");
    let deck = &mut setup.decks[0];
    deck.atlas = [
        "Valley",
        "Spire",
        "Stream",
        "Wasteland",
        "Blessed Village",
        "Blessed Well",
        "Autumn Bloom",
        "Desert Bloom",
    ]
    .map(card)
    .repeat(4);
    deck.spellbook[1] = card("Kairos the Archivist");
    deck.spellbook[2] = map;
    let mut game = Session::recording(setup.clone(), "archive").unwrap();
    for seat in [0, 1] {
        play(&mut game, seat, |a| *a == Action::KeepHand);
    }
    for turn in 1..=7 {
        play(&mut game, 0, |a| matches!(a, Action::AvatarPlaySite { .. }));
        if turn == 2 {
            play(&mut game, 0, |a| matches!(a, Action::CastArtifact { .. }));
        }
        if turn < 7 {
            play(&mut game, 0, |a| *a == Action::EndTurn);
            play(&mut game, 1, |a| {
                matches!(
                    a,
                    Action::DrawChoice {
                        deck: DeckChoice::Spellbook
                    }
                )
            });
            play(&mut game, 1, |a| *a == Action::EndTurn);
            play(&mut game, 0, |a| {
                matches!(
                    a,
                    Action::DrawChoice {
                        deck: DeckChoice::Atlas
                    }
                )
            });
        }
    }
    let hand = &game.state().players[0].hand;
    let slot = hand
        .iter()
        .position(|&c| c == card("Kairos the Archivist"))
        .unwrap() as u8;
    play(
        &mut game,
        0,
        |a| matches!(a, Action::CastMinion { hand_idx, .. } if *hand_idx == slot),
    );
    let tagged = game.state().artifacts[0].card;
    assert_ne!(json!(tagged), json!(map));
    assert_eq!(tagged.registered().to_string(), "Treasure Map [X=B2]");
    let decoded: CardId = from_value(json!(tagged)).unwrap();
    assert_eq!(json!(decoded), json!(tagged));

    let mut encoded = json!(game.replay().unwrap());
    let valid: Replay = from_value(encoded.clone()).unwrap();
    let replayed = valid.restore("archive").unwrap();
    assert_eq!(capture(replayed.state()), capture(game.state()));

    setup.decks[0].spellbook[2] = decoded;
    assert_eq!(
        setup.validate(),
        Err(SetupError::IllegalDeck {
            seat: 0,
            violations: vec![DeckViolation::RuntimeSerial(DeckZone::Spellbook, decoded)],
        })
    );
    assert!(setup.decks[0].validate_marks().is_err());
    assert!(setup.deal_for_study().is_err());
    encoded["config"]["decks"][0]["spellbook"][2] = json!(tagged);
    let forged: Replay = from_value(encoded).unwrap();
    assert!(matches!(
        forged.restore("archive"),
        Err(ReplayError::Setup(_))
    ));
}
