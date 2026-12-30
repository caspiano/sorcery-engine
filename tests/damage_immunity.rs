use sorcery_engine::session::Player;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{deal_damage_from, summon_token_at};
use sorcery_engine::engine::{
    Action, DamagePrevention, DeckSpec, apply_action_with, create_game_in_format,
    strike_unit,
};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{GameFormat, GameState, Phase, Site, Unit};
use sorcery_engine::StaticScriptRegistry;

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap()
}

fn realm() -> GameState {
    let decks = std::array::from_fn(|_| DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    });
    let mut state =
        create_game_in_format(decks, 3, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 3;
    for (sq, slot) in state.sites.iter_mut().enumerate() {
        let site = match sq {
            0 | 1 => "Wasteland",
            2 => "Spire",
            4 => "Pond",
            _ => "Valley",
        };
        *slot = Some(Site::played(card(site), 0, sq as u8));
    }
    state
}

fn unit(state: &GameState, id: u16) -> &Unit {
    &state.units[state.unit_index(id).unwrap()]
}

fn set_ward(state: &mut GameState, id: u16) {
    let slot = state.unit_index(id).unwrap();
    state.units[slot].ward = true;
}

#[track_caller]
fn apply(state: &mut GameState, registry: &StaticScriptRegistry, action: Action) {
    assert!(
        expand_actions_with(state, 0, registry).contains(&action),
        "missing {action:?}"
    );
    apply_action_with::<false, _>(state, 0, action, registry, &mut Vec::new()).unwrap();
}

#[test]
fn salamander_protects_from_fire_magic_while_ignis_also_protects_from_fire_strikes() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let salamander =
        summon_token_at(&mut state, "Lava Salamander", 1, 7, Region::Surface).unwrap();
    let ignis = summon_token_at(&mut state, "Ignis Rex", 1, 7, Region::Surface).unwrap();
    for id in [salamander, ignis] {
        set_ward(&mut state, id);
    }
    let caster_id = state.players[0].avatar_unit_id;
    state.players[0].hand.push(card("Minor Explosion"));
    apply(
        &mut state,
        &registry,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: Some(7),
            target_unit: None,
        },
    );
    for id in [salamander, ignis] {
        for effect in [DamagePrevention::Ward, DamagePrevention::Immunity] {
            let reply = Action::ChooseDamagePrevention {
                unit_id: id,
                effect,
            };
            assert!(expand_actions_with(&state, 1, &registry).contains(&reply));
            let mut branch = state.clone();
            apply_action_with::<false, _>(&mut branch, 1, reply, &registry, &mut vec![])
                .unwrap();
            assert_eq!(unit(&branch, id).ward, effect == DamagePrevention::Immunity);
            assert_eq!(unit(&branch, id).damage, 0);
        }
        apply_action_with::<false, _>(
            &mut state,
            1,
            Action::ChooseDamagePrevention {
                unit_id: id,
                effect: DamagePrevention::Immunity,
            },
            &registry,
            &mut vec![],
        )
        .unwrap();
        assert!(unit(&state, id).ward);
        assert_eq!(unit(&state, id).damage, 0);
    }

    let striker =
        summon_token_at(&mut state, "Blacksmith Family", 0, 7, Region::Surface).unwrap();
    strike_unit(&mut state, striker, salamander);
    strike_unit(&mut state, striker, ignis);
    state.apply(Player::P1, Action::ChooseDamagePrevention {
        unit_id: ignis,
        effect: DamagePrevention::Immunity,
    }).unwrap();
    assert!(!unit(&state, salamander).ward);
    assert!(unit(&state, ignis).ward);
    deal_damage_from(&mut state, card("Zap!"), [(ignis, 1)]);
    assert!(!unit(&state, ignis).ward);
}

