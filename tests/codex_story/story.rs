use sorcery_engine::session::Player;
use super::*;
use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::effects::{HookKind, TraceHit, conjure_artifact_for};
use sorcery_engine::engine::{CardinalDirection, apply_action_with};

fn traced(state: &mut GameState, action: Action) -> Vec<TraceHit> {
    let player = state.action_player();
    assert!(state.actions(Player::try_from(player).unwrap()).contains(&action), "{action:?}");
    let mut trace = vec![];
    apply_action_with::<true, _>(
        state,
        player,
        action,
        &StaticScriptRegistry::build(),
        &mut trace,
    )
    .unwrap();
    trace
}

fn ring(state: &mut GameState) {
    let caster = state.players[0].avatar_unit_id;
    let sq = unit(state, caster).sq;
    conjure_artifact_for(
        state,
        "Ring of Morrigan",
        0,
        sq,
        Region::Surface,
        Some(caster),
    );
}

// Codex, Target. Backstab has two targets. The Ring cannot interrupt
// until both have been declared. Its trigger can remove the second,
// without allowing the caster to substitute another tapped victim.
#[test]
fn backstab_declares_both_targets_before_the_ring_can_kill_one() {
    let mut state = realm();
    ring(&mut state);
    let mover = veteran(&mut state, "Bosk Troll", 0, 7);
    let doomed = veteran(&mut state, "Foot Soldier", 1, 6);
    let spare = veteran(&mut state, "Brown Bears", 1, 8);
    for id in [doomed, spare] {
        unit_mut(&mut state, id).tapped = true;
    }
    cast(&mut state, "Backstab", None, Some(mover));
    assert!(!state.actions(Player::P0).contains(&Action::ChooseTarget {
        target_id: Some(doomed)
    }));
    play(&mut state, Action::ChooseUnit { unit_id: doomed });
    play(
        &mut state,
        Action::ChooseTarget {
            target_id: Some(doomed),
        },
    );
    assert!(state.unit_index(doomed).is_none());
    assert_eq!(unit(&state, mover).sq, 7);
    assert_eq!(unit(&state, spare).damage, 0);
    assert!(!state.has_pending_response());
    assert_eq!(state.players[0].cemetery.as_slice(), [card("Backstab")]);
}

// Vile Imp and Shrike Orchard trigger together. Both can target the
// same horse even though either effect alone would kill it. The second
// choice must be made while both horses are still present.
#[test]
fn simultaneous_targeted_triggers_bind_both_targets_before_either_resolves() {
    for name in ["Vile Imp", "Lava Elemental"] {
        bind_adjacent_damage_and_orchard(name);
    }
}

fn bind_adjacent_damage_and_orchard(name: &str) {
    let mut state = realm();
    site(&mut state, "Shrike Orchard", 0, 7);
    let target = veteran(&mut state, "War Horse", 1, 6);
    let spare = veteran(&mut state, "War Horse", 1, 8);
    state.players[0].hand.push(card(name));
    play(
        &mut state,
        Action::CastMinion {
            hand_idx: 0,
            sq: 7,
            region: Region::Surface,
        },
    );
    let unit_id = state
        .units
        .iter()
        .find(|u| u.card == card(name))
        .unwrap()
        .id;
    let same_horse = Action::ChooseEntity {
        entity_id: Some(target),
    };
    for first in [
        Action::OrderGenesis { unit_id },
        Action::OrderSummonSite {
            unit_id,
            sq: 7,
            granted: false,
        },
    ] {
        let mut branch = state.clone();
        play(&mut branch, first);
        play(&mut branch, same_horse);
        assert!(
            branch.unit_index(target).is_some(),
            "resolved {first:?} before the other declaration"
        );
        play(&mut branch, same_horse);
        assert!(branch.unit_index(target).is_none());
        assert_eq!(unit(&branch, spare).damage, 0);
        assert!(!branch.has_pending_response());
    }
}

// Codex, Ward. The declaration itself cannot consume Ward. When the site
// resolves, an enemy Ward stops its targeted kill.
#[test]
fn shrike_orchard_cannot_kill_a_warded_enemy_beast() {
    let mut state = realm();
    site(&mut state, "Shrike Orchard", 0, 7);
    let beast = veteran(&mut state, "War Horse", 1, 6);
    unit_mut(&mut state, beast).ward = true;
    state.players[0].hand.push(card("Bosk Troll"));
    play(
        &mut state,
        Action::CastMinion {
            hand_idx: 0,
            sq: 7,
            region: Region::Surface,
        },
    );
    assert!(unit(&state, beast).ward);
    play(
        &mut state,
        Action::ChooseEntity {
            entity_id: Some(beast),
        },
    );
    assert!(!unit(&state, beast).ward);
    assert!(!state.has_pending_response());
}

// Shrike Orchard FAQ. The surface and the site's own subsurface region
// are in range. A nearby unit under the other kind of terrain is not.
#[test]
fn orchard_can_target_only_its_own_subsurface_region() {
    for flooded in [false, true] {
        let mut state = realm();
        site(&mut state, "Shrike Orchard", 0, 7);
        if flooded {
            state.flood_site(7, 0);
        }
        site(&mut state, "Valley", 0, 6);
        site(&mut state, "Stream", 0, 8);
        let buried = veteran(&mut state, "Muck Lampreys", 1, 6);
        unit_mut(&mut state, buried).region = Region::Underground;
        let submerged = veteran(&mut state, "Muck Lampreys", 1, 8);
        unit_mut(&mut state, submerged).region = Region::Underwater;
        state.players[0].hand.push(card("Bosk Troll"));
        play(
            &mut state,
            Action::CastMinion {
                hand_idx: 0,
                sq: 7,
                region: Region::Surface,
            },
        );
        let (target, other) = if flooded {
            (submerged, buried)
        } else {
            (buried, submerged)
        };
        let kill = Action::ChooseEntity {
            entity_id: Some(target),
        };
        assert_eq!(state.actions(Player::P0), [kill]);
        play(&mut state, kill);
        assert!(state.unit_index(target).is_none());
        assert!(state.unit_index(other).is_some());
    }
}

