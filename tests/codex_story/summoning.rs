use sorcery_engine::session::Player;
use super::*;
use sorcery_engine::effects::conjure_artifact_for;
use sorcery_engine::engine::{Activation, DeckChoice};

// Codex, Summon. A direct summon has no ordinary mana, affinity or
// ownership requirement. An explicitly forbidden entry is banished.
fn mother_nature_offers_a_bear(on: &str) -> GameState {
    let mut state = realm();
    veteran(&mut state, "Mother Nature", 1, 6);
    site(&mut state, on, 0, 6);
    state.players[1].spellbook.push(card("Brown Bears"));
    play(&mut state, Action::EndTurn);
    assert_eq!(state.active_player, 1);
    assert_eq!(state.available_mana(1), 0);
    assert_eq!(state.thresholds_of(1).earth, 0);
    let summon = state
        .actions(Player::P1)
        .into_iter()
        .find(|a| matches!(a, Action::ChooseEntity { entity_id: Some(_) }))
        .expect("summon choice");
    play(&mut state, summon);
    assert!(!state.players[1].spellbook.contains(&card("Brown Bears")));
    state
}

#[test]
fn mother_nature_summons_at_an_enemy_site_without_threshold_or_mana() {
    let state = mother_nature_offers_a_bear("Valley");
    let bear = state
        .units
        .iter()
        .find(|u| u.card == card("Brown Bears"))
        .unwrap();
    assert_eq!(
        (bear.sq, bear.region, bear.controller),
        (6, Region::Surface, 1)
    );
    assert_eq!(state.available_mana(1), 0);
}

#[test]
fn a_forbidden_summon_at_gnome_hollows_banishes_the_would_be_entrant() {
    let state = mother_nature_offers_a_bear("Gnome Hollows");
    let bear = card("Brown Bears");
    assert!(state.units.iter().all(|u| u.card != bear));
    assert!(!state.players[1].cemetery.contains(&bear));
    assert!(state.players[1].banished.contains(&bear));
}

// Codex, Summon and Subsurface. Raise Dead specifies no location.
// Permission to choose a location is independent of survival on arrival.
#[test]
fn raise_dead_can_choose_every_existing_location_and_no_missing_layer() {
    let mut state = realm();
    state.sites[1] = None;
    site(&mut state, "Stream", 1, 6);
    site(&mut state, "Valley", 1, 7);
    state.players[1].cemetery.push(card("Bosk Troll"));
    cast(&mut state, "Raise Dead", None, None);
    let offers = state.actions(Player::P0);
    let mana = state.available_mana(0);
    for sq in 0..20u8 {
        for region in [
            Region::Surface,
            Region::Underground,
            Region::Underwater,
            Region::Void,
        ] {
            let water = sq == 6 || (sq != 7 && sq % 4 == 3);
            let exists = if sq == 1 {
                region == Region::Void
            } else {
                region == Region::Surface
                    || region
                        == if water {
                            Region::Underwater
                        } else {
                            Region::Underground
                        }
            };
            let action = Action::RaiseMinion {
                dest: Loc { sq, region },
            };
            assert_eq!(offers.contains(&action), exists, "{sq} {region:?}");
            let mut branch = state.clone();
            assert_eq!(branch.apply(Player::P0, action).is_ok(), exists);
            if exists {
                assert_eq!(branch.available_mana(0), mana);
                let raised = branch.units.iter().find(|u| u.card == card("Bosk Troll"));
                assert_eq!(raised.is_some(), region == Region::Surface);
                if let Some(unit) = raised {
                    assert_eq!((unit.controller, unit.owner, unit.sq), (0, 1, sq));
                } else {
                    let owner = &branch.players[1];
                    assert_eq!(
                        owner.cemetery.contains(&card("Bosk Troll")),
                        region != Region::Void
                    );
                    assert_eq!(
                        owner.banished.contains(&card("Bosk Troll")),
                        region == Region::Void
                    );
                }
            }
        }
    }
}