#[test]
fn excalibur_counts_each_bearer_element_and_protects_only_with_all_four() {
    let registry = StaticScriptRegistry::build();
    for (name, bonus) in [
        ("Castle Servants", 1),
        ("Common Cottagers", 1),
        ("Blacksmith Family", 1),
        ("Fisherman's Family", 1),
        ("Sir Pelleas", 2),
        ("King Arthur", 4),
        ("Azuridge Caravan", 4),
    ] {
        let mut state = realm();
        let bearer = summon_token_at(&mut state, name, 0, 7, Region::Surface).unwrap();
        let base = state.unit_attack(unit(&state, bearer));
        let base_defence = state.unit_defence(unit(&state, bearer));
        if name == "Azuridge Caravan" {
            // All minion types include Evil types. Redemption makes this a legal Ward.
            summon_token_at(&mut state, "Saint of Redemption", 0, 1, Region::Surface).unwrap();
        }
        state.players[0].hand.push(card("Excalibur"));
        apply(
            &mut state,
            &registry,
            Action::CastCarriedArtifact {
                hand_idx: 0,
                unit_id: bearer,
            },
        );
        assert_eq!(state.unit_attack(unit(&state, bearer)), base + bonus);
        assert_eq!(
            state.unit_defence(unit(&state, bearer)),
            base_defence + bonus
        );
        set_ward(&mut state, bearer);
        deal_damage_from(&mut state, card("Zap!"), [(bearer, 1)]);
        if bonus == 4 {
            apply(&mut state, &registry, Action::ChooseDamagePrevention {
                unit_id: bearer,
                effect: DamagePrevention::Immunity,
            });
        }
        assert_eq!(unit(&state, bearer).ward, bonus == 4);
        assert_eq!(unit(&state, bearer).damage, 0);
        if bonus == 4 {
            state.players[0].hand.push(card("Minor Explosion"));
            let caster_id = state.players[0].avatar_unit_id;
            apply(
                &mut state,
                &registry,
                Action::CastMagic {
                    hand_idx: 0,
                    caster_id,
                    target_sq: Some(7),
                    target_unit: None,
                },
            );
            let selected = Action::ChooseDamagePrevention {
                unit_id: bearer,
                effect: DamagePrevention::Immunity,
            };
            assert!(expand_actions_with(&state, 0, &registry).contains(
                &Action::ChooseDamagePrevention {
                    unit_id: bearer,
                    effect: DamagePrevention::Ward,
                },
            ));
            apply(&mut state, &registry, selected);
            assert!(unit(&state, bearer).ward);
            assert_eq!(unit(&state, bearer).damage, 0);
        }

        if name == "Azuridge Caravan" {
            let mut silenced = state.clone();
            let slot = silenced.unit_index(bearer).unwrap();
            silenced.units[slot].silenced = true;
            assert_eq!(silenced.unit_attack(unit(&silenced, bearer)), base + 1);
            deal_damage_from(&mut silenced, card("Zap!"), [(bearer, 1)]);
            assert!(!unit(&silenced, bearer).ward);
        }
        state.players[0].hand.push(card("Acid Rain"));
        apply(
            &mut state,
            &registry,
            Action::CastAura {
                hand_idx: 0,
                anchor_sq: 6,
            },
        );
        assert_eq!(state.unit_attack(unit(&state, bearer)), base);
        set_ward(&mut state, bearer);
        deal_damage_from(&mut state, card("Zap!"), [(bearer, 1)]);
        assert!(!unit(&state, bearer).ward);
    }
}

#[test]
fn worrywart_prevents_magic_damage_across_controllers_without_blocking_targets() {
    use sorcery_engine::grid::Loc;
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let turtles = summon_token_at(&mut state, "Tufted Turtles", 1, 8, Region::Surface).unwrap();
    let warded = summon_token_at(&mut state, "Field Laborers", 0, 8, Region::Surface).unwrap();
    let below = summon_token_at(&mut state, "Barrow Wight", 0, 8, Region::Underground).unwrap();
    set_ward(&mut state, warded);
    state.players[0].hand.push(card("Tragedy Worrywart"));
    apply(
        &mut state,
        &registry,
        Action::CastMinion {
            hand_idx: 0,
            sq: 7,
            region: Region::Surface,
        },
    );
    let worrywart = state
        .units
        .iter()
        .find(|unit| unit.card == card("Tragedy Worrywart"))
        .unwrap()
        .id;
    let caster_id = state.players[0].avatar_unit_id;
    let zap = |target| Action::CastMagic {
        hand_idx: 0,
        caster_id,
        target_sq: Some(8),
        target_unit: Some(target),
    };

    for target in [warded, turtles] {
        state.players[0].hand.push(card("Zap!"));
        apply(&mut state, &registry, zap(target));
        if target == warded {
            apply(
                &mut state,
                &registry,
                Action::ChooseDamagePrevention {
                    unit_id: warded,
                    effect: DamagePrevention::Immunity,
                },
            );
        }
        assert_eq!(unit(&state, target).damage, 0);
    }
    assert!(unit(&state, warded).ward);
    assert_eq!(
        state.players[0]
            .cemetery
            .iter()
            .filter(|&&spell| spell == card("Zap!"))
            .count(),
        2
    );

    deal_damage_from(&mut state, card("Zap!"), [(worrywart, 1), (below, 1)]);
    assert_eq!(unit(&state, worrywart).damage, 0);
    assert_eq!(unit(&state, below).damage, 1);
    let striker = summon_token_at(&mut state, "Foot Soldier", 1, 8, Region::Surface).unwrap();
    strike_unit(&mut state, striker, warded);
    assert!(!unit(&state, warded).ward);

    let slot = state.unit_index(worrywart).unwrap();
    let mut disabled = state.clone();
    disabled.units[slot].disabled = true;
    deal_damage_from(&mut disabled, card("Zap!"), [(warded, 1)]);
    assert_eq!(unit(&disabled, warded).damage, 1);
    state.units[slot].entered_turn = 1;
    apply(
        &mut state,
        &registry,
        Action::MoveUnit {
            unit_id: worrywart,
            dest: Loc {
                sq: 6,
                region: Region::Surface,
            },
        },
    );
    for expected_damage in [0, 1] {
        state.players[0].hand.push(card("Zap!"));
        apply(&mut state, &registry, zap(turtles));
        assert_eq!(unit(&state, turtles).damage, expected_damage);
    }
}