// Codex, Split Power. Bower makes both Mortals Beasts. Only the 3/2
// Knight qualifies for a limit of 2, since the 2/4 Knight has power 3.
#[test]
fn orchard_checks_beast_power_after_type_and_stat_changes() {
    let mut state = realm();
    site(&mut state, "Shrike Orchard", 0, 7);
    site(&mut state, "Bower of Bliss", 0, 9);
    let small = veteran(&mut state, "Brother Knight", 1, 6);
    let large = veteran(&mut state, "Sir Priamus", 1, 8);
    state.players[0].hand.push(card("Bosk Troll"));
    play(
        &mut state,
        Action::CastMinion {
            hand_idx: 0,
            sq: 7,
            region: Region::Surface,
        },
    );
    let kill = Action::ChooseEntity {
        entity_id: Some(small),
    };
    assert_eq!(state.actions(Player::P0), [kill]);
    play(&mut state, kill);
    assert!(state.unit_index(small).is_none());
    assert!(state.unit_index(large).is_some());
}

// The trigger already belongs to the Storyline when Sinterfee silences
// its source. Only removing the source would cancel that event.
#[test]
fn silencing_an_orchard_keeps_its_declared_kill_on_the_storyline() {
    let mut state = realm();
    site(&mut state, "Shrike Orchard", 0, 7);
    let beast = veteran(&mut state, "War Horse", 1, 6);
    state.players[0].hand.push(card("Sinterfee"));
    play(
        &mut state,
        Action::CastMinion {
            hand_idx: 0,
            sq: 7,
            region: Region::Surface,
        },
    );
    let source = state
        .units
        .iter()
        .find(|u| u.card == card("Sinterfee"))
        .unwrap()
        .id;
    play(&mut state, Action::OrderGenesis { unit_id: source });
    play(&mut state, Action::ChooseSquare { sq: Some(7) });
    assert!(!state.site_is_silenced(7));
    play(
        &mut state,
        Action::ChooseEntity {
            entity_id: Some(beast),
        },
    );
    assert!(state.site_is_silenced(7));
    assert!(state.unit_index(beast).is_none());
    assert!(!state.has_pending_response());
}

// Codex, Stealth. The enemy's mark covers its carried artifacts, but
// your own hidden ally remains visible. Both Genesis paths agree.
#[test]
fn squirrel_cannot_target_gear_on_an_enemy_with_stealth() {
    for competing in [false, true] {
        let mut state = realm();
        site(
            &mut state,
            if competing {
                "Shrike Orchard"
            } else {
                "Valley"
            },
            0,
            7,
        );
        let beast = competing.then(|| veteran(&mut state, "War Horse", 1, 11));
        let items = [0u8, 1].map(|player| {
            let sq = 6 + player * 2;
            let id = veteran(&mut state, "Foot Soldier", player, sq);
            unit_mut(&mut state, id).stealth = true;
            conjure_artifact_for(
                &mut state,
                "Merlin's Staff",
                player,
                sq,
                Region::Surface,
                Some(id),
            );
            state.artifacts.last().unwrap().id
        });
        state.players[0].hand.push(card("Frisky Red Squirrel"));
        play(
            &mut state,
            Action::CastMinion {
                hand_idx: 0,
                sq: 7,
                region: Region::Surface,
            },
        );
        if competing {
            let unit_id = state
                .units
                .iter()
                .find(|u| u.card == card("Frisky Red Squirrel"))
                .unwrap()
                .id;
            play(&mut state, Action::OrderGenesis { unit_id });
        }
        let [ally, enemy] = items.map(|artifact_id| Action::HideArtifact { artifact_id });
        assert_eq!(state.actions(Player::P0), [ally]);
        assert!(state.apply(Player::P0, enemy).is_err());
        play(&mut state, ally);
        if let Some(id) = beast {
            play(
                &mut state,
                Action::ChooseEntity {
                    entity_id: Some(id),
                },
            );
            assert!(state.unit_index(id).is_none());
        }
        assert_eq!(state.artifacts[0].region, Region::Underground);
        assert!(state.artifacts[1].carried_by.is_some());
        assert!(!state.has_pending_response());
    }
}

// Codex, New Events Interrupt the Storyline. Observe all four kinds of
// spells on both sides of the interrupting Ring of Morrigan trigger.
#[test]
fn a_cast_trigger_sees_the_spell_out_of_hand_before_any_destination_receives_it() {
    for name in [
        "Plumed Pegasus",
        "Sword and Shield",
        "Entangle Terrain",
        "Zap!",
    ] {
        let mut state = realm();
        avatar_mut(&mut state, 0).life = 10;
        ring(&mut state);
        let target = veteran(&mut state, "Brown Bears", 1, 7);
        state.players[0].hand.push(card(name));
        let action = match name {
            "Plumed Pegasus" => Action::CastMinion {
                hand_idx: 0,
                sq: 8,
                region: Region::Surface,
            },
            "Sword and Shield" => Action::CastArtifact {
                hand_idx: 0,
                sq: 8,
                region: Region::Surface,
            },
            "Entangle Terrain" => Action::CastAura {
                hand_idx: 0,
                anchor_sq: 8,
            },
            "Zap!" => Action::CastMagic {
                hand_idx: 0,
                caster_id: state.players[0].avatar_unit_id,
                target_sq: Some(7),
                target_unit: Some(target),
            },
            _ => unreachable!(),
        };
        play(&mut state, action);
        let in_realm = |game: &GameState| {
            game.units.iter().any(|u| u.card == card(name))
                || game.artifacts.iter().any(|a| a.card == card(name))
                || game.auras.iter().any(|a| a.card == card(name))
        };
        assert!(state.players[0].hand.is_empty(), "{name}");
        // The cast is shared by both seats. Only the Ring's controller
        // sees the responses. Neither can play a second main-phase action.
        for seat in [0, 1] {
            let view = super::zones::see(&state, seat);
            assert_eq!(view.pending_casts, [(Player::P0, card(name))]);
            let policy = sorcery_engine::ecs::observation::observe_for_policy(
                &state,
                seat.try_into().unwrap(),
                &StaticScriptRegistry::build(),
            );
            assert_eq!(policy.pending_casts, view.pending_casts);
            assert_eq!(
                policy.visible_choices.contains(&Action::ChooseTarget {
                    target_id: Some(target)
                }),
                seat == 0
            );
            assert!(!policy.visible_choices.contains(&Action::EndTurn));
        }
        assert!(!in_realm(&state), "{name}");
        assert!(state.players[0].cemetery.is_empty());
        assert_eq!(unit(&state, target).damage, 0);
        play(
            &mut state,
            Action::ChooseTarget {
                target_id: Some(target),
            },
        );
        assert_eq!(state.avatar_of(0).unwrap().life, 11, "{name}");
        assert_eq!(
            unit(&state, target).damage,
            if name == "Zap!" { 2 } else { 1 }
        );
        assert_eq!(in_realm(&state), name != "Zap!");
        for seat in [0, 1] {
            assert!(super::zones::see(&state, seat).pending_casts.is_empty());
        }
        assert_eq!(
            state.players[0].cemetery.contains(&card(name)),
            name == "Zap!"
        );
    }
}

