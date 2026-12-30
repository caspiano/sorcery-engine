use sorcery_engine::session::Player;
use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::actions::expand_actions_without_hooks;
use sorcery_engine::cards::card_by_name;
use sorcery_engine::engine::{
    Action, CastSource, CastTarget, DeckSpec, MinionCost, apply_action_with, create_game_with_first,
};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{GameState, Phase, Site};

fn harbinger(seed: u32) -> GameState {
    let deck = |avatar: &str| DeckSpec {
        collection: Vec::new(),
        avatar: card_by_name(avatar).unwrap(),
        spellbook: Vec::new(),
        atlas: Vec::new(),
    };
    let mut state = create_game_with_first([deck("Harbinger"), deck("Avatar of Earth")], seed, 0);
    state.phase = Phase::Main;
    state.turn = 3;
    state.players[0]
        .hand
        .extend([card_by_name("Root Spider").unwrap(); 2]);
    for (sq, slot) in state.sites.iter_mut().enumerate() {
        *slot = Some(Site::played(card_by_name("Valley").unwrap(), 0, sq as u8));
    }
    state
}

fn empowered_actions(state: &GameState) -> Vec<Action> {
    expand_actions_without_hooks(state, 0)
        .into_iter()
        .filter(|action| {
            matches!(
                action,
                Action::CastSpell {
                    source: CastSource::Hand(_),
                    target: CastTarget::Minion {
                        cost: MinionCost::MARKED,
                        ..
                    },
                    ..
                }
            )
        })
        .collect()
}

#[cfg(feature = "serde")]
#[test]
fn both_viewers_see_the_three_marked_cast_squares_at_setup() {
    use sorcery_engine::session::Session;
    for owner in [0u8, 1] {
        let decks = [0, 1].map(|seat| DeckSpec {
            avatar: card_by_name(if seat == owner { "Harbinger" } else { "Sorcerer" }).unwrap(),
            spellbook: vec![card_by_name("Bosk Troll").unwrap(); 4],
            atlas: vec![card_by_name("Valley").unwrap(); 4],
            collection: vec![],
        });
        let game = Session::from_study_state(create_game_with_first(decks, 17, 1 - owner));
        let mask = (1u32 << 16) | (1 << 0) | (1 << 8);
        for viewer in [0u8, 1] {
            let view = game.observe(viewer.try_into().unwrap());
            assert_eq!(view.phase, Phase::Mulligan);
            let seats = serde_json::to_value(view.players).unwrap();
            assert_eq!(seats[owner as usize]["marked_cast_squares"], mask);
            assert!(seats[(1 - owner) as usize].get("marked_cast_squares").is_none());
        }
    }
}

#[test]
fn setup_selects_three_reproducible_squares_and_offer_can_be_saved() {
    let state = harbinger(17);
    let actions = empowered_actions(&state);
    assert_eq!(actions.len(), 6);
    assert_eq!(actions, empowered_actions(&harbinger(17)));
    assert_ne!(actions, empowered_actions(&harbinger(18)));
    assert_eq!(
        expand_actions_without_hooks(&state, 0)
            .iter()
            .filter(|a| matches!(a, Action::CastMinion { .. }))
            .count(),
        40
    );
}

#[test]
fn harbinger_cast_discount_is_optional_and_usable_once_per_turn() {
    let mut state = harbinger(19);
    let action = empowered_actions(&state)[0];
    let mana = state.available_mana(0);
    apply_action_with::<false, _>(
        &mut state,
        0,
        action,
        &StaticScriptRegistry::build(),
        &mut Vec::new(),
    )
    .unwrap();
    assert_eq!(state.available_mana(0), mana - 2);
    assert!(empowered_actions(&state).is_empty());
    state.turn += 2;
    assert_eq!(empowered_actions(&state).len(), 6);
}

#[test]
fn harbinger_can_cast_to_an_opponents_marked_site_and_rejects_unmarked_sites() {
    let mut state = harbinger(21);
    let marked = state.harbinger_squares[0];
    let enemy_sq = marked.trailing_zeros() as u8;
    let other_sq = (!marked & ((1 << 20) - 1)).trailing_zeros() as u8;
    state.sites[enemy_sq as usize].as_mut().unwrap().controller = 1;
    assert!(state.pay_mana(0, (state.available_mana(0) - 2) as u8));
    let action = Action::CastSpell {
        source: CastSource::Hand(0),
        caster_id: state.players[0].avatar_unit_id,
        target: CastTarget::Minion {
            dest: Loc {
                sq: enemy_sq,
                region: Region::Surface,
            },
            cost: MinionCost::MARKED,
        },
    };
    let illegal = Action::CastSpell {
        source: CastSource::Hand(0),
        caster_id: state.players[0].avatar_unit_id,
        target: CastTarget::Minion {
            dest: Loc {
                sq: other_sq,
                region: Region::Surface,
            },
            cost: MinionCost::MARKED,
        },
    };
    assert!(expand_actions_without_hooks(&state, 0).contains(&action));
    assert!(!expand_actions_without_hooks(&state, 0).contains(&illegal));
    assert!(
        apply_action_with::<false, _>(
            &mut state,
            0,
            illegal,
            &StaticScriptRegistry::build(),
            &mut Vec::new()
        )
        .is_err()
    );
    assert_eq!(state.available_mana(0), 2);
    apply_action_with::<false, _>(
        &mut state,
        0,
        action,
        &StaticScriptRegistry::build(),
        &mut Vec::new(),
    )
    .unwrap();
    assert_eq!(state.available_mana(0), 0);
    assert!(
        state
            .units
            .iter()
            .any(|unit| unit.card.def().name == "Root Spider" && unit.sq == enemy_sq)
    );
}