#[test]
fn worrywarts_immunity_and_ward_apply_in_their_controllers_turn_order() {
    let registry = StaticScriptRegistry::build();
    for player in [0, 1] {
        let mut state = realm();
        let warded =
            summon_token_at(&mut state, "Field Laborers", player, 7, Region::Surface).unwrap();
        summon_token_at(
            &mut state,
            "Tragedy Worrywart",
            1 - player,
            8,
            Region::Surface,
        )
        .unwrap();
        set_ward(&mut state, warded);
        state.players[0].hand.push(card("Minor Explosion"));
        let caster_id = state.players[0].avatar_unit_id;
        apply(
            &mut state,
            &registry,
            Action::CastMagic {
                hand_idx: 0,
                caster_id,
                target_sq: Some(7),
                target_unit: None,
            },
        );
        assert!(!state.has_pending_response());
        assert_eq!(unit(&state, warded).damage, 0);
        assert_eq!(unit(&state, warded).ward, player == 1);
    }
}

#[test]
fn sir_priamus_preserves_positive_damage_to_nearby_allies_without_lethal() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let caster_id = state.players[0].avatar_unit_id;
    let knight = summon_token_at(&mut state, "Sir Priamus", 1, 1, Region::Surface).unwrap();
    let ally = summon_token_at(&mut state, "Bosk Troll", 1, 6, Region::Surface).unwrap();
    let enemy = summon_token_at(&mut state, "Bosk Troll", 0, 6, Region::Surface).unwrap();
    state.players[0].hand.push(card("Poison Nova"));
    let cast = Action::CastMagic {
        hand_idx: 0,
        caster_id,
        target_sq: None,
        target_unit: None,
    };
    let mut silenced = state.clone();
    let knight_slot = silenced.unit_index(knight).unwrap();
    silenced.units[knight_slot].silenced = true;
    apply(&mut silenced, &registry, cast);
    assert!(silenced.unit_index(knight).is_none());
    assert!(silenced.unit_index(ally).is_none());

    apply(&mut state, &registry, cast);
    assert_eq!(unit(&state, knight).damage, 1);
    assert_eq!(unit(&state, ally).damage, 1);
    assert!(state.unit_index(enemy).is_none());
}

#[test]
fn drums_of_doom_make_magic_damage_lethal_at_the_recipient() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let caster_id = state.players[0].avatar_unit_id;
    state.players[0].hand.push(card("Drums of Doom"));
    apply(
        &mut state,
        &registry,
        Action::CastArtifact {
            hand_idx: 0,
            sq: 17,
            region: Region::Surface,
        },
    );
    let near = summon_token_at(&mut state, "Bosk Troll", 1, 13, Region::Surface).unwrap();
    let far = summon_token_at(&mut state, "Bosk Troll", 1, 7, Region::Surface).unwrap();
    let under = summon_token_at(&mut state, "Cave Trolls", 1, 17, Region::Underground).unwrap();
    set_ward(&mut state, near);
    deal_damage_from(&mut state, card("Zap!"), [(near, 1), (far, 1), (under, 1)]);
    assert!(!unit(&state, near).ward);
    assert_eq!(unit(&state, near).damage, 0);
    assert_eq!(unit(&state, far).damage, 1);
    assert_eq!(unit(&state, under).damage, 1);

    state.players[0].hand.push(card("Zap!"));
    let cast = Action::CastMagic {
        hand_idx: 0,
        caster_id,
        target_sq: Some(13),
        target_unit: Some(near),
    };
    apply(&mut state, &registry, cast);
    assert!(state.unit_index(near).is_none());
}

#[test]
fn phoenix_replaces_area_fire_damage_before_magic_immunity() {
    let registry = StaticScriptRegistry::build();
    let mut state = realm();
    let phoenix =
        summon_token_at(&mut state, "Askelon Phoenix", 0, 7, Region::Surface).unwrap();
    let caster = state.players[0].avatar_unit_id;
    state.players[0]
        .hand
        .extend([card("Amulet of Niniane"), card("Minor Explosion")]);
    apply(
        &mut state,
        &registry,
        Action::CastCarriedArtifact {
            hand_idx: 0,
            unit_id: phoenix,
        },
    );
    set_ward(&mut state, phoenix);
    let initial = state.unit_attack(unit(&state, phoenix));
    apply(
        &mut state,
        &registry,
        Action::CastMagic {
            hand_idx: 0,
            caster_id: caster,
            target_sq: Some(7),
            target_unit: None,
        },
    );
    let phoenix = unit(&state, phoenix);
    assert_eq!(state.unit_attack(phoenix), initial + 1);
    assert_eq!(phoenix.damage, 0);
    assert!(phoenix.ward);
}