// Codex, Teleport. Even a destination in the same row or column has
// no directional step. The only movement event is the destination itself.
#[test]
fn teleport_emits_one_arrival_and_no_steps_in_each_cardinal_direction() {
    let mut state = realm();
    let unit_id = veteran(&mut state, "Bosk Troll", 0, 7);
    cast(&mut state, "Blink", None, None);
    for sq in [1, 2, 3, 6, 7, 8, 11, 12, 13] {
        let mut branch = state.clone();
        let dest = surface(sq);
        let events: Vec<_> = traced(&mut branch, Action::Teleport { unit_id, dest })
            .into_iter()
            .filter_map(|event| match event.hook_kind {
                HookKind::Teleport { mover, .. }
                | HookKind::ForcedStep { mover, .. }
                | HookKind::MovementStep { mover, .. }
                | HookKind::ForcedMove { mover, .. }
                    if mover == unit_id =>
                {
                    Some(event.hook_kind)
                }
                _ => None,
            })
            .collect();
        assert_eq!(unit(&branch, unit_id).sq, sq);
        if sq == 7 {
            assert!(events.is_empty());
        } else {
            assert_eq!(
                events,
                [HookKind::Teleport {
                    mover: unit_id,
                    to: dest
                }]
            );
        }
    }
}

// The draw is still part of Blink. Wind Sylph's push happens only after
// Chains finishes and evaluates "here" using the new locations.
#[test]
fn blink_keeps_its_original_caster_through_an_interrupted_draw() {
    use sorcery_engine::engine::DeckChoice;
    for chains in [true, false] {
        let mut state = realm();
        let caster_id = veteran(&mut state, "Wind Sylph", 0, 8);
        let unit_id = veteran(&mut state, "Bosk Troll", 0, 7);
        if chains {
            veteran(&mut state, "Bosk Troll", 0, 11); // tie for strongest
            conjure_artifact_for(
                &mut state,
                "Chains of Prometheus",
                0,
                2,
                Region::Surface,
                None,
            );
        }
        state.players[0].hand.push(card("Blink"));
        play(
            &mut state,
            Action::CastMagic {
                hand_idx: 0,
                caster_id,
                target_sq: None,
                target_unit: None,
            },
        );
        play(
            &mut state,
            Action::Teleport {
                unit_id,
                dest: surface(8),
            },
        );
        let push = Action::ChooseUnitStep {
            unit_id,
            dest: surface(9),
        };
        assert!(!state.actions(Player::P0).contains(&push));
        play(
            &mut state,
            Action::DrawChoice {
                deck: DeckChoice::Spellbook,
            },
        );
        if chains {
            assert!(!state.actions(Player::P0).contains(&push));
            assert!(state.players[0].cemetery.is_empty());
            play(&mut state, Action::ChooseUnit { unit_id });
            assert!(unit(&state, unit_id).tapped);
        }
        assert_eq!(state.players[0].cemetery.as_slice(), [card("Blink")]);
        play(&mut state, push);
        assert_eq!(unit(&state, unit_id).sq, 9);
        assert!(!state.has_pending_response());
    }
}

// Codex, Splitting Events. A, R and I are consecutive locations in a
// single column. The caster chooses the ally when the spell resolves.
fn grapple_realm() -> (GameState, u16, u16) {
    let mut state = realm();
    let caravan = veteran(&mut state, "Azuridge Caravan", 0, 6);
    site(&mut state, "Summer River", 0, 11);
    let iseult = veteran(&mut state, "Lady Iseult", 1, 16);
    state.players[0].hand.push(card("Grapple Shot"));
    (state, caravan, iseult)
}

#[test]
fn grapple_shot_chooses_the_ally_only_after_cast_triggers() {
    let (mut state, caravan, _) = grapple_realm();
    ring(&mut state);
    let caster_id = state.players[0].avatar_unit_id;
    let offered: Vec<_> = state
        .actions(Player::P0)
        .into_iter()
        .filter(|a| matches!(a, Action::CastMagic { .. }))
        .collect();
    let spell = Action::CastMagic {
        hand_idx: 0,
        caster_id,
        target_sq: None,
        target_unit: None,
    };
    assert_eq!(offered, [spell], "Grapple Shot has no target");
    play(&mut state, spell);
    play(&mut state, Action::ChooseTarget { target_id: None });
    play(&mut state, Action::ChooseUnit { unit_id: caravan });
    assert!(state.actions(Player::P0).contains(&Action::ChooseDirection {
        direction: CardinalDirection::North
    }));
}

#[test]
fn grapple_shot_finishes_the_original_casters_spell_after_a_hit_or_miss() {
    let (mut state, caravan, iseult) = grapple_realm();
    let caster_id = veteran(&mut state, "Wind Sylph", 0, 8);
    let local = veteran(&mut state, "Foot Soldier", 1, 8);
    let push = Action::ChooseUnitStep {
        unit_id: local,
        dest: surface(9),
    };
    play(
        &mut state,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: None,
            target_unit: None,
        },
    );
    play(&mut state, Action::ChooseUnit { unit_id: caravan });
    for direction in [CardinalDirection::North, CardinalDirection::West] {
        let mut branch = state.clone();
        play(&mut branch, Action::ChooseDirection { direction });
        if direction == CardinalDirection::North {
            assert!(!branch.actions(Player::P0).contains(&push));
            play(
                &mut branch,
                Action::ChooseTarget {
                    target_id: Some(iseult),
                },
            );
        }
        assert_eq!(
            branch.players[0].cemetery.as_slice(),
            [card("Grapple Shot")]
        );
        play(&mut branch, push);
        assert_eq!(unit(&branch, local).sq, 9);
        assert!(!branch.has_pending_response());
    }
}