// Codex, Summoning Sickness and Tap. The same restriction applies to
// both participants when an equipped artifact taps a second ally.
#[test]
fn the_bearer_and_helper_must_both_be_untapped_and_free_of_summoning_sickness() {
    for mask in 0..16 {
        let mut state = realm();
        let bearer = veteran(&mut state, "Foot Soldier", 0, 6);
        let helper = veteran(&mut state, "Foot Soldier", 0, 6);
        for (index, id) in [bearer, helper].into_iter().enumerate() {
            if mask & (1 << index) != 0 {
                unit_mut(&mut state, id).entered_turn = state.turn;
            }
            unit_mut(&mut state, id).tapped = mask & (4 << index) != 0;
        }
        let target_id = veteran(&mut state, "Brown Bears", 1, 8);
        conjure_artifact_for(
            &mut state,
            "Siege Ballista",
            0,
            6,
            Region::Surface,
            Some(bearer),
        );
        let ability = Activation::WithUnit {
            unit_id: helper,
            target_id,
        };
        let shot = Action::ActivateAbility {
            source_id: state.artifacts[0].id,
            ability,
        };
        assert_eq!(state.actions(Player::P0).contains(&shot), mask == 0, "{mask:04b}");
        assert_eq!(state.apply(Player::P0, shot).is_ok(), mask == 0);
        assert_eq!(
            unit(&state, target_id).damage,
            if mask == 0 { 3 } else { 0 }
        );
        if mask == 0 {
            assert!(unit(&state, bearer).tapped && unit(&state, helper).tapped);
        }
    }
}

#[test]
fn both_cast_and_direct_summons_enter_untapped_and_can_defend_on_the_next_turn() {
    for direct in [false, true] {
        let mut state = realm();
        let attacker_id = veteran(&mut state, "Bosk Troll", 1, 7);
        let target_id = veteran(&mut state, "Brown Bears", 0, 7);
        if direct {
            state.players[0].cemetery.push(card("Bosk Troll"));
            cast(&mut state, "Raise Dead", None, None);
            play(&mut state, Action::RaiseMinion { dest: surface(6) });
        } else {
            state.players[0].hand.push(card("Bosk Troll"));
            play(
                &mut state,
                Action::CastMinion {
                    hand_idx: 0,
                    sq: 6,
                    region: Region::Surface,
                },
            );
        }
        let new = state
            .units
            .iter()
            .find(|u| u.card == card("Bosk Troll") && u.controller == 0)
            .unwrap();
        let id = new.id;
        assert!(!new.tapped);
        assert!(!state.actions(Player::P0).contains(&step(id, 7)));
        play(&mut state, Action::EndTurn);
        play(
            &mut state,
            Action::DrawChoice {
                deck: DeckChoice::Spellbook,
            },
        );
        play(
            &mut state,
            Action::AttackUnit {
                attacker_id,
                target_id,
            },
        );
        let units = 1 << state.unit_index(id).unwrap();
        play(&mut state, Action::Defend { units });
        assert!(unit(&state, id).tapped);
        assert_eq!(unit(&state, id).sq, 7);
    }
}

// Codex, The Silver Rule. A card can add permission on opposing sites,
// but it cannot override a specific prohibition on entering the site.
#[test]
fn added_cast_permissions_yield_to_specific_entry_prohibitions() {
    for (name, permission, power) in [
        ("Bosk Troll", false, 3),
        ("Saracen Scout", true, 2),
        ("Saracen Raiders", true, 3),
    ] {
        for controller in 0..2 {
            for restricted in [false, true] {
                let mut state = realm();
                site(
                    &mut state,
                    if restricted {
                        "Gnome Hollows"
                    } else {
                        "Valley"
                    },
                    controller,
                    6,
                );
                state.players[0].hand.push(card(name));
                let action = Action::CastMinion {
                    hand_idx: 0,
                    sq: 6,
                    region: Region::Surface,
                };
                let legal = (controller == 0 || permission) && !(restricted && power >= 3);
                assert_eq!(
                    state.actions(Player::P0).contains(&action),
                    legal,
                    "{name}, {controller}, {restricted}"
                );
                assert_eq!(state.apply(Player::P0, action).is_ok(), legal);
            }
        }
    }
}

