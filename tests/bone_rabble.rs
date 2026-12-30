use sorcery_engine::session::Player;
use sorcery_engine::engine::Placement;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{deal_damage_to_unit_id, summon_token_at};
use sorcery_engine::engine::{
    Action, DeckSpec, apply_action_with, check_state_based_with, create_game_in_format,
};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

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
    let mut state = create_game_in_format([deck(), deck()], 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for sq in [0u8, 5, 19] {
        state.sites[sq as usize] = Some(Site::played(card("Stream"), if sq == 19 { 1 } else { 0 }, sq));
    }
    for (owner, sq) in [(0, 0), (1, 19)] {
        let avatar = state.players[owner].avatar_unit_id;
        let idx = state.unit_index(avatar).unwrap();
        state.units[idx].sq = sq;
    }
    state
}

#[test]
fn bone_rabble_offers_summon_on_played_earth_site_supports_two_copies_and_decline() {
    let mut state = realm();
    let reg = StaticScriptRegistry::build();
    state.players[0].hand = vec![card("Valley")];
    state.players[0].cemetery = vec![card("Bone Rabble"), card("Bone Rabble")].into();

    apply_action_with::<false, _>(
        &mut state,
        0,
        Action::AvatarPlaySite { hand_idx: 0, sq: 1 },
        &reg,
        &mut Vec::new(),
    )
    .unwrap();

    // First copy offered; opponent cannot act and illegal index is rejected without mutation.
    assert!(expand_actions_with(&state, 1, &reg).is_empty());
    let offers1 = expand_actions_with(&state, 0, &reg);
    let viewer = 0u8.try_into().unwrap();
    let view = sorcery_engine::ecs::observation::observe_for_policy(&state, viewer, &reg);
    assert_eq!(view.visible_choices, offers1);
    assert_eq!(view.choice_purpose, Some(sorcery_engine::engine::ChoicePurpose::ReturnFromCemetery { sq: 1 }));
    let recorded = sorcery_engine::ecs::observation::observe(&state, viewer, &reg);
    assert!(recorded.visible_choices.is_empty());
    assert_eq!(recorded.choice_purpose, None);
    let wrong_pile = Action::ChoosePlacement { placement: Some(Placement::Hand { hand_idx: 0, sq: 1 }) };
    assert!(apply_action_with::<false, _>(&mut state, 0, wrong_pile, &reg, &mut vec![]).is_err());
    assert_eq!(expand_actions_with(&state, 0, &reg), offers1);
    let summon_first = offers1
        .iter()
        .find(|a| matches!(a, Action::ChoosePlacement { placement: Some(Placement::Cemetery { index: _, region: Region::Surface }) }))
        .cloned()
        .expect("expected Bone Rabble summon offer for first copy");
    assert!(offers1.contains(&Action::ChoosePlacement { placement: None }));
    assert!(
        apply_action_with::<false, _>(
            &mut state,
            1,
            Action::ChoosePlacement { placement: None },
            &reg,
            &mut Vec::new(),
        )
        .is_err()
    );
    assert!(
        apply_action_with::<false, _>(
            &mut state,
            0,
            Action::ChoosePlacement { placement: Some(Placement::Cemetery { index: 99, region: Region::Surface }) },
            &reg,
            &mut Vec::new(),
        )
        .is_err()
    );

    // Accept first copy, then decline second copy.
    apply_action_with::<false, _>(&mut state, 0, summon_first, &reg, &mut Vec::new()).unwrap();
    let offers2 = expand_actions_with(&state, 0, &reg);
    assert!(
        offers2
            .iter()
            .any(|a| matches!(a, Action::ChoosePlacement { placement: Some(Placement::Cemetery { index: _, region: Region::Surface }) })),
        "expected second Bone Rabble offer"
    );
    apply_action_with::<false, _>(
        &mut state,
        0,
        Action::ChoosePlacement { placement: None },
        &reg,
        &mut Vec::new(),
    )
    .unwrap();

    assert!(!state.has_pending_response());
    let rabbles: Vec<_> = state
        .units
        .iter()
        .filter(|u| u.card == card("Bone Rabble") && u.controller == 0 && u.sq == 1 && u.region == Region::Surface)
        .collect();
    assert_eq!(rabbles.len(), 1);
    assert_eq!(state.players[0].cemetery.as_slice(), &[card("Bone Rabble")]);
}

