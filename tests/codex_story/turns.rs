use sorcery_engine::session::Player;
use super::*;
use sorcery_engine::effects::conjure_artifact_for;
use sorcery_engine::engine::{DeckChoice, check_state_based};

// Codex, Start Phase. The first player skips exactly one mandatory draw.
// On every subsequent turn both piles are available before the main phase.
#[test]
fn only_the_first_turn_skips_the_start_draw() {
    for first in 0..2 {
        let mut state = create_game_with_first([deck("Sorcerer"), deck("Sorcerer")], 5, first);
        for player in [first, 1 - first] {
            state.apply(Player::try_from(player).unwrap(), Action::KeepHand).unwrap();
        }
        assert_eq!(state.active_player, first);
        assert!(
            state
                .actions(Player::try_from(first).unwrap())
                .iter()
                .all(|a| !matches!(a, Action::DrawChoice { .. }))
        );
        assert_eq!(state.players[first as usize].hand.len(), 6);
        for (seat, choice) in [
            (first, DeckChoice::Spellbook),
            (1 - first, DeckChoice::Atlas),
        ] {
            play(
                &mut state,
                Action::AvatarPlaySite {
                    hand_idx: 0,
                    sq: if seat == 0 { 2 } else { 17 },
                },
            );
            play(&mut state, Action::EndTurn);
            let next = 1 - seat;
            let offers = state.actions(Player::try_from(next).unwrap());
            for deck in [DeckChoice::Atlas, DeckChoice::Spellbook] {
                assert!(offers.contains(&Action::DrawChoice { deck }));
            }
            assert!(!offers.contains(&Action::EndTurn));
            let hand = state.players[next as usize].hand.len();
            play(&mut state, Action::DrawChoice { deck: choice });
            assert_eq!(state.players[next as usize].hand.len(), hand + 1);
            assert_eq!((state.active_player, state.phase), (next, Phase::Main));
        }
    }
}

// Codex, Untap. Walking beyond Infusion Factory deanimates the Automaton
// immediately. The card keeps its tapped state until its controller's turn.
#[test]
fn an_artifact_that_stopped_being_a_unit_untaps_with_its_controller() {
    let mut state = realm();
    site(&mut state, "Infusion Factory", 0, 5);
    conjure_artifact_for(&mut state, "Sword and Shield", 0, 6, Region::Surface, None);
    let id = state.artifacts[0].id;
    check_state_based(&mut state);
    unit_mut(&mut state, id).entered_turn = 1;
    play(&mut state, step(id, 11));
    assert!(state.unit_index(id).is_none());
    assert!(state.artifacts[0].tapped);
    // Codex, Ownership and Control. An unattended artifact has no
    // controller. A different player's bearer can control the same card.
    let draw = Action::DrawChoice {
        deck: DeckChoice::Spellbook,
    };
    for controller in [Some(0), Some(1), None] {
        let mut branch = state.clone();
        for seat in [0, 1] {
            if controller == Some(seat) {
                let unit_id = veteran(&mut branch, "Foot Soldier", seat, 11);
                play(
                    &mut branch,
                    Action::PickUp {
                        unit_id,
                        artifact_id: id,
                    },
                );
            }
            assert!(branch.artifacts[0].tapped);
            play(&mut branch, Action::EndTurn);
            assert_eq!(
                branch.artifacts[0].tapped,
                seat == 0 || controller != Some(0)
            );
            play(&mut branch, draw);
        }
        if controller == Some(1) {
            play(&mut branch, Action::EndTurn);
            assert!(!branch.artifacts[0].tapped);
        }
    }
}

#[test]
fn the_turn_player_untaps_their_units_and_sites_before_drawing() {
    let mut state = realm();
    let ids = [0, 1].map(|seat| {
        let sq = 6 + seat;
        site(&mut state, "Valley", seat, sq);
        state.sites[usize::from(sq)].as_mut().unwrap().tapped = true;
        let id = veteran(&mut state, "Bosk Troll", seat, sq);
        unit_mut(&mut state, id).tapped = true;
        id
    });
    play(&mut state, Action::EndTurn);
    assert_eq!(state.action_player(), 1);
    assert!(state.actions(Player::P1).contains(&Action::DrawChoice {
        deck: DeckChoice::Spellbook
    }));
    for seat in 0..2 {
        assert_eq!(unit(&state, ids[seat]).tapped, seat == 0);
        assert_eq!(state.sites[6 + seat].unwrap().tapped, seat == 0);
    }
}