#[test]
fn grapple_shot_binds_the_book_at_cast_time_and_its_ally_after_the_ring() {
    let (mut state, caravan, _) = grapple_realm();
    let caster_id = veteran(&mut state, "Wind Sylph", 0, 8);
    let troll = veteran(&mut state, "Bosk Troll", 0, 6);
    for name in ["Book of Blessings", "Ring of Morrigan"] {
        conjure_artifact_for(&mut state, name, 0, 8, Region::Surface, Some(caster_id));
    }
    play(
        &mut state,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: None,
            target_unit: None,
        },
    );
    // The caster needs to survive the interrupt for the spell to resolve.
    let mut canceled = state.clone();
    play(
        &mut canceled,
        Action::ChooseTarget {
            target_id: Some(caster_id),
        },
    );
    assert!(canceled.unit_index(caster_id).is_none());
    assert!(!canceled.has_pending_response());
    assert!(canceled.players[0].cemetery.contains(&card("Grapple Shot")));

    // Vary the bearer during the interrupt. The Book stays in the realm
    // so its already-triggered ability still wards the chosen minion.
    let book = state
        .artifacts
        .iter_mut()
        .find(|a| a.card == card("Book of Blessings"))
        .unwrap();
    book.carried_by = None;
    play(&mut state, Action::ChooseTarget { target_id: None });
    // The Caravan has all types, including Evil, so cannot receive a Ward.
    for unit_id in [troll, caravan] {
        let mut branch = state.clone();
        assert!(!unit(&branch, troll).ward);
        let trace = traced(&mut branch, Action::ChooseUnit { unit_id });
        assert_eq!(
            trace
                .iter()
                .filter(|hit| {
                    hit.card == card("Book of Blessings") && hit.hook_kind == HookKind::SpellCast
                })
                .count(),
            1
        );
        assert_eq!(unit(&branch, troll).ward, unit_id == troll);
        assert!(!unit(&branch, caravan).ward);
        play(
            &mut branch,
            Action::ChooseDirection {
                direction: CardinalDirection::West,
            },
        );
        play(&mut branch, Action::ChooseEntity { entity_id: None }); // decline the Sylph's push
        assert!(!branch.has_pending_response());
    }
}

fn grapple_first_steps() -> (GameState, u16, u16) {
    grapple_steps(grapple_realm())
}

fn fire_grapple_north(state: &mut GameState, caravan: u16) -> Vec<Loc> {
    let caster_id = state.players[0].avatar_unit_id;
    let spell = Action::CastMagic {
        hand_idx: 0,
        caster_id,
        target_sq: None,
        target_unit: None,
    };
    play(state, spell);
    play(state, Action::ChooseUnit { unit_id: caravan });
    let trace = traced(
        state,
        Action::ChooseDirection {
            direction: CardinalDirection::North,
        },
    );
    trace
        .into_iter()
        .filter_map(|hit| match hit.hook_kind {
            HookKind::ForcedStep { mover, to } if mover == caravan => Some(to),
            _ => None,
        })
        .collect()
}

// Codex, Splitting Events. The diagram places Lady Iseult two squares
// north of the Caravan, with Summer River in between. Only an intervening
// unit on the projectile's own level can shorten its route.
#[test]
fn the_caravan_crosses_summer_river_unless_a_surface_unit_intercepts_the_shot() {
    for region in [None, Some(Region::Underwater), Some(Region::Surface)] {
        let (mut state, caravan, iseult) = grapple_realm();
        let blocker =
            region.map(|r| summon_token_at(&mut state, "Coral-Reef Kelpie", 1, 11, r).unwrap());
        let visited = fire_grapple_north(&mut state, caravan);
        let victim = if region == Some(Region::Surface) {
            assert_eq!(visited, [surface(11)]);
            blocker.unwrap()
        } else {
            assert_eq!(visited, [surface(11), surface(16)]);
            iseult
        };
        let victims: Vec<_> = state
            .actions(Player::P0)
            .into_iter()
            .filter_map(|a| match a {
                Action::ChooseTarget { target_id } => target_id,
                _ => None,
            })
            .collect();
        assert_eq!(victims, [victim]);
        assert_eq!(unit(&state, caravan).sq, unit(&state, victim).sq);
    }
}

fn grapple_steps((mut state, caravan, iseult): (GameState, u16, u16)) -> (GameState, u16, u16) {
    let visited = fire_grapple_north(&mut state, caravan);
    assert_eq!(visited, [surface(11), surface(16)]);
    assert_eq!(unit(&state, caravan).sq, 16);
    assert!(state.actions(Player::P0).contains(&Action::ChooseTarget {
        target_id: Some(iseult)
    }));
    (state, caravan, iseult)
}

#[test]
fn grapple_resolves_the_shot_then_the_two_steps_then_the_optional_strike() {
    let (state, _, iseult) = grapple_first_steps();
    for strike in [false, true] {
        let mut branch = state.clone();
        play(
            &mut branch,
            Action::ChooseTarget {
                target_id: strike.then_some(iseult),
            },
        );
        assert_eq!(branch.unit_index(iseult).is_none(), strike);
        assert_eq!(
            branch.players[0].cemetery.as_slice(),
            [card("Grapple Shot")]
        );
        assert!(!branch.has_pending_response());
    }
}

#[test]
fn a_magic_stays_on_the_storyline_until_its_last_choice_resolves() {
    let (state, _, _) = grapple_first_steps();
    assert!(!state.players[0].cemetery.contains(&card("Grapple Shot")));
}

#[test]
fn grapple_shot_waits_for_the_victims_strike_prevention_choice() {
    use sorcery_engine::engine::DamagePrevention::{ReturnArtifact, Ward};
    let (mut state, caravan, iseult) = grapple_realm();
    unit_mut(&mut state, caravan).stealth = true;
    unit_mut(&mut state, iseult).ward = true;
    conjure_artifact_for(
        &mut state,
        "Goswhit Helmet",
        1,
        16,
        Region::Surface,
        Some(iseult),
    );
    let artifact_id = state.artifacts.last().unwrap().id;
    let (mut state, _, _) = grapple_steps((state, caravan, iseult));
    play(
        &mut state,
        Action::ChooseTarget {
            target_id: Some(iseult),
        },
    );
    assert!(state.players[0].cemetery.is_empty());
    assert!(
        unit(&state, caravan).stealth,
        "the strike is still resolving"
    );
    for effect in [Ward, ReturnArtifact { artifact_id }] {
        let mut branch = state.clone();
        play(
            &mut branch,
            Action::ChooseDamagePrevention {
                unit_id: iseult,
                effect,
            },
        );
        assert_eq!(unit(&branch, iseult).ward, effect != Ward);
        assert_eq!(unit(&branch, iseult).damage, 0);
        assert!(!unit(&branch, caravan).stealth);
        assert_eq!(
            branch.players[0].cemetery.as_slice(),
            [card("Grapple Shot")]
        );
        assert!(!branch.has_pending_response());
    }
}