#[test]
fn bone_rabble_ignores_non_earth_sites_and_opponent_plays() {
    let reg = StaticScriptRegistry::build();

    // Non-earth site played by controller does not trigger Bone Rabble.
    let mut non_earth = realm();
    non_earth.players[0].hand = vec![card("Stream")];
    non_earth.players[0].cemetery = vec![card("Bone Rabble")].into();
    apply_action_with::<false, _>(
        &mut non_earth,
        0,
        Action::AvatarPlaySite { hand_idx: 0, sq: 1 },
        &reg,
        &mut Vec::new(),
    )
    .unwrap();
    assert!(!non_earth.has_pending_response());
    assert_eq!(non_earth.players[0].cemetery.as_slice(), &[card("Bone Rabble")]);

    // Opponent playing an earth site does not trigger controller's Bone Rabble.
    let mut opp = realm();
    opp.active_player = 1;
    opp.players[1].hand = vec![card("Valley")];
    opp.players[0].cemetery = vec![card("Bone Rabble")].into();
    apply_action_with::<false, _>(
        &mut opp,
        1,
        Action::AvatarPlaySite { hand_idx: 0, sq: 18 },
        &reg,
        &mut Vec::new(),
    )
    .unwrap();
    assert!(!opp.has_pending_response());
    assert_eq!(opp.players[0].cemetery.as_slice(), &[card("Bone Rabble")]);
}

#[test]
fn golem_plays_the_selected_site_and_resumes_after_optional_cemetery_summons() {
    let reg = StaticScriptRegistry::build();
    for (top, earth) in [("Valley", true), ("Stream", false)] {
        let mut s = realm();
        s.players[0].atlas.push(card(top));
        s.players[0].cemetery.push(card("Bone Rabble"));
        let golem = summon_token_at(&mut s, "Clay Golem", 0, 5, Region::Surface).unwrap();
        deal_damage_to_unit_id(&mut s, golem, 10);
        check_state_based_with::<false, _>(&mut s, &reg, &mut Vec::new());
        let play = Action::ChooseSquare { sq: Some(6) };
        assert!(expand_actions_with(&s, 0, &reg).contains(&play));
        apply_action_with::<false, _>(&mut s, 0, play, &reg, &mut Vec::new()).unwrap();
        assert_eq!(s.sites[6].unwrap().card, card(top));
        let summon = Action::ChoosePlacement {
            placement: Some(Placement::Cemetery { index: 0, region: Region::Surface }),
        };
        let offers = expand_actions_with(&s, 0, &reg);
        assert_eq!(offers.contains(&summon), earth, "{top} {offers:?}");
        if earth {
            assert!(offers.contains(&Action::ChoosePlacement { placement: None }));
            apply_action_with::<false, _>(&mut s, 0, summon, &reg, &mut Vec::new()).unwrap();
        }
        assert!(!s.has_pending_response());
        assert!(s.unit_index(golem).is_none());
        assert_eq!(s.players[0].cemetery.contains(&card("Bone Rabble")), !earth);
        assert_eq!(s.units.iter().any(|u| u.card == card("Bone Rabble") && u.sq == 6), earth);
    }
}