#[test]
fn a_regular_cast_at_a_marked_square_keeps_harbinger_available() {
    let mut state = harbinger(22);
    let sq = state.harbinger_squares[0].trailing_zeros() as u8;
    let normal = Action::CastMinion {
        hand_idx: 0,
        sq,
        region: Region::Surface,
    };
    assert!(expand_actions_without_hooks(&state, 0).contains(&normal));
    let starting_mana = state.available_mana(0);
    apply_action_with::<false, _>(
        &mut state,
        0,
        normal,
        &StaticScriptRegistry::build(),
        &mut Vec::new(),
    )
    .unwrap();
    assert_eq!(state.available_mana(0), starting_mana - 3);
    assert_eq!(empowered_actions(&state).len(), 6);
}

#[test]
fn harbinger_discount_applies_to_a_molten_maar_collection_cast() {
    let mut state = harbinger(24);
    let marked = state.harbinger_squares[0] & !(1 << 2);
    let sq = marked.trailing_zeros() as u8;
    state.sites[sq as usize] = None;
    let fire_sq = (0..20)
        .find(|&index| index != sq as usize && index != 2)
        .unwrap();
    state.sites[fire_sq] = Some(Site::played(
        card_by_name("Active Volcano").unwrap(),
        0,
        fire_sq as u8,
    ));
    let hellhounds = card_by_name("Hellhounds").unwrap();
    state.players[0].collection.push(hellhounds);
    state.players[0].hand.clear();
    state.players[0]
        .hand
        .push(card_by_name("Molten Maar").unwrap());
    assert!(state.pay_mana(0, (state.available_mana(0) - 1) as u8));
    let play = Action::AvatarPlaySite { hand_idx: 0, sq };
    apply_action_with::<false, _>(
        &mut state,
        0,
        play,
        &StaticScriptRegistry::build(),
        &mut Vec::new(),
    )
    .unwrap();
    assert_eq!(state.available_mana(0), 2);
    let cast = Action::CastSpell {
        source: CastSource::Collection(hellhounds),
        caster_id: state.players[0].avatar_unit_id,
        target: CastTarget::Minion {
            dest: Loc {
                sq,
                region: Region::Surface,
            },
            cost: MinionCost::MARKED,
        },
    };
    assert!(expand_actions_without_hooks(&state, 0).contains(&cast));
    apply_action_with::<false, _>(
        &mut state,
        0,
        cast,
        &StaticScriptRegistry::build(),
        &mut Vec::new(),
    )
    .unwrap();
    assert_eq!(state.available_mana(0), 0);
    assert!(
        state
            .units
            .iter()
            .any(|unit| unit.card == hellhounds && unit.sq == sq)
    );
}

#[test]
fn harbinger_combines_with_a_cemetery_cast() {
    let mut state = harbinger(25);
    let marked = state.harbinger_squares[0];
    let sq = marked.trailing_zeros() as u8;
    state.sites[sq as usize].as_mut().unwrap().controller = 1;
    let air_sq = (0..20).find(|&index| index != sq as usize).unwrap();
    state.sites[air_sq] = Some(Site::played(
        card_by_name("Spire").unwrap(),
        0,
        air_sq as u8,
    ));
    let specter = card_by_name("Recurring Specter").unwrap();
    state.players[0].cemetery.push(specter);
    assert!(state.pay_mana(0, (state.available_mana(0) - 1) as u8));
    let cast = Action::CastSpell {
        source: CastSource::Cemetery(0),
        caster_id: state.players[0].avatar_unit_id,
        target: CastTarget::Minion {
            dest: Loc {
                sq,
                region: Region::Surface,
            },
            cost: MinionCost::MARKED,
        },
    };
    assert!(expand_actions_without_hooks(&state, 0).contains(&cast));
    apply_action_with::<false, _>(
        &mut state,
        0,
        cast,
        &StaticScriptRegistry::build(),
        &mut Vec::new(),
    )
    .unwrap();
    assert_eq!(state.available_mana(0), 0);
    assert!(state.players[0].cemetery.is_empty());
    assert!(
        state
            .units
            .iter()
            .any(|unit| unit.card == specter && unit.sq == sq)
    );
}