// Codex, Simultaneous Triggers and Source is No Longer in the Realm.
// The active player chooses the order of the site's kill and the draw.
// The opponent's Curse resolves ahead of both and drowns the Wizard.
#[test]
fn the_opponents_curse_preempts_both_orders_of_the_pit_and_the_wizards_genesis() {
    let mut state = realm();
    site(&mut state, "Bottomless Pit", 0, 6);
    state.flood_site(6, 0);
    state.players[0].hand.push(card("Mariner's Curse"));
    play(
        &mut state,
        Action::CastAura {
            hand_idx: 0,
            anchor_sq: 6,
        },
    );
    state.auras[0].owner = 1;
    state.auras[0].controller = 1;
    state.players[0].hand.push(card("Apprentice Wizard"));
    let spells = state.players[0].spellbook.clone();
    play(
        &mut state,
        Action::CastMinion {
            hand_idx: 0,
            sq: 6,
            region: Region::Surface,
        },
    );
    let unit_id = state
        .units
        .iter()
        .find(|u| u.card == card("Apprentice Wizard"))
        .unwrap()
        .id;
    assert_eq!(state.action_player(), 0);
    for choice in [
        Action::OrderGenesis { unit_id },
        Action::OrderSummonSite {
            unit_id,
            sq: 6,
            granted: false,
        },
    ] {
        let mut branch = state.clone();
        let trace = traced(&mut branch, choice);
        assert!(branch.unit_index(unit_id).is_none());
        assert!(
            !trace
                .iter()
                .any(|hit| hit.hook_kind == HookKind::Genesis
                    && hit.card == card("Apprentice Wizard"))
        );
        assert_eq!(branch.players[0].spellbook, spells);
        assert_eq!(branch.players[1].hand, [card("Mariner's Curse")]);
        assert_eq!(
            branch.players[0].cemetery.as_slice(),
            [card("Apprentice Wizard")]
        );
        assert!(!branch.has_pending_response());
    }
}

// Codex, Splitting Events. The current Druid erratum summons Tawny at
// the Avatar on the first turn. Play Red Desert there and target it.
#[test]
fn red_desert_damage_resolves_before_the_druid_summons_tawny() {
    let mut state = create_game_with_first([deck("Druid"), deck("Druid")], 17, 0);
    for seat in [0, 1] {
        state.apply(Player::try_from(seat).unwrap(), Action::KeepHand).unwrap();
    }
    state.players[0].hand[0] = card("Red Desert");
    play(&mut state, Action::AvatarPlaySite { hand_idx: 0, sq: 2 });
    let owl = |s: &GameState| s.units.iter().find(|u| u.card == card("Tawny")).copied();
    if state.has_pending_response() {
        assert!(owl(&state).is_none());
        play(
            &mut state,
            Action::ChooseSiteGenesisTarget {
                source_sq: 2,
                target_sq: 2,
            },
        );
    }
    let tawny = owl(&state).expect("Tawny survives Red Desert");
    assert_eq!((tawny.sq, tawny.damage), (2, 0));
}

#[test]
fn the_brothers_search_finishes_shuffling_before_the_second_entry_window() {
    use sorcery_engine::engine::SearchPick;
    let mut state = realm();
    site(&mut state, "Bottomless Pit", 0, 6);
    let knight = card("Brother Knight");
    let rest = [
        "Brown Bears",
        "Zap!",
        "Apprentice Wizard",
        "Blink",
        "Charge",
        "Bosk Troll",
        "Firebolts",
        "Bury",
    ]
    .map(card);
    state.players[0].spellbook = rest.into_iter().collect();
    state.players[0].spellbook.insert(3, knight);
    state.players[0].hand.push(knight);
    play(
        &mut state,
        Action::CastMinion {
            hand_idx: 0,
            sq: 6,
            region: Region::Surface,
        },
    );
    let first = state.units.iter().find(|u| u.card == knight).unwrap().id;
    play(&mut state, Action::OrderGenesis { unit_id: first });
    play(&mut state, Action::SearchSpellbook);
    play(
        &mut state,
        Action::ChooseFoundCard {
            card: Some(SearchPick::Spellbook(knight)),
        },
    );
    let second = state
        .units
        .iter()
        .find(|u| u.card == knight && u.id != first)
        .unwrap()
        .id;
    assert!(state.unit_index(first).is_some());
    assert!(
        state
            .actions(Player::P0)
            .contains(&Action::OrderGenesis { unit_id: second })
    );
    let deck = state.players[0].spellbook.clone();
    assert_ne!(deck.as_slice(), rest);
    assert_eq!(deck.len(), rest.len());
    assert!(rest.iter().all(|card| deck.contains(card)));
    play(
        &mut state,
        Action::OrderSummonSite {
            unit_id: second,
            sq: 6,
            granted: false,
        },
    );
    assert_eq!(state.players[0].spellbook, deck);
    assert!(state.unit_index(first).is_none());
    assert!(state.unit_index(second).is_none());
}

// A split event continues even if the source in the realm leaves it.
// Sacred Scarabs at the origin die to the first bolt and kill the caster.
#[test]
fn losing_the_caster_after_firing_does_not_cancel_the_remaining_bolts() {
    let mut state = realm();
    let caster_id = veteran(&mut state, "Apprentice Wizard", 0, 6);
    let scarabs = veteran(&mut state, "Sacred Scarabs", 1, 6);
    let next = veteran(&mut state, "Bosk Troll", 1, 7);
    state.players[0].hand.push(card("Firebolts"));
    play(
        &mut state,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_unit: None,
            target_sq: None,
        },
    );
    play(
        &mut state,
        Action::ChooseDirection {
            direction: CardinalDirection::East,
        },
    );
    assert!(state.unit_index(scarabs).is_none());
    assert!(state.unit_index(caster_id).is_none());
    assert_eq!(unit(&state, next).damage, 2);
    assert!(state.players[0].cemetery.contains(&card("Firebolts")));
}

// Codex, Simultaneous Effects. Destroying "everything" forms a single
// cohort. Neither Deathrite can run before the other has triggered.
#[test]
fn peasant_revolt_allows_both_deathrites_to_be_ordered_together() {
    for first in 0..2 {
        let mut state = realm();
        let ids =
            ["Maiden, Mother, Crone", "Midland Army"].map(|name| veteran(&mut state, name, 0, 6));
        cast(&mut state, "Peasant Revolt", None, None);
        for unit_id in ids {
            assert!(
                state
                    .actions(Player::P0)
                    .contains(&Action::OrderDeathrite { unit_id })
            );
        }
        assert_eq!(state.avatar_of(1).unwrap().life, 20);
        let soldiers = |game: &GameState| {
            game.units
                .iter()
                .filter(|u| u.card == card("Foot Soldier"))
                .count()
        };
        assert_eq!(soldiers(&state), 0);
        play(
            &mut state,
            Action::OrderDeathrite {
                unit_id: ids[first],
            },
        );
        assert_eq!(state.avatar_of(1).unwrap().life, 17);
        assert_eq!(soldiers(&state), 5);
        assert!(ids.iter().all(|&id| state.unit_index(id).is_none()));
    }
}