// Codex, Zero. Neither a draw trigger nor an empty-pile loss can occur
// from a zero-card draw. A real draw from the same state is the control.
#[test]
fn zero_draws_on_either_pile_do_not_fire_chains_or_lose_the_game() {
    use sorcery_engine::engine::{draw_atlas, draw_spellbook};
    for draw in [draw_atlas, draw_spellbook] {
        for empty in [false, true] {
            let mut state = realm();
            let id = veteran(&mut state, "Bosk Troll", 0, 7);
            conjure_artifact_for(
                &mut state,
                "Chains of Prometheus",
                0,
                6,
                Region::Surface,
                None,
            );
            if empty {
                state.players[0].atlas.clear();
                state.players[0].spellbook.clear();
            }
            draw(&mut state, 0, 0);
            assert!(!unit(&state, id).tapped);
            assert!(!state.has_pending_response());
            assert_eq!((state.phase, state.winner), (Phase::Main, None));
            assert!(state.players[0].hand.is_empty());
            draw(&mut state, 0, 1);
            if empty {
                assert_eq!((state.phase, state.winner), (Phase::Over, Some(1)));
            } else {
                assert!(unit(&state, id).tapped);
                assert_eq!(state.players[0].hand.len(), 1);
            }
        }
    }
}

// Codex, You. A player's spells and site plays include those of their
// other units, regardless of which one paid the cost.
#[test]
fn sparkmage_counts_air_spells_from_every_allied_spellcaster() {
    use sorcery_engine::engine::Activation;
    for mask in 0..4 {
        let mut state = realm_with_avatar("Sparkmage");
        let source_id = state.players[0].avatar_unit_id;
        let wizard = veteran(&mut state, "Apprentice Wizard", 0, 7);
        let target = veteran(&mut state, "Brown Bears", 1, 6);
        let victim = veteran(&mut state, "Brown Bears", 1, 8);
        for (index, caster_id) in [source_id, wizard].into_iter().enumerate() {
            if mask & (1 << index) != 0 {
                state.players[0].hand.push(card("Zap!"));
                play(
                    &mut state,
                    Action::CastMagic {
                        hand_idx: 0,
                        caster_id,
                        target_sq: Some(8),
                        target_unit: Some(victim),
                    },
                );
            }
        }
        let ability = Activation::Printed {
            slot: 0,
            target_sq: Some(6),
            target_unit: None,
        };
        play(&mut state, Action::ActivateAbility { source_id, ability });
        assert_eq!(
            unit(&state, target).damage,
            (mask as u8).count_ones() as i16
        );
    }
}

#[test]
fn bone_rabble_triggers_on_an_earth_site_played_by_either_the_avatar_or_frontier_settlers() {
    use sorcery_engine::engine::{Activation, Placement};
    for from_atlas in [false, true] {
        let mut state = realm();
        state.sites[5] = None;
        state.players[0].cemetery.push(card("Bone Rabble"));
        let action = if from_atlas {
            let source_id = veteran(&mut state, "Frontier Settlers", 0, 6);
            Action::ActivateAbility {
                source_id,
                ability: Activation::PlayAtlas {
                    sq: 5,
                    copy_from: None,
                },
            }
        } else {
            state.players[0].hand.push(card("Valley"));
            Action::AvatarPlaySite { hand_idx: 0, sq: 5 }
        };
        play(&mut state, action);
        let placement = Placement::Cemetery {
            index: 0,
            region: Region::Surface,
        };
        play(
            &mut state,
            Action::ChoosePlacement {
                placement: Some(placement),
            },
        );
        assert!(state.players[0].cemetery.is_empty());
        assert!(
            state
                .units
                .iter()
                .any(|unit| unit.card == card("Bone Rabble") && unit.sq == 5)
        );
    }
}

// Codex, Start phase. If Disable ended after untapping, Rhitta could not
// stop the untap. The two Ifrits expose the next boundary before any draw.
#[test]
fn until_next_turn_expires_before_untap_then_start_triggers_finish_before_drawing() {
    for (name, blocked) in [("Rhitta Gawr of Snowdonia", true), ("Brown Bears", false)] {
        let mut state = realm();
        let enemy = veteran(&mut state, name, 1, 7);
        let first = veteran(&mut state, "Màzuj Ifrit", 0, 6);
        let second = veteran(&mut state, "Màzuj Ifrit", 0, 8);
        unit_mut(&mut state, first).tapped = true;
        let draw = Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        };
        cast(&mut state, "Freeze", None, Some(enemy));
        play(&mut state, Action::EndTurn);
        assert!(unit(&state, enemy).is_disabled());
        play(&mut state, draw);
        let before = state.avatar_of(0).unwrap().life;
        play(&mut state, Action::EndTurn);
        assert_eq!((state.active_player, state.phase), (0, Phase::Start));
        assert!(!unit(&state, enemy).is_disabled());
        assert_eq!(unit(&state, first).tapped, blocked);
        assert_eq!(state.avatar_of(0).unwrap().life, before);
        assert!(
            state
                .actions(Player::P0)
                .contains(&Action::OrderStartTrigger { unit_id: second })
        );
        assert!(!state.actions(Player::P0).contains(&draw));
        assert!(state.apply(Player::P0, draw).is_err());
        play(&mut state, Action::OrderStartTrigger { unit_id: first });
        assert_eq!(state.avatar_of(0).unwrap().life, before - 4);
        assert_eq!(state.phase, Phase::Start);
        play(&mut state, draw);
        assert_eq!(state.phase, Phase::Main);
    }
}