// Codex, Trap. Ordinary draft sites are the public face while the physical
// card remains the trap. Cover each trap in the current card set.
#[test]
fn a_face_down_trap_supplies_its_matching_draft_site() {
    for (proxy, traps) in [
        ("Valley", &["Spike Trap", "Bouldermaw", "Landslide"][..]),
        (
            "Spire",
            &["Icicle Dome", "Springstem Meadow", "Deep Snow", "Avalanche"][..],
        ),
        (
            "Wasteland",
            &[
                "Volcanic Eruption",
                "Combusting Busts",
                "Sulfur Vents",
                "Supervolcano",
            ][..],
        ),
    ] {
        for &name in traps {
            let mut state = realm();
            state.sites[6] = None;
            state.players[0].hand.push(card(name));
            let mut ordinary = state.clone();
            ordinary.players[0].hand[0] = card(proxy);
            let action = Action::AvatarPlaySite { hand_idx: 0, sq: 6 };
            play(&mut ordinary, action);
            play(&mut state, action);
            let trap = state.sites[6].unwrap();
            assert_eq!(
                (trap.card, trap.face_down),
                (card(proxy), Some(card(name))),
                "{name}"
            );
            assert_eq!(state.thresholds_of(0), ordinary.thresholds_of(0));
            assert_eq!(state.source_mana(0), ordinary.source_mana(0));
        }
    }
}

#[test]
fn disabling_a_trap_removes_the_activation_without_spending_its_cost_or_revealing_it() {
    let mut state = realm();
    state.sites[6] = None;
    state.players[0].hand.push(card("Spike Trap"));
    play(&mut state, Action::AvatarPlaySite { hand_idx: 0, sq: 6 });
    let id = veteran(&mut state, "Brown Bears", 1, 6);
    let spring = Action::SpringTrap {
        sq: 6,
        target_sq: None,
        target_unit: Some(id),
    };
    assert!(state.actions(Player::P0).contains(&spring));
    conjure_artifact_for(&mut state, "Blightstone", 0, 6, Region::Surface, None);
    let mana = state.available_mana(0);
    assert!(!state.actions(Player::P0).contains(&spring));
    assert!(state.apply(Player::P0, spring).is_err());
    assert_eq!(state.sites[6].unwrap().face_down, Some(card("Spike Trap")));
    assert_eq!(state.available_mana(0), mana);
    assert_eq!(unit(&state, id).damage, 0);
}

#[test]
fn silencing_vindictive_nation_with_fields_still_triggers_the_life_loss() {
    for seat in 0..2 {
        let mut state = realm();
        state.active_player = seat;
        let (origin, destination, target) = if seat == 0 { (2, 7, 12) } else { (17, 12, 7) };
        state.players[usize::from(seat)]
            .hand
            .push(card("Fields of Phyxis"));
        site(&mut state, "Valley", seat, origin);
        site(&mut state, "Vindictive Nation", 1 - seat, target);
        state.sites[usize::from(destination)] = None;
        assert!(!state.site_is_silenced(target));
        play(
            &mut state,
            Action::AvatarPlaySite {
                hand_idx: 0,
                sq: destination,
            },
        );
        assert!(state.site_is_silenced(target));
        assert_eq!(state.avatar_of(seat).unwrap().life, 19);
    }
}

// Codex, Summoning Sickness and Tap. Fae City uses a Faerie as a cost
// even though the site owns the ability.
#[test]
fn a_faerie_cannot_pay_fae_citys_cost_on_its_first_turn_without_charge() {
    use sorcery_engine::engine::{CardinalDirection, SiteTarget};
    for charged in [true, false] {
        let mut state = realm();
        site(&mut state, "Fae City", 0, 6);
        let victim = veteran(&mut state, "Brown Bears", 1, 7);
        state.players[0].hand.push(card("Tooth Faeries"));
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
            .find(|u| u.card == card("Tooth Faeries"))
            .unwrap()
            .id;
        if charged {
            cast(&mut state, "Charge", Some(6), Some(unit_id));
        }
        let shot = Action::ActivateSite {
            sq: 6,
            target: SiteTarget::Aim {
                unit_id,
                direction: CardinalDirection::East,
            },
        };
        assert_eq!(state.actions(Player::P0).contains(&shot), charged);
        assert_eq!(state.apply(Player::P0, shot).is_ok(), charged);
        assert_eq!(unit(&state, unit_id).tapped, charged);
        assert_eq!(unit(&state, victim).damage, i16::from(charged));
    }
}

