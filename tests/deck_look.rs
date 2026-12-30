use sorcery_engine::session::Player;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::ecs::{observation::observe_for_policy};
use sorcery_engine::effects::NoopRegistry;
use sorcery_engine::engine::{
    Action, DeckChoice, DeckSpec, SlotOrder, apply_action_with, create_game_in_format,
};
use sorcery_engine::state::{GameFormat, GameState, KnownDeckEnds, Phase, Site};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm(site: &str, pile: &[CardId], deck: DeckChoice) -> GameState {
    let decks = std::array::from_fn(|_| DeckSpec {
        avatar: card("Sorcerer"),
        spellbook: vec![],
        atlas: vec![],
        collection: vec![],
    });
    let mut state =
        create_game_in_format(decks, 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    state.sites[2] = Some(Site::played(card("Valley"), 0, 2));
    state.players[0].hand.push(card(site));
    match deck {
        DeckChoice::Atlas => state.players[0].atlas.extend_from_slice(pile),
        DeckChoice::Spellbook => state.players[0].spellbook.extend_from_slice(pile),
    }
    state
}

#[track_caller]
fn act(state: &mut GameState, action: Action) {
    assert!(
        expand_actions_with(state, 0, &NoopRegistry).contains(&action),
        "{action:?}"
    );
    apply_action_with::<false, _>(state, 0, action, &NoopRegistry, &mut vec![]).unwrap();
}

fn play(state: &mut GameState) {
    act(state, Action::AvatarPlaySite { hand_idx: 0, sq: 3 });
}

fn reorder<const N: usize>(slots: [u8; N]) -> Action {
    Action::ChooseDeckOrder { order: SlotOrder::new(&slots).unwrap() }
}

#[test]
fn observatory_privately_reorders_the_next_three_spells() {
    let [a, b, c, d] = ["Zap!", "Bone Spear", "Geyser", "Blink"].map(card);
    let mut state = realm("Observatory", &[d, c, b, a], DeckChoice::Spellbook);
    play(&mut state);
    let active = 0u8.try_into().unwrap();
    let opposing = 1u8.try_into().unwrap();
    let own = observe_for_policy(&state, active, &NoopRegistry);
    let known = own.looked_deck.unwrap();
    assert_eq!(known.source, card("Observatory"));
    assert_eq!(known.deck, DeckChoice::Spellbook);
    assert!(!known.bottom_first);
    assert_eq!(known.cards, [a, b, c]);
    assert_eq!(own.visible_choices.len(), 6);

    let mut alternative = realm("Observatory", &[a, b, c, d], DeckChoice::Spellbook);
    play(&mut alternative);
    let opp = observe_for_policy(&state, opposing, &NoopRegistry);
    assert!(opp.looked_deck.is_none() && opp.visible_choices.is_empty());
    assert_eq!(
        opp,
        observe_for_policy(&alternative, opposing, &NoopRegistry)
    );

    let before = format!("{state:?}");
    assert_eq!(state.pending_choice_source(Player::P0, reorder([0, 1, 2])), Some(card("Observatory")));
    assert!(SlotOrder::new(&[0, 0, 2]).is_none());
    for (player, action) in [(1, reorder([0, 1, 2])), (0, reorder([0, 1]))] {
        assert_eq!(state.pending_choice_source(Player::try_from(player).unwrap(), action), None);
        assert!(
            apply_action_with::<false, _>(
                &mut state,
                player,
                action,
                &NoopRegistry,
                &mut vec![]
            )
            .is_err()
        );
        assert_eq!(format!("{state:?}"), before);
    }
    act(&mut state, reorder([2, 0, 1]));
    assert_eq!(state.players[0].spellbook.as_slice(), [d, b, a, c]);
    assert!(!state.has_pending_response());
    assert!(state.players[0].hand.is_empty());
    let view = observe_for_policy(&state, active, &NoopRegistry);
    assert_eq!(
        view.known_spellbook,
        Some(KnownDeckEnds {
            top: Some(c),
            bottom: None
        })
    );
    assert!(view.looked_deck.is_none());
}

#[test]
fn crossroads_keeps_one_site_and_bottoms_the_rest_in_their_existing_order() {
    let [a, b, c, d, e] = ["Pond", "Valley", "Wasteland", "Stream", "Spire"].map(card);
    let mut state = realm("Crossroads", &[e, d, c, b, a], DeckChoice::Atlas);
    play(&mut state);
    let player = 0u8.try_into().unwrap();
    let own = observe_for_policy(&state, player, &NoopRegistry);
    let looked = own.looked_deck.unwrap();
    assert_eq!(looked.cards, [a, b, c, d]);
    assert_eq!(looked.deck, DeckChoice::Atlas);
    assert_eq!(own.visible_choices.len(), 24);
    assert_eq!(
        own.visible_choices[..4],
        (0..4)
            .map(|slot| Action::ChooseLookedDeckCard { slot })
            .collect::<Vec<_>>()
    );
    act(&mut state, Action::ChooseLookedDeckCard { slot: 1 });
    assert_eq!(state.players[0].atlas.as_slice(), [d, c, a, e, b]);
    assert_eq!(
        observe_for_policy(&state, player, &NoopRegistry).known_atlas,
        Some(KnownDeckEnds {
            top: Some(b),
            bottom: Some(d)
        })
    );
    assert!(!state.has_pending_response());
}

#[test]
fn kelp_cavern_raises_one_of_the_bottom_spells_and_keeps_the_others_in_order() {
    let [a, b, c, d] = ["Zap!", "Bone Spear", "Geyser", "Blink"].map(card);
    let mut state = realm("Kelp Cavern", &[d, c, b, a], DeckChoice::Spellbook);
    play(&mut state);
    let player = 0u8.try_into().unwrap();
    let visible = observe_for_policy(&state, player, &NoopRegistry);
    let looked = visible.looked_deck.unwrap();
    assert!(looked.bottom_first);
    assert_eq!(looked.cards, [d, c, b]);
    act(&mut state, Action::ChooseLookedDeckCard { slot: 1 });
    assert_eq!(state.players[0].spellbook.as_slice(), [d, b, a, c]);
    assert_eq!(
        observe_for_policy(&state, player, &NoopRegistry).known_spellbook,
        Some(KnownDeckEnds {
            top: Some(c),
            bottom: Some(d)
        })
    );
    assert!(!state.has_pending_response());
}

#[test]
fn deck_looks_use_short_piles_without_drawing_or_asking_empty_questions() {
    let [a, b] = ["Zap!", "Bone Spear"].map(card);
    for (site, deck, one) in [
        ("Observatory", DeckChoice::Spellbook, a),
        ("Kelp Cavern", DeckChoice::Spellbook, a),
        ("Crossroads", DeckChoice::Atlas, card("Pond")),
    ] {
        for pile in [&[][..], &[one][..]] {
            let mut state = realm(site, pile, deck);
            play(&mut state);
            assert!(!state.has_pending_response());
            assert!(state.players[0].hand.is_empty());
            assert_eq!(state.phase, Phase::Main);
        }
    }
    let mut two = realm("Observatory", &[b, a], DeckChoice::Spellbook);
    play(&mut two);
    assert_eq!(
        expand_actions_with(&two, 0, &NoopRegistry),
        [reorder([0, 1]), reorder([1, 0])]
    );
    act(&mut two, reorder([1, 0]));
    assert_eq!(two.players[0].spellbook.as_slice(), [a, b]);

    let pond = card("Pond");
    let valley = card("Valley");
    let mut short_atlas = realm("Crossroads", &[pond, valley], DeckChoice::Atlas);
    play(&mut short_atlas);
    act(&mut short_atlas, Action::ChooseLookedDeckCard { slot: 1 });
    assert_eq!(short_atlas.players[0].atlas.as_slice(), [valley, pond]);
}

// Codex §136. A look is private and cards go back in any order unless
// the card specifies one. Both sites move one selected card to the top.
// Every permutation of the inspected pool must be reachable, while cards
// outside the pool keep their positions relative to one another.
#[test]
fn returning_looked_cards_allows_every_private_order_at_both_ends_of_the_deck() {
    let mut missing = Vec::new();
    for (site, deck, cards, width) in [
        (
            "Crossroads",
            DeckChoice::Atlas,
            [
                "Pond",
                "Valley",
                "Wasteland",
                "Spire",
                "Stream",
                "Autumn River",
            ],
            4,
        ),
        (
            "Kelp Cavern",
            DeckChoice::Spellbook,
            ["Zap!", "Blink", "Geyser", "Bone Spear", "Raze", "Browse"],
            3,
        ),
    ] {
        let pile = cards.map(card);
        for len in 2..=pile.len() {
            let count = len.min(width);
            let mut state = realm(site, &pile[..len], deck);
            play(&mut state);
            let owner = 0u8.try_into().unwrap();
            let opponent = 1u8.try_into().unwrap();
            let hidden = observe_for_policy(&state, opponent, &NoopRegistry);
            assert!(hidden.looked_deck.is_none() && hidden.visible_choices.is_empty());
            let own = observe_for_policy(&state, owner, &NoopRegistry);
            let seen = own.looked_deck.unwrap().cards;
            assert_eq!(seen.len(), count);
            let untouched = match deck {
                DeckChoice::Atlas => &pile[..len - count],
                DeckChoice::Spellbook => &pile[count..len],
            };
            let mut outcomes = Vec::new();
            for action in own.visible_choices {
                let mut branch = state.clone();
                assert!(
                    apply_action_with::<false, _>(
                        &mut branch,
                        1,
                        action,
                        &NoopRegistry,
                        &mut vec![]
                    )
                    .is_err()
                );
                act(&mut branch, action);
                assert!(!branch.has_pending_response());
                let after = observe_for_policy(&branch, owner, &NoopRegistry);
                let (result, known) = match deck {
                    DeckChoice::Atlas => (branch.players[0].atlas.as_slice(), after.known_atlas),
                    DeckChoice::Spellbook => (
                        branch.players[0].spellbook.as_slice(),
                        after.known_spellbook,
                    ),
                };
                assert_eq!(result.len(), len);
                assert_eq!(&result[count - 1..len - 1], untouched);
                let returned: Vec<_> = result[len - 1..]
                    .iter()
                    .chain(result[..count - 1].iter().rev())
                    .copied()
                    .collect();
                assert!(seen.iter().all(|id| returned.contains(id)));
                if let Action::ChooseDeckOrder { order } = action {
                    assert!(
                        returned
                            .iter()
                            .zip(order.as_slice())
                            .all(|(id, &slot)| *id == seen[usize::from(slot)])
                    );
                }
                assert_eq!(
                    known,
                    Some(KnownDeckEnds {
                        top: result.last().copied(),
                        bottom: result.first().copied(),
                    })
                );
                assert!(!outcomes.contains(&returned));
                outcomes.push(returned);
            }
            let expected = (1..=count).product::<usize>();
            if outcomes.len() != expected {
                missing.push((site, len, outcomes.len(), expected));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "site, deck length, actual and expected order counts: {missing:?}"
    );
}