fn next_turn(s: &mut GameState) {
    play(s, Action::EndTurn);
    play(
        s,
        Action::DrawChoice {
            deck: DeckChoice::Spellbook,
        },
    );
}

fn animate(s: &mut GameState, id: u16, name: &str) {
    let avatar = s.players[0].avatar_unit_id;
    s.players[0].hand.insert(0, card(name));
    play(
        s,
        Action::CastCarriedArtifact {
            hand_idx: 0,
            unit_id: avatar,
        },
    );
    play(s, Action::AnimateAura { aura_id: Some(id) });
}

fn tapped_enemy_aura() -> (GameState, u16) {
    use sorcery_engine::engine::Activation;
    let mut state = realm_with_avatar("Enchantress");
    state.active_player = 1;
    for sq in [14, 15, 16, 17, 18, 19] {
        site(&mut state, "Valley", 1, sq);
    }
    state.players[1].hand.push(card("Homecoming"));
    play(
        &mut state,
        Action::CastAura {
            hand_idx: 0,
            anchor_sq: 6,
        },
    );
    let id = state.auras[0].id;
    next_turn(&mut state);
    animate(&mut state, id, "Aquamarine Core");
    next_turn(&mut state);
    assert_eq!(unit(&state, id).controller, 1);
    assert!(!unit(&state, id).tapped);
    play(
        &mut state,
        Action::ActivateAbility {
            source_id: id,
            ability: Activation::TapForMana,
        },
    );
    assert!(unit(&state, id).tapped);
    next_turn(&mut state);
    assert!(state.unit_index(id).is_none());
    (state, id)
}

// Codex, Untap. Animation expires at the Enchantress's next turn.
// A tapped enemy aura still waits for its controller's next untap.
#[test]
fn a_tapped_enemy_aura_keeps_its_tap_when_the_enchantress_animates_it_again() {
    let (mut state, id) = tapped_enemy_aura();
    for seat in [0, 1] {
        assert!(super::zones::see(&state, seat).auras[0].tapped);
    }
    let mut dormant = state.clone();
    next_turn(&mut dormant);
    assert!(dormant.unit_index(id).is_none());
    assert!(!super::zones::see(&dormant, 0).auras[0].tapped);

    animate(&mut state, id, "Ruby Core");
    assert!(
        unit(&state, id).tapped,
        "only the controller can untap its aura"
    );
    next_turn(&mut state);
    assert!(!unit(&state, id).tapped);
    assert!(!super::zones::see(&state, 1).auras[0].tapped);
}

// Codex, Untap and Zone. Kairos restores the physical card in the
// recorded form, with its tap intact, without another realm entry.
#[test]
fn kairos_restores_the_recorded_form_of_a_tapped_aura() {
    use sorcery_engine::ecs::query::{View, validate_world};
    let (base, id) = tapped_enemy_aura();
    for animated in [false, true] {
        let mut state = base.clone();
        if animated {
            animate(&mut state, id, "Ruby Core");
        }
        state.players[0]
            .hand
            .insert(0, card("Kairos the Archivist"));
        play(
            &mut state,
            Action::CastMinion {
                hand_idx: 0,
                sq: 6,
                region: Region::Surface,
            },
        );
        play(&mut state, Action::AnimateAura { aura_id: None });
        let kairos = state
            .units
            .iter()
            .find(|u| u.card == card("Kairos the Archivist"))
            .unwrap()
            .id;
        if animated {
            next_turn(&mut state);
            next_turn(&mut state);
        } else {
            animate(&mut state, id, "Ruby Core");
        }
        assert_eq!(state.unit_index(id).is_none(), animated);
        sorcery_engine::effects::kill_unit_id(&mut state, kairos);
        check_state_based(&mut state);
        validate_world(View::new(&state)).unwrap();
        assert_eq!(state.auras.len(), 1);
        assert_eq!(state.auras[0].id, id);
        assert_eq!(state.auras[0].animation.is_some(), animated);
        assert_eq!(state.unit_index(id).is_some(), animated);
        assert!(super::zones::see(&state, 1).auras[0].tapped);
        if animated {
            assert!(unit(&state, id).tapped);
        }
    }
}