// Codex, Tap, Summoning Sickness and Stealth. Gargantula's FAQ
// calls releasing a cocoon an activated ability of the rescuer.
#[test]
fn freeing_a_cocoon_needs_an_eligible_tap_and_exposes_the_rescuer() {
    use sorcery_engine::engine::Restraint;
    let mut state = realm();
    let unit_id = veteran(&mut state, "Foot Soldier", 1, 6);
    state.players[0].hand.push(card("Gargantula"));
    play(
        &mut state,
        Action::CastMinion {
            hand_idx: 0,
            sq: 6,
            region: Region::Surface,
        },
    );
    play(
        &mut state,
        Action::ChooseEntity {
            entity_id: Some(unit_id),
        },
    );
    let source_id = state
        .units
        .iter()
        .find(|u| u.card == card("Gargantula"))
        .unwrap()
        .id;
    let rescue = Action::ActivateAbility {
        source_id,
        ability: Activation::FreeCaptive {
            unit_id,
            restraint: Restraint::Cocoon,
        },
    };
    for charged in [true, false] {
        let mut branch = state.clone();
        if charged {
            cast(&mut branch, "Charge", Some(6), Some(source_id));
        }
        unit_mut(&mut branch, source_id).stealth = true;
        assert_eq!(branch.actions(Player::P0).contains(&rescue), charged);
        assert_eq!(branch.apply(Player::P0, rescue).is_ok(), charged);
        assert_eq!(unit(&branch, source_id).tapped, charged);
        assert_eq!(unit(&branch, source_id).stealth, !charged);
        assert_eq!(unit(&branch, unit_id).is_disabled(), !charged);
    }
}

// Codex, Summoning Sickness. Whether the tap ability is printed on its
// source or granted by an aura, Charge removes the same restriction.
#[test]
fn printed_and_aura_granted_tap_costs_require_charge_on_the_turn_of_entry() {
    for printed in [true, false] {
        let mut state = realm();
        let source_id =
            summon_token_at(&mut state, "Far East Assassin", 0, 6, Region::Surface).unwrap();
        let target_id = veteran(&mut state, "Ten-tonne Slug", 1, 7);
        let ability = if printed {
            conjure_artifact_for(
                &mut state,
                "All-terrain Vestments",
                0,
                6,
                Region::Surface,
                Some(source_id),
            );
            Activation::ThrowArtifact {
                artifact_id: state.artifacts[0].id,
                target_id,
            }
        } else {
            state.players[0].hand.push(card("Homecoming"));
            play(
                &mut state,
                Action::CastAura {
                    hand_idx: 0,
                    anchor_sq: 6,
                },
            );
            Activation::TapForMana
        };
        let action = Action::ActivateAbility { source_id, ability };
        for charged in [true, false] {
            let mut branch = state.clone();
            if charged {
                cast(&mut branch, "Charge", Some(6), Some(source_id));
            }
            let before = branch.available_mana(0);
            assert_eq!(branch.actions(Player::P0).contains(&action), charged, "{ability:?}");
            assert_eq!(branch.apply(Player::P0, action).is_ok(), charged);
            assert_eq!(unit(&branch, source_id).tapped, charged);
            assert_eq!(
                unit(&branch, target_id).damage,
                if charged && printed { 3 } else { 0 }
            );
            assert_eq!(
                branch.available_mana(0),
                before + u16::from(charged && !printed)
            );
        }
    }
}