#[test]
fn harbinger_collection_cast_can_save_the_discount() {
    let mut state = harbinger(26);
    let sq = (state.harbinger_squares[0] & !(1 << 2)).trailing_zeros() as u8;
    state.sites[sq as usize] = None;
    let fire_sq = (0..20)
        .find(|&index| index != sq as usize && index != 2)
        .unwrap();
    state.sites[fire_sq] = Some(Site::played(
        card_by_name("Active Volcano").unwrap(),
        0,
        fire_sq as u8,
    ));
    let card = card_by_name("Hellhounds").unwrap();
    state.players[0].collection.push(card);
    state.players[0].hand.clear();
    state.players[0]
        .hand
        .push(card_by_name("Molten Maar").unwrap());
    apply_action_with::<false, _>(
        &mut state,
        0,
        Action::AvatarPlaySite { hand_idx: 0, sq },
        &StaticScriptRegistry::build(),
        &mut Vec::new(),
    )
    .unwrap();
    let caster_id = state.players[0].avatar_unit_id;
    let normal = Action::CastSpell {
        source: CastSource::Collection(card),
        caster_id,
        target: CastTarget::minion(Loc {
            sq,
            region: Region::Surface,
        }),
    };
    let discounted = Action::CastSpell {
        source: CastSource::Collection(card),
        caster_id,
        target: CastTarget::Minion {
            dest: Loc {
                sq,
                region: Region::Surface,
            },
            cost: MinionCost::MARKED,
        },
    };
    let choices = expand_actions_without_hooks(&state, 0);
    assert!(choices.contains(&normal));
    assert!(choices.contains(&discounted));
    let registry = StaticScriptRegistry::build();
    let observe = |player: u8| {
        sorcery_engine::ecs::observation::observe_for_policy(&state, player.try_into().unwrap(), &registry)
    };
    assert_eq!(observe(0).visible_choices, choices);
    assert!(observe(1).visible_choices.is_empty());
    let prior = state.clone();
    for (dest, cost) in [
        (
            Loc {
                sq: (sq + 1) % 20,
                region: Region::Surface,
            },
            MinionCost::NORMAL,
        ),
        (
            Loc {
                sq,
                region: Region::Surface,
            },
            MinionCost {
                alternate: true,
                use_mark: true,
            },
        ),
    ] {
        let forged = Action::CastSpell {
            source: CastSource::Collection(card),
            caster_id,
            target: CastTarget::Minion { dest, cost },
        };
        assert!(!choices.contains(&forged));
        assert!(state.apply(Player::P0, forged).is_err());
        assert_eq!(state.available_mana(0), prior.available_mana(0));
        assert_eq!(state.players[0].collection, prior.players[0].collection);
        assert_eq!(expand_actions_without_hooks(&state, 0), choices);
    }
    let mana = state.available_mana(0);
    apply_action_with::<false, _>(
        &mut state,
        0,
        normal,
        &StaticScriptRegistry::build(),
        &mut Vec::new(),
    )
    .unwrap();
    assert_eq!(state.available_mana(0), mana - 3);
    state.players[0]
        .hand
        .push(card_by_name("Root Spider").unwrap());
    assert_eq!(empowered_actions(&state).len(), 6);
}

#[test]
fn suppression_rejects_an_old_marked_offer_without_consuming_it() {
    let mut state = harbinger(19);
    let action = empowered_actions(&state)[0];
    let mana = state.available_mana(0);
    let i = state.unit_index(state.players[0].avatar_unit_id).unwrap();
    state.units[i].silenced = true;
    assert!(empowered_actions(&state).is_empty());
    assert!(
        apply_action_with::<false, _>(
            &mut state,
            0,
            action,
            &StaticScriptRegistry::build(),
            &mut Vec::new()
        )
        .is_err()
    );
    assert_eq!(state.available_mana(0), mana);
    state.units[i].silenced = false;
    assert!(empowered_actions(&state).contains(&action));
}

#[test]
fn a_marked_hand_cast_does_not_alias_a_lower_slot() {
    let mut state = harbinger(22);
    state.players[0].hand = vec![card_by_name("Valley").unwrap(); 256];
    state.players[0]
        .hand
        .push(card_by_name("Root Spider").unwrap());
    let sq = state.harbinger_squares[0].trailing_zeros() as u8;
    let cast = Action::CastSpell {
        source: CastSource::Hand(256),
        caster_id: state.players[0].avatar_unit_id,
        target: CastTarget::Minion {
            dest: Loc {
                sq,
                region: Region::Surface,
            },
            cost: MinionCost::MARKED,
        },
    };
    assert!(empowered_actions(&state).contains(&cast));
    let mana = state.available_mana(0);
    state.apply(Player::P0, cast).unwrap();
    assert_eq!(state.available_mana(0), mana - 2);
    assert_eq!(
        state.players[0].hand,
        vec![card_by_name("Valley").unwrap(); 256]
    );
    state.players[0].hand.push(card_by_name("Root Spider").unwrap());
    assert!(empowered_actions(&state).is_empty());
}