// Codex, Some Effects Do Not Use the Storyline. Ring of Morrigan interrupts
// the cast. After that trigger, the fire replacement, Ward and ongoing power
// apply to the same resolution without a second trigger-ordering window.
#[test]
fn replacement_prevention_and_ongoing_power_apply_within_the_resolving_effect() {
    for bonus in [0, 1] {
        let mut state = realm();
        ring(&mut state);
        let phoenix = veteran(&mut state, "Askelon Phoenix", 1, 7);
        let troll = veteran(&mut state, "Bosk Troll", 1, 7);
        if bonus == 1 {
            veteran(&mut state, "House Arn Bannerman", 1, 8);
        }
        for id in [phoenix, troll] {
            unit_mut(&mut state, id).ward = true;
        }
        cast(&mut state, "Minor Explosion", Some(7), None);
        assert_eq!(
            super::zones::see(&state, 1).pending_casts,
            [(Player::P0, card("Minor Explosion"))]
        );
        assert_eq!(state.unit_attack(unit(&state, phoenix)), 4 + bonus);
        assert_eq!(state.unit_attack(unit(&state, troll)), 3 + bonus);
        assert!(unit(&state, troll).ward);
        play(&mut state, Action::ChooseTarget { target_id: None });
        assert!(!state.has_pending_response());
        assert_eq!(
            state.players[0].cemetery.as_slice(),
            [card("Minor Explosion")]
        );
        assert_eq!(state.unit_attack(unit(&state, phoenix)), 5 + bonus);
        assert_eq!(state.unit_attack(unit(&state, troll)), 3 + bonus);
        for id in [phoenix, troll] {
            let recipient = unit(&state, id);
            assert_eq!(recipient.damage, 0);
            assert_eq!(recipient.ward, id == phoenix);
        }
    }
}

// RB26.10 pp. 31 and 37 supersede the May Storyline entry for placement.
// Both players finish declaring before any event resolves. Swapping the
// active player or artifact storage must not change who goes first.
#[test]
fn the_nonactive_seat_declares_and_resolves_first_for_either_starting_player() {
    use sorcery_engine::engine::draw_spellbook;
    for active in [0, 1] {
        let other = 1 - active;
        for reverse in [false, true] {
            let mut state = realm();
            state.active_player = other;
            play(&mut state, Action::EndTurn);
            play(
                &mut state,
                Action::DrawChoice {
                    deck: sorcery_engine::engine::DeckChoice::Spellbook,
                },
            );
            assert_eq!(state.active_player, active);
            let sq = state.avatar_of(active).unwrap().sq;
            veteran(&mut state, "Bosk Troll", active, 4);
            let mut pair = |player| {
                ["Iron Maiden", "Chains of Prometheus"].map(|name| {
                    conjure_artifact_for(&mut state, name, player, sq, Region::Surface, None);
                    Action::OrderDrawTrigger {
                        artifact_id: state.artifacts.last().unwrap().id,
                        drawer: active,
                    }
                })
            };
            let active_pair = pair(active);
            let other_pair = pair(other);
            if reverse {
                state.artifacts.reverse();
            }
            let life = state.avatar_of(active).unwrap().life;
            draw_spellbook(&mut state, active, 1);
            assert_eq!(state.action_player(), other);
            assert!(state.actions(Player::try_from(active).unwrap()).is_empty());
            assert!(traced(&mut state, other_pair[0]).is_empty());
            assert_eq!(state.avatar_of(active).unwrap().life, life);
            assert_eq!(state.action_player(), active);
            assert!(state.actions(Player::try_from(other).unwrap()).is_empty());
            let hits = traced(&mut state, active_pair[1]);
            let order = hits
                .iter()
                .filter(|hit| matches!(hit.hook_kind, HookKind::DrawTrigger))
                .map(|hit| (hit.controller, hit.card.def().name))
                .collect::<Vec<_>>();
            assert_eq!(
                order,
                [
                    (other, "Iron Maiden"),
                    (other, "Chains of Prometheus"),
                    (active, "Chains of Prometheus"),
                    (active, "Iron Maiden"),
                ]
            );
            assert_eq!(state.avatar_of(active).unwrap().life, life - 4);
            assert!(!state.has_pending_response());
        }
    }
}

// A Genesis that opens outside a cast still interrupts the Storyline.
// PROPTEST_RNG_SEED=20261235 formerly let EndTurn open an Omphalos
// order underneath these moves. The engine then rejected its own offers.
#[test]
fn a_goblins_steps_are_resolved_before_the_turn_can_end() {
    for player in [0, 1] {
        let mut s = realm();
        s.active_player = player;
        for _ in 0..2 {
            conjure_artifact_for(&mut s, "Torrid Omphalos", player, 6, Region::Surface, None);
        }
        let id = sorcery_engine::effects::summon_token(
            &mut s,
            card("Loot Goblin"),
            player,
            12,
            Region::Surface,
        )
        .unwrap();
        unit_mut(&mut s, id).tapped = true;
        sorcery_engine::engine::check_state_based_with::<false, _>(
            &mut s,
            &StaticScriptRegistry::build(),
            &mut vec![],
        );
        assert!(!s.actions(Player::try_from(player).unwrap()).contains(&Action::EndTurn));
        assert!(s.apply(Player::try_from(player).unwrap(), Action::EndTurn).is_err());
        for sq in [7, 8, 13, 14, 19] {
            assert_eq!(s.action_player(), 1 - player);
            for choice in s.actions(Player::try_from(1 - player).unwrap()) {
                assert!(matches!(choice, Action::ChooseSquare { sq: Some(_) }));
                s.clone().apply(Player::try_from(1 - player).unwrap(), choice).unwrap();
            }
            play(&mut s, Action::ChooseSquare { sq: Some(sq) });
        }
        assert_eq!(unit(&s, id).sq, 19);
        assert_eq!(
            s.artifacts
                .iter()
                .filter(|a| a.card == card("Treasure"))
                .count(),
            5
        );
        play(&mut s, Action::EndTurn);
        let choices = s.actions(Player::try_from(player).unwrap());
        assert_eq!(choices.len(), 2, "{choices:?}");
        for choice in choices {
            assert!(matches!(choice, Action::OrderEndTrigger { .. }));
            s.clone().apply(Player::try_from(player).unwrap(), choice).unwrap();
        }
    }
}