// Codex, Tap and Nearby. Dhol Chants explicitly taps as an effect, so a
// just-summoned ally in any nearby part of a 2×2 footprint is eligible once.
#[test]
fn dhol_chants_can_tap_a_fresh_ally_once_at_any_nearby_corner() {
    for sq in 0..20 {
        let mut state = realm();
        avatar_mut(&mut state, 0).sq = sq;
        let unit_id = summon_token_at(&mut state, "Mountain Giant", 0, 6, Region::Surface).unwrap();
        let buried = summon_token_at(&mut state, "Cave Trolls", 0, 6, Region::Underground).unwrap();
        let enemy = veteran(&mut state, "Foot Soldier", 1, sq);
        cast(&mut state, "Dhol Chants", None, None);
        let action = Action::TapForReveal { unit_id };
        let offers = state.actions(Player::P0);
        let in_range = [6u8, 7, 11, 12]
            .into_iter()
            .any(|corner| (corner % 5).abs_diff(sq % 5) <= 1 && (corner / 5).abs_diff(sq / 5) <= 1);
        for id in [buried, enemy] {
            assert!(!offers.contains(&Action::TapForReveal { unit_id: id }));
        }
        assert_eq!(
            offers.iter().filter(|&&a| a == action).count(),
            usize::from(in_range),
            "caster at {sq}"
        );
        assert_eq!(state.apply(Player::P0, action).is_ok(), in_range);
        assert_eq!(unit(&state, unit_id).tapped, in_range);
        assert!(!state.actions(Player::P0).contains(&action));
        assert!(state.apply(Player::P0, action).is_err());
    }
}

// Codex, Storyline and Summon. Resolving Stag's Deathrite releases the
// waiting Genesis. The bridge interrupts its step before that summon returns.
#[test]
fn screamer_finishes_the_bridge_step_during_sacred_stag_settlement() {
    use sorcery_engine::effects::summon_token;
    use sorcery_engine::engine::{HandChoice, WardBearer, check_state_based_with};

    for player in [0, 1] {
        let enemy = 1 - player;
        let square = |sq: u8| if player == 0 { sq } else { 19 - sq };
        let bridge = square(11);
        let mut s = realm();
        s.active_player = player;
        site(&mut s, "Troll Bridge", player, bridge);
        s.players[usize::from(enemy)].hand.push(card("Zap!"));
        let mut summon = |name, owner, sq| {
            summon_token(&mut s, card(name), owner, square(sq), Region::Surface).unwrap()
        };
        summon("Screamer", player, 13);
        let stag = summon("Sacred Stag", player, 11);
        let lord = summon("Lord of Destruction", enemy, 12);
        unit_mut(&mut s, stag).damage = 4;
        check_state_based_with::<false, _>(
            &mut s,
            &sorcery_engine::StaticScriptRegistry::build(),
            &mut vec![],
        );

        assert_eq!(s.action_player(), player);
        assert!(!unit(&s, lord).tapped);
        play(
            &mut s,
            Action::ChooseWard {
                bearer: Some(WardBearer::Site(bridge)),
            },
        );
        assert_eq!(s.action_player(), player);
        assert!(unit(&s, lord).tapped);
        assert_eq!(unit(&s, lord).sq, square(12));
        play(
            &mut s,
            Action::ChooseUnitStep {
                unit_id: lord,
                dest: surface(bridge),
            },
        );

        assert_eq!(s.action_player(), enemy);
        assert_eq!(unit(&s, lord).sq, bridge);
        assert_eq!(unit(&s, lord).damage, 0);
        assert!(s.actions(Player::try_from(player).unwrap()).is_empty());
        for (choice, damage) in [
            (HandChoice::DeclineDiscard, 3),
            (HandChoice::Discard { hand_idx: 0 }, 0),
        ] {
            let mut end = s.clone();
            play(&mut end, Action::ChooseHandCard { choice });
            assert_eq!(unit(&end, lord).damage, damage);
            assert_eq!(unit(&end, lord).sq, bridge);
            assert_eq!(end.players[usize::from(enemy)].hand.is_empty(), damage == 0);
            assert!(end.sites[usize::from(bridge)].unwrap().ward);
            assert!(end.unit_index(stag).is_none());
            assert!(!end.has_pending_response());
            assert_eq!(end.action_player(), player);
            assert!(end.actions(Player::try_from(player).unwrap()).contains(&Action::EndTurn));
        }
    }
}