#[test]
fn forgotten_tomb_accepts_its_offers_after_bone_rabble() {
    for copies in 1..=2 {
        let mut state = realm();
        state.players[0].hand = vec![card("Forgotten Tomb")];
        state.players[0].cemetery = vec![card("Bone Rabble"); copies].into();
        state.players[0].spellbook = vec![card("Zap!"), card("Polar Bears")].into();
        state.apply(Player::P0, Action::AvatarPlaySite { hand_idx: 0, sq: 1 }).unwrap();
        let summon = Action::ChoosePlacement { placement: Some(Placement::Cemetery { index: 0, region: Region::Surface }) };
        state.apply(Player::P0, summon).unwrap();
        let choices = state.actions(Player::P0);
        assert_eq!(choices, [
            Action::ChooseFoundCard {
                card: Some(sorcery_engine::engine::SearchPick::SpellbookOccurrence {
                    card: card("Polar Bears"), occurrence: 0,
                }),
            },
            Action::ChooseFoundCard { card: None },
        ]);
        assert!(state.apply(Player::P0, summon).is_err());
        assert_eq!(state.actions(Player::P0), choices);
        for choice in choices {
            let mut branch = state.clone();
            branch.apply(Player::P0, choice).unwrap();
            if choice == (Action::ChooseFoundCard { card: None }) {
                let bottom = |name| Action::ChooseCard { card: Some(card(name)) };
                let orders = branch.actions(Player::P0);
                assert_eq!(orders.len(), 2);
                assert!(orders.contains(&bottom("Zap!")) && orders.contains(&bottom("Polar Bears")));
                branch.apply(Player::P0, bottom("Zap!")).unwrap();
                assert_eq!(branch.players[0].spellbook.as_slice(), [card("Polar Bears"), card("Zap!")]);
            }
            if copies == 2 {
                assert!(branch.actions(Player::P0).contains(&summon));
                branch.apply(Player::P0, summon).unwrap();
            }
            assert!(!branch.has_pending_response());
            assert_eq!(branch.units.iter().filter(|u| u.card == card("Bone Rabble")).count(), copies);
        }
    }
}

#[test]
fn earth_site_reoffers_each_copy_from_the_controlled_cemetery() {
    let mut s = realm();
    let rabble = card("Bone Rabble");
    s.sites[18] = Some(Site::played(card("Mismanaged Mortuary"), 1, 18));
    s.players[0].hand.push(card("Valley"));
    s.players[0].cemetery.push(card("Foot Soldier"));
    s.players[1].cemetery.extend([rabble; 2]);
    s.apply(Player::P0, Action::AvatarPlaySite { hand_idx: 0, sq: 1 }).unwrap();
    let take = Action::ChoosePlacement {
        placement: Some(Placement::Cemetery { index: 0, region: Region::Surface }),
    };
    for remaining in [1, 0] {
        assert!(s.actions(Player::P0).contains(&take));
        s.apply(Player::P0, take).unwrap();
        assert_eq!(s.players[1].cemetery.len(), remaining);
    }
    assert_eq!(s.players[0].cemetery.as_slice(), [card("Foot Soldier")]);
    assert_eq!(s.units.iter().filter(|u| u.card == rabble && u.sq == 1 && u.owner == 1 && u.controller == 0).count(), 2);
}

#[test]
fn boneyard_consumes_the_same_swapped_cards_each_player_chose() {
    let mut s = realm();
    s.sites[18] = Some(Site::played(card("Mismanaged Mortuary"), 1, 18));
    s.players[0].hand.push(card("Boneyard"));
    let cards = [card("Foot Soldier"), card("Field Laborers")];
    for (seat, c) in s.players.iter_mut().zip(cards) {
        seat.cemetery.push(c);
    }
    s.apply(Player::P0, Action::AvatarPlaySite { hand_idx: 0, sq: 1 }).unwrap();
    for player in [1, 0] {
        s.apply(Player::try_from(player).unwrap(), Action::ChoosePlacement {
            placement: Some(Placement::Cemetery { index: 0, region: Region::Surface }),
        }).unwrap();
    }
    for (owner, c) in cards.into_iter().enumerate() {
        let u = s.units.iter().find(|u| u.card == c).unwrap();
        assert_eq!((u.owner, u.controller, u.sq), (owner as u8, 1 - owner as u8, 1));
        assert!(s.players[owner].cemetery.is_empty());
    }
}