// Choosing the first of two simultaneous Genesis triggers must preserve
// both movement sequences. No step of the second can replace the first.
#[test]
fn two_goblins_finish_their_steps_in_the_declared_order() {
    for first in [0, 1] {
        let mut s = realm();
        let ids = [6, 13].map(|sq| {
            sorcery_engine::effects::summon_token(
                &mut s,
                card("Loot Goblin"),
                0,
                sq,
                Region::Surface,
            )
            .unwrap()
        });
        sorcery_engine::engine::check_state_based_with::<false, _>(
            &mut s,
            &StaticScriptRegistry::build(),
            &mut vec![],
        );
        play(
            &mut s,
            Action::OrderGenesis {
                unit_id: ids[first],
            },
        );
        for index in [first, 1 - first] {
            let steps = [[5, 0, 1, 2, 3], [14, 19, 18, 17, 16]][index];
            for sq in steps {
                assert_eq!(s.action_player(), 1);
                assert_eq!(unit(&s, ids[index]).sq, [6, 13][index]);
                assert_eq!(treasure_trail(&s).len(), if index == first { 0 } else { 5 });
                play(&mut s, Action::ChooseSquare { sq: Some(sq) });
            }
            assert_eq!(unit(&s, ids[index]).sq, steps[4]);
        }
        assert!(!s.has_pending_response());
        assert_eq!(
            s.artifacts
                .iter()
                .filter(|a| a.card == card("Treasure"))
                .count(),
            10
        );
    }
}

fn begin_goblin(s: &mut GameState) -> u16 {
    let id = sorcery_engine::effects::summon_token(s, card("Loot Goblin"), 0, 12, Region::Surface)
        .unwrap();
    sorcery_engine::engine::check_state_based_with::<false, _>(
        s,
        &StaticScriptRegistry::build(),
        &mut vec![],
    );
    id
}

fn treasure_trail(s: &GameState) -> Vec<u8> {
    s.artifacts
        .iter()
        .filter(|a| a.card == card("Treasure"))
        .map(|a| a.sq)
        .collect()
}

// Codex, Path and Movement on the Storyline. A reverse edge is legal.
// A repeated directed edge must be refused without consuming the prompt.
#[test]
fn the_goblin_cannot_repeat_a_directed_step_in_one_declaration() {
    let mut s = realm();
    let id = begin_goblin(&mut s);
    let choose = |sq| Action::ChooseSquare { sq: Some(sq) };
    for sq in [7, 12] {
        play(&mut s, choose(sq));
    }
    let offers = s.actions(Player::P1);
    assert!(!offers.contains(&choose(7)));
    assert!(s.apply(Player::P1, choose(7)).is_err());
    assert_eq!(s.actions(Player::P1), offers);
    for sq in [13, 8] {
        play(&mut s, choose(sq));
    }
    assert!(treasure_trail(&s).is_empty());
    let trace = traced(&mut s, choose(9));
    let steps: Vec<_> = trace
        .iter()
        .filter_map(|hit| match hit.hook_kind {
            HookKind::MovementStep { mover, to } if mover == id => Some(to.sq),
            _ => None,
        })
        .collect();
    assert_eq!(steps, [7, 12, 13, 8, 9]);
    assert_eq!(treasure_trail(&s), [12, 7, 12, 13, 8]);
    assert!(!s.has_pending_response());
}

// Codex, New Events Interrupt the Storyline. The Pit resolves only once
// the entire route is declared. The dead mover leaves no further trail.
#[test]
fn a_pit_interrupts_the_goblins_walk_after_the_whole_route_is_declared() {
    let mut s = realm();
    site(&mut s, "Bottomless Pit", 1, 7);
    let id = begin_goblin(&mut s);
    for sq in [7, 8, 13, 14, 19] {
        assert_eq!(unit(&s, id).sq, 12);
        assert!(treasure_trail(&s).is_empty());
        play(&mut s, Action::ChooseSquare { sq: Some(sq) });
    }
    assert!(s.unit_index(id).is_none());
    assert_eq!(treasure_trail(&s), [12]);
    assert!(!s.has_pending_response());
}

// Codex, Path. In an isolated pair the only route goes out and back.
// No unused edge remains, so the impossible suffix grants no treasure.
#[test]
fn a_goblin_at_a_dead_end_leaves_treasure_only_for_steps_taken() {
    let mut s = realm();
    for sq in [7, 8, 11, 14, 17, 18] {
        s.sites[sq] = None;
    }
    let id = begin_goblin(&mut s);
    for sq in [13, 12] {
        let choice = Action::ChooseSquare { sq: Some(sq) };
        assert_eq!(s.actions(Player::P1), [choice]);
        assert_eq!(unit(&s, id).sq, 12);
        assert!(treasure_trail(&s).is_empty());
        play(&mut s, choice);
    }
    assert!(!s.has_pending_response());
    assert_eq!(unit(&s, id).sq, 12);
    assert_eq!(treasure_trail(&s), [12, 13]);
}

// Codex, New Events Interrupt the Storyline. Both answers to the toll
// belong to the mover's controller, after the opponent commits the path.
#[test]
fn a_bridge_pauses_the_goblins_declared_route_and_resumes_the_exact_suffix() {
    use sorcery_engine::engine::HandChoice;
    let mut s = realm();
    site(&mut s, "Troll Bridge", 1, 7);
    s.players[0].hand.push(card("Zap!"));
    let id = begin_goblin(&mut s);
    for sq in [7, 8, 13, 14, 19] {
        assert_eq!(s.action_player(), 1);
        play(&mut s, Action::ChooseSquare { sq: Some(sq) });
    }
    assert_eq!(s.action_player(), 0);
    assert_eq!(unit(&s, id).sq, 7);
    assert_eq!(treasure_trail(&s), [12]);
    let mut refused = s.clone();
    play(
        &mut refused,
        Action::ChooseHandCard {
            choice: HandChoice::DeclineDiscard,
        },
    );
    assert!(refused.unit_index(id).is_none());
    assert_eq!(treasure_trail(&refused), [12]);
    assert!(!refused.has_pending_response());

    play(
        &mut s,
        Action::ChooseHandCard {
            choice: HandChoice::Discard { hand_idx: 0 },
        },
    );
    assert_eq!(unit(&s, id).sq, 19);
    assert_eq!(treasure_trail(&s), [12, 7, 8, 13, 14]);
    assert!(s.players[0].hand.is_empty());
    assert!(!s.has_pending_response());
}

