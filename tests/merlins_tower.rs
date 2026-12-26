use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::card_by_name;
use sorcery_engine::engine::{
    Action, CastSource, CastTarget, DeckSpec, apply_action_with, create_game_in_format,
};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> sorcery_engine::cards::CardId {
    card_by_name(name).unwrap()
}

fn realm(beacons: usize) -> GameState {
    let deck = || DeckSpec {
        avatar: card("Sorcerer"),
        spellbook: vec![card("Foot Soldier"); 10],
        atlas: vec![],
        collection: vec![],
    };
    let mut state = create_game_in_format([deck(), deck()], 1, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for sq in 0..beacons {
        state.sites[sq] = Some(Site::played(card("Beacon"), 0, sq as u8));
    }
    state.sites[5] = Some(Site::played(card("Red Desert"), 0, 5));
    state.sites[10] = Some(Site::played(card("Red Desert"), 0, 10));
    state.sites[19] = Some(Site::played(card("Stream"), 1, 19));
    for (owner, sq) in [(0, 0), (1, 19)] {
        let avatar = state.players[owner].avatar_unit_id;
        let idx = state.unit_index(avatar).unwrap();
        state.units[idx].sq = sq;
    }
    state
}

#[test]
fn merlins_tower_checks_three_air_grants_spellcaster_and_discounts_its_next_magic_only() {
    let reg = StaticScriptRegistry::build();
    // 2 Beacons + Merlin's Tower = 3 Air at Genesis (plus 1 Fire from Red Desert = 4 mana total).
    let mut state = realm(2);
    state.players[0].hand = vec![
        card("Merlin's Tower"),
        card("Attack by Night"),
        card("Minor Explosion"),
        card("Black Mass"),
        card("Attack by Night"),
    ];

    apply_action_with::<false, _>(
        &mut state,
        0,
        Action::AvatarPlaySite { hand_idx: 0, sq: 6 },
        &reg,
        &mut vec![],
    )
    .unwrap();

    // Another caster (P0's Avatar) casting Attack by Night (cost 3) pays 3 mana and does NOT consume the Tower's discount.
    let avatar_id = state.players[0].avatar_unit_id;
    apply_action_with::<false, _>(
        &mut state,
        0,
        Action::CastSpell {
            source: CastSource::Hand(0),
            caster_id: avatar_id,
            target: CastTarget::Magic {
                target_sq: None,
                target_unit: None,
            },
        },
        &reg,
        &mut vec![],
    )
    .unwrap();
    assert_eq!(state.available_mana(0), 2);

    let minor_idx = state.players[0].hand.iter().position(|&c| c == card("Minor Explosion")).unwrap() as u8;
    // Failed cast from Merlin's Tower (out-of-range Minor Explosion target) must be rejected and keep discount.
    assert!(
        apply_action_with::<false, _>(
            &mut state,
            0,
            Action::CastSiteMagic {
                hand_idx: minor_idx,
                sq: 6,
                region: Region::Surface,
                target_sq: Some(19),
            },
            &reg,
            &mut vec![],
        )
        .is_err()
    );

    // At 2 mana, Merlin's Tower can cast Minor Explosion (cost 3 - 3 floored to 0), keeping 2 mana.
    let offers = expand_actions_with(&state, 0, &reg);
    assert!(
        offers.contains(&Action::CastSiteMagic {
            hand_idx: minor_idx,
            sq: 6,
            region: Region::Surface,
            target_sq: Some(6),
        }),
        "missing CastSiteMagic in offers: {offers:?}"
    );
    apply_action_with::<false, _>(
        &mut state,
        0,
        Action::CastSiteMagic {
            hand_idx: minor_idx,
            sq: 6,
            region: Region::Surface,
            target_sq: Some(6),
        },
        &reg,
        &mut vec![],
    )
    .unwrap();
    assert_eq!(state.available_mana(0), 2);

    // Discount is now consumed: at 2 mana, Attack by Night (cost 3) and Black Mass (cost 4) are rejected.
    assert!(
        !expand_actions_with(&state, 0, &reg).iter().any(|a| matches!(a, Action::CastSiteMagic { .. })),
        "remaining spells cost >= 3, so none may be offered at 1 mana once discount is spent"
    );
    let attack_idx = state.players[0].hand.iter().position(|&c| c == card("Attack by Night")).unwrap() as u8;
    assert!(
        apply_action_with::<false, _>(
            &mut state,
            0,
            Action::CastSiteMagic {
                hand_idx: attack_idx,
                sq: 6,
                region: Region::Surface,
                target_sq: None,
            },
            &reg,
            &mut vec![],
        )
        .is_err()
    );

    // Playing one more Beacon gives 3 mana total: Merlin's Tower still has Spellcaster this turn for Attack by Night (cost 3).
    state.sites[7] = Some(Site::played(card("Beacon"), 0, 7));
    assert!(
        expand_actions_with(&state, 0, &reg).contains(&Action::CastSiteMagic {
            hand_idx: attack_idx,
            sq: 6,
            region: Region::Surface,
            target_sq: None,
        })
    );
    apply_action_with::<false, _>(
        &mut state,
        0,
        Action::CastSiteMagic {
            hand_idx: attack_idx,
            sq: 6,
            region: Region::Surface,
            target_sq: None,
        },
        &reg,
        &mut vec![],
    )
    .unwrap();
    assert_eq!(state.available_mana(0), 0);

    // End P0's turn and P1's turn; on P0's next turn, Merlin's Tower no longer has Spellcaster.
    apply_action_with::<false, _>(&mut state, 0, Action::EndTurn, &reg, &mut vec![]).unwrap();
    apply_action_with::<false, _>(&mut state, 1, Action::DrawChoice { deck: sorcery_engine::engine::DeckChoice::Spellbook }, &reg, &mut vec![]).unwrap();
    apply_action_with::<false, _>(&mut state, 1, Action::EndTurn, &reg, &mut vec![]).unwrap();
    state.players[0].hand.push(card("Minor Explosion"));
    assert!(
        !expand_actions_with(&state, 0, &reg).iter().any(|a| matches!(a, Action::CastSiteMagic { .. })),
        "Spellcaster grant must expire at end of turn"
    );
}

#[test]
fn merlins_tower_without_three_air_does_not_grant_spellcaster() {
    let reg = StaticScriptRegistry::build();
    // 1 Beacon + Merlin's Tower = only 2 Air at Genesis.
    let mut state = realm(1);
    state.players[0].hand = vec![card("Merlin's Tower"), card("Attack by Night")];

    apply_action_with::<false, _>(
        &mut state,
        0,
        Action::AvatarPlaySite { hand_idx: 0, sq: 6 },
        &reg,
        &mut vec![],
    )
    .unwrap();

    assert!(
        !expand_actions_with(&state, 0, &reg).iter().any(|a| matches!(a, Action::CastSiteMagic { .. }))
    );
    assert!(
        apply_action_with::<false, _>(
            &mut state,
            0,
            Action::CastSiteMagic {
                hand_idx: 0,
                sq: 6,
                region: Region::Surface,
                target_sq: None,
            },
            &reg,
            &mut vec![],
        )
        .is_err()
    );
}

#[test]
fn tower_requires_a_location_for_disenchant_before_consuming_its_discount() {
    let reg = StaticScriptRegistry::build();
    let mut state = realm(2);
    state.players[0].hand = vec![card("Merlin's Tower"), card("Disenchant")];
    let apply = |state: &mut GameState, action| {
        apply_action_with::<false, _>(state, 0, action, &reg, &mut vec![])
    };
    apply(&mut state, Action::AvatarPlaySite { hand_idx: 0, sq: 6 }).unwrap();
    let id = state.alloc_id();
    state.auras.push(sorcery_engine::state::Aura {
        id, card: card("Flood"), owner: 1, controller: 1, sq_mask: 1 << 5,
        entered_turn: 3, entered_at: 1, border: None, mesmerism: None,
        animation: None, copied_from: None,
    });
    let cast = |target_sq| Action::CastSiteMagic {
        hand_idx: 0, sq: 6, region: Region::Surface, target_sq,
    };
    let offers = expand_actions_with(&state, 0, &reg);
    let mana = state.available_mana(0);
    for invalid in [None, Some(19), Some(u8::MAX)] {
        assert!(!offers.contains(&cast(invalid)));
        assert!(apply(&mut state, cast(invalid)).is_err());
        assert_eq!(expand_actions_with(&state, 0, &reg), offers);
    }
    assert!(offers.contains(&cast(Some(5))));
    apply(&mut state, cast(Some(5))).unwrap();
    assert_eq!(state.available_mana(0), mana);
    assert!(state.auras.is_empty());
    assert_eq!(state.players[0].cemetery.as_slice(), &[card("Disenchant")]);
    assert_eq!(state.players[1].cemetery.as_slice(), &[card("Flood")]);
}