// Codex, Redirecting Damage. A response to a summon can itself suspend
// on damage. The last arrival must resolve before Genesis returns.
#[test]
fn a_goblin_arriving_at_briar_patch_keeps_both_damage_redirects() {
    use sorcery_engine::engine::DamageRedirect;
    let mut s = realm();
    site(&mut s, "Briar Patch", 1, 7);
    let guards = [6, 2].map(|sq| veteran(&mut s, "Sir Gawain", 0, sq));
    let id = begin_goblin(&mut s);
    for sq in [11, 6, 1, 2, 7] {
        play(&mut s, Action::ChooseSquare { sq: Some(sq) });
    }
    assert_eq!(s.action_player(), 0);
    assert_eq!(unit(&s, id).sq, 7);
    for guard in guards {
        let mut b = s.clone();
        play(
            &mut b,
            Action::ChooseDamageRedirect {
                from: id,
                choice: Some(DamageRedirect::Printed { unit_id: guard }),
            },
        );
        assert_eq!(unit(&b, id).damage, 0);
        assert_eq!(treasure_trail(&b), [12, 11, 6, 1, 2]);
        for ally in guards {
            assert_eq!(unit(&b, ally).damage, i16::from(guard == ally));
        }
        assert!(!b.has_pending_response());
    }
}

// Codex, Path. Enumerate every prefix independently of the engine's
// movement search. The board has no edge exceptions or hostile sites.
#[test]
fn every_five_step_goblin_path_has_exactly_the_unused_cardinal_edges() {
    fn check(s: &GameState, id: u16, route: &mut Vec<u8>) {
        let from = *route.last().unwrap();
        let expected: Vec<_> = (0..20u8)
            .filter(|&sq| {
                let distance = (sq / 5).abs_diff(from / 5) + (sq % 5).abs_diff(from % 5);
                distance == 1 && !route.windows(2).any(|pair| pair == [from, sq])
            })
            .collect();
        if route.len() == 6 || expected.is_empty() {
            assert!(!s.has_pending_response());
            assert_eq!(unit(s, id).sq, from);
            assert_eq!(treasure_trail(s), route[..route.len() - 1]);
            return;
        }
        assert_eq!(unit(s, id).sq, 12);
        assert!(treasure_trail(s).is_empty());
        let offers = s.actions(Player::P1);
        assert_eq!(offers.len(), expected.len(), "{route:?}");
        for sq in expected {
            let action = Action::ChooseSquare { sq: Some(sq) };
            assert!(offers.contains(&action), "{route:?} -> {sq}");
            let mut b = s.clone();
            b.apply(Player::P1, action).unwrap();
            route.push(sq);
            check(&b, id, route);
            route.pop();
        }
    }
    let mut s = realm();
    let id = begin_goblin(&mut s);
    check(&s, id, &mut vec![12]);
}

fn wall_across_goblins_first_step(s: &mut GameState, name: &str) -> u16 {
    use sorcery_engine::grid::{Border, bit};
    use sorcery_engine::state::Aura;
    let id = s.alloc_id();
    s.auras.push(Aura {
        id,
        card: card(name),
        owner: 1,
        controller: 1,
        sq_mask: bit(7) | bit(12),
        entered_turn: 1,
        entered_at: u32::from(id),
        animation: None,
        copied_from: None,
        mesmerism: None,
        border: Some(Border {
            square: 7,
            direction: CardinalDirection::North,
        }),
    });
    id
}

// Codex, Movement on the Storyline. Traversing the wall interrupts
// the step before the Goblin reaches the bridge and owes its toll.
#[test]
fn lethal_wall_damage_stops_a_goblin_before_the_bridge_can_collect() {
    let mut s = realm();
    site(&mut s, "Troll Bridge", 1, 7);
    wall_across_goblins_first_step(&mut s, "Wall of Fire");
    s.players[0].hand.push(card("Zap!"));
    let id = begin_goblin(&mut s);
    for sq in [7, 8, 13, 14, 19] {
        play(&mut s, Action::ChooseSquare { sq: Some(sq) });
    }
    assert!(!s.sites[7].unwrap().triggered_this_turn);
    assert!(!s.has_pending_response());
    assert!(s.unit_index(id).is_none());
    assert_eq!(treasure_trail(&s), [12]);
    assert_eq!(s.players[0].hand.as_slice(), [card("Zap!")]);
}

// Both triggers are declared before either wall acts. The first spends
// Ward, then the second can kill the Goblin or let it reach the toll.
#[test]
fn stacked_walls_resolve_in_the_chosen_order_before_the_goblin_reaches_the_bridge() {
    use sorcery_engine::engine::HandChoice;
    let mut s = realm();
    site(&mut s, "Troll Bridge", 1, 7);
    let fire = wall_across_goblins_first_step(&mut s, "Wall of Fire");
    let thorns = wall_across_goblins_first_step(&mut s, "Wall of Brambles");
    s.players[0].hand.push(card("Zap!"));
    let id = begin_goblin(&mut s);
    unit_mut(&mut s, id).ward = true;
    unit_mut(&mut s, id).power_mod = 2;
    for sq in [7, 8, 13, 14, 19] {
        play(&mut s, Action::ChooseSquare { sq: Some(sq) });
    }
    assert_eq!(s.action_player(), 1);
    assert!(unit(&s, id).ward);
    assert!(!s.sites[7].unwrap().triggered_this_turn);
    for first in [fire, thorns] {
        let mut b = s.clone();
        play(&mut b, Action::OrderWallCrossing { aura_id: first });
        assert_eq!(b.sites[7].unwrap().triggered_this_turn, first == fire);
        if first == fire {
            assert_eq!(unit(&b, id).damage, 2);
            assert!(!unit(&b, id).ward);
            play(
                &mut b,
                Action::ChooseHandCard {
                    choice: HandChoice::Discard { hand_idx: 0 },
                },
            );
            assert_eq!(unit(&b, id).sq, 19);
            assert_eq!(treasure_trail(&b), [12, 7, 8, 13, 14]);
        } else {
            assert!(b.unit_index(id).is_none());
            assert_eq!(treasure_trail(&b), [12]);
        }
        assert!(!b.has_pending_response());
    }
}
