//! Codex, Casting Magics and Target. The Ring of Morrigan's cast trigger
//! changes the game before a non-targeted spell can pick a recipient.
use sorcery_engine::session::Player;
use super::*;
use sorcery_engine::effects::conjure_artifact_for;
use sorcery_engine::engine::{CardinalDirection, CastSource, CemeteryCard, DeckChoice, WardBearer};

#[track_caller]
fn cast_through_ring(state: &mut GameState, name: &str, doomed: u16) {
    let caster_id = state.players[0].avatar_unit_id;
    conjure_artifact_for(
        state,
        "Ring of Morrigan",
        0,
        2,
        Region::Surface,
        Some(caster_id),
    );
    state.players[0].hand = vec![card(name)];
    let cast = Action::CastMagic {
        hand_idx: 0,
        caster_id,
        target_sq: None,
        target_unit: None,
    };
    let choices: Vec<_> = offers(state, 0)
        .into_iter()
        .filter(|a| {
            matches!(
                a,
                Action::CastMagic { caster_id: id, .. }
                    | Action::CastSpell { caster_id: id, source: CastSource::Hand(0), .. }
                    if *id == caster_id
            )
        })
        .collect();
    assert_eq!(choices, [cast], "{name}");
    play(state, cast);
    play(
        state,
        Action::ChooseTarget {
            target_id: Some(doomed),
        },
    );
    assert!(state.unit_index(doomed).is_none());
    assert!(!state.players[0].cemetery.contains(&card(name)));
    let choices = offers(state, 0);
    let view = sorcery_engine::ecs::observation::observe_for_policy(
        state,
        0u8.try_into().unwrap(),
        &*REGISTRY,
    );
    assert_eq!(view.visible_choices, choices);
    let recorded =
        sorcery_engine::ecs::observation::observe(state, 0u8.try_into().unwrap(), &*REGISTRY);
    assert_eq!(recorded.visible_choices, choices, "{name}");
    for offered in choices {
        assert_eq!(state.pending_choice_source(Player::P0, offered), Some(card(name)));
        assert_eq!(
            state.choice_purpose(offered),
            Some(sorcery_engine::engine::ChoicePurpose::ResolveSpell)
        );
    }
}

#[test]
fn bless_can_choose_another_minion_or_a_site_after_the_ring() {
    let mut state = realm(0);
    let doomed = put(&mut state, "Foot Soldier", 0, 6);
    let survivor = put(&mut state, "Bosk Troll", 0, 7);
    cast_through_ring(&mut state, "Bless", doomed);
    refused(&state, 0, Action::ChooseUnit { unit_id: doomed });
    let mut other = state.clone();
    play(&mut state, Action::ChooseUnit { unit_id: survivor });
    play(&mut other, Action::ChooseSquare { sq: Some(7) });
    assert!(unit(&state, survivor).ward && !state.sites[7].unwrap().ward);
    assert!(!unit(&other, survivor).ward && other.sites[7].unwrap().ward);
}

#[test]
fn degradation_chooses_a_surviving_mortal_after_the_ring() {
    let mut state = realm(0);
    let doomed = put(&mut state, "Foot Soldier", 0, 6);
    let survivor = put(&mut state, "Apprentice Wizard", 1, 7);
    put(&mut state, "Field Laborers", 0, 9);
    cast_through_ring(&mut state, "Degradation", doomed);
    refused(&state, 0, Action::ChooseUnit { unit_id: doomed });
    play(&mut state, Action::ChooseUnit { unit_id: survivor });
    assert_eq!(unit(&state, survivor).card, card("Foot Soldier"));
}

// Begone! FAQ. Stealth and distance do not prevent this choice.
#[test]
fn begone_can_banish_a_distant_hidden_minion_after_the_ring() {
    let mut state = realm(0);
    let doomed = put(&mut state, "Skeleton", 1, 6);
    let survivor = put(&mut state, "Skeleton", 1, 18);
    let other = put(&mut state, "Skeleton", 1, 7);
    unit_mut(&mut state, survivor).stealth = true;
    cast_through_ring(&mut state, "Begone!", doomed);
    refused(&state, 0, Action::ChooseUnit { unit_id: doomed });
    play(&mut state, Action::ChooseUnit { unit_id: survivor });
    assert!(state.unit_index(survivor).is_none());
    assert!(state.unit_index(other).is_some());
}

#[test]
fn slide_chooses_the_surviving_ally_then_the_direction() {
    let mut state = realm(0);
    let doomed = put(&mut state, "Foot Soldier", 0, 6);
    let survivor = put(&mut state, "Bosk Troll", 0, 7);
    cast_through_ring(&mut state, "Slide", doomed);
    refused(&state, 0, Action::ChooseUnit { unit_id: doomed });
    play(&mut state, Action::ChooseUnit { unit_id: survivor });
    play(
        &mut state,
        Action::ChooseDirection {
            direction: CardinalDirection::East,
        },
    );
    assert_eq!(unit(&state, survivor).sq, 9);
    assert_eq!(state.players[0].hand, [card("Bosk Troll")]);
}

#[test]
fn rescue_can_recover_the_minion_the_ring_just_killed() {
    let mut state = realm(0);
    state.players[0].hand.push(card("Field Laborers"));
    play(
        &mut state,
        Action::CastMinion {
            hand_idx: 0,
            sq: 6,
            region: Region::Surface,
        },
    );
    let doomed = state
        .units
        .iter()
        .find(|u| u.card == card("Field Laborers"))
        .unwrap()
        .id;
    unit_mut(&mut state, doomed).damage = 1;
    state.players[0].cemetery.push(card("Bosk Troll"));
    cast_through_ring(&mut state, "Rescue", doomed);
    assert_eq!(
        state.players[0].cemetery.as_slice(),
        ["Bosk Troll", "Field Laborers"].map(card)
    );
    play(
        &mut state,
        Action::ChooseCemeteryCard {
            card: Some(CemeteryCard { owner: 0, index: 1 }),
        },
    );
    assert_eq!(state.players[0].hand, [card("Field Laborers")]);
    assert_eq!(
        state.players[0].cemetery.as_slice(),
        ["Bosk Troll", "Rescue"].map(card)
    );
}

#[test]
fn unravel_chooses_a_location_within_two_steps_after_the_ring() {
    let mut state = realm(0);
    let doomed = put(&mut state, "Foot Soldier", 0, 6);
    let survivor = put(&mut state, "Skeleton", 1, 12);
    cast_through_ring(&mut state, "Unravel", doomed);
    refused(&state, 0, Action::ChooseSquare { sq: Some(17) });
    play(&mut state, Action::ChooseSquare { sq: Some(12) });
    assert!(state.unit_index(survivor).is_none());
}

#[test]
fn an_allied_site_is_chosen_on_resolution_for_summons_and_sacrifice() {
    for name in ["Four Fat Frogs", "Harvest Festival", "Ash of Effort"] {
        let mut state = realm(0);
        let doomed = put(&mut state, "Foot Soldier", 0, 6);
        state.sites[11] = Some(Site::played(card("Valley"), 1, 11));
        let townsfolk = ["Eltham Townsfolk", "Serava Townsfolk"].map(card);
        state.players[0].collection.extend(townsfolk);
        cast_through_ring(&mut state, name, doomed);
        refused(&state, 0, Action::ChooseSquare { sq: Some(11) });
        play(&mut state, Action::ChooseSquare { sq: Some(7) });
        let here = |id| {
            state
                .units
                .iter()
                .filter(|u| u.sq == 7 && u.card == id)
                .count()
        };
        match name {
            "Four Fat Frogs" => assert_eq!(here(card("Frog")), 4),
            "Harvest Festival" => assert_eq!(townsfolk.map(here), [1, 1]),
            _ => {
                assert!(state.sites[7].unwrap().is_rubble);
                assert_eq!(state.players[0].hand, [card("Valley"); 3]);
            }
        }
    }
}

// Codex, Ally. An allied Ward can be on a site. An enemy's Ward cannot be
// spent, and declining to spend a Ward leaves the center at the caster.
#[test]
fn holy_nova_can_keep_or_break_an_allied_site_ward_after_the_ring() {
    let mut state = realm(0);
    let doomed = put(&mut state, "Foot Soldier", 0, 6);
    let at_site = put(&mut state, "Greater Blood Demon", 1, 12);
    let at_caster = put(&mut state, "Greater Blood Demon", 1, 2);
    state.sites[12].as_mut().unwrap().ward = true;
    state.sites[11] = Some(Site::played(card("Valley"), 1, 11));
    state.sites[11].as_mut().unwrap().ward = true;
    cast_through_ring(&mut state, "Holy Nova", doomed);
    refused(
        &state,
        0,
        Action::ChooseWard {
            bearer: Some(WardBearer::Site(11)),
        },
    );
    let mut declined = state.clone();
    play(
        &mut state,
        Action::ChooseWard {
            bearer: Some(WardBearer::Site(12)),
        },
    );
    play(&mut declined, Action::ChooseWard { bearer: None });
    assert!(!state.sites[12].unwrap().ward);
    assert!(declined.sites[12].unwrap().ward);
    assert_eq!(unit(&state, at_site).damage, 3);
    assert_eq!(unit(&declined, at_caster).damage, 3);
}

// Codex, Magic Characteristics. A mandatory draw is still part of the
// resolving spell. The spent physical card reaches its cemetery exactly once.
#[test]
fn fade_geyser_and_necronomiconcert_resolve_after_their_declared_draw() {
    for name in ["Fade", "Geyser", "Necronomiconcert"] {
        let mut state = realm(0);
        let caster_id = state.players[0].avatar_unit_id;
        let minion = put(&mut state, "Skeleton", 0, 7);
        state.sites[7] = Some(Site::played(card("Valley"), 1, 7));
        state.players[0].hand.push(card(name));
        play(
            &mut state,
            Action::CastMagic {
                hand_idx: 0,
                caster_id,
                target_sq: (name == "Geyser").then_some(7),
                target_unit: (name == "Fade").then_some(minion),
            },
        );
        assert!(
            offers(&state, 0).contains(&Action::DeclareDrawSplit { sites: 0 }),
            "{name}"
        );
        assert!(state.players[0].hand.is_empty());
        assert!(state.players[0].cemetery.is_empty(), "{name}");
        play(&mut state, Action::DeclareDrawSplit { sites: 0 });
        assert!(state.players[0].cemetery.is_empty(), "{name}");
        play(
            &mut state,
            Action::DrawChoice {
                deck: DeckChoice::Spellbook,
            },
        );
        assert_eq!(state.players[0].hand, [card("Bosk Troll")]);
        assert_eq!(state.players[0].cemetery.as_slice(), [card(name)]);
    }
}

// Codex, Sacrifice. A sacrifice overrides all destruction prevention.
#[test]
fn ash_of_effort_sacrifices_even_a_protected_site() {
    for protection in ["Ward", "Bluecap Knockers"] {
        let mut state = realm(0);
        state.sites[6] = Some(Site::played(card("Valley"), 0, 6));
        if protection == "Ward" {
            state.sites[6].as_mut().unwrap().ward = true;
        } else {
            put(&mut state, "Bluecap Knockers", 0, 6);
        }
        let caster_id = state.players[0].avatar_unit_id;
        state.players[0].hand.push(card("Ash of Effort"));
        play(
            &mut state,
            Action::CastMagic {
                hand_idx: 0,
                caster_id,
                target_sq: Some(6),
                target_unit: None,
            },
        );
        assert!(state.sites[6].unwrap().is_rubble, "{protection}");
        assert!(state.players[0].cemetery.contains(&card("Valley")));
        assert_eq!(state.players[0].hand, [card("Valley"); 3]);
    }
}

#[test]
fn bone_spear_chooses_the_undead_to_sacrifice_after_the_ring() {
    let mut state = realm(0);
    let doomed = put(&mut state, "Skeleton", 0, 6);
    let survivor = put(&mut state, "Skeleton", 0, 7);
    let other = put(&mut state, "Skeleton", 0, 8);
    let victim = put(&mut state, "Sir Perceval", 1, 9);
    cast_through_ring(&mut state, "Bone Spear", doomed);
    refused(&state, 0, Action::ChooseUnit { unit_id: doomed });
    play(&mut state, Action::ChooseUnit { unit_id: other });
    play(
        &mut state,
        Action::ChooseDirection {
            direction: CardinalDirection::East,
        },
    );
    assert_eq!(unit(&state, victim).damage, 3);
    assert!(state.unit_index(survivor).is_some());
    assert!(state.unit_index(other).is_none());
}

// Wave of Eviction FAQ. Choose the direction on resolution, starting at
// an allied water site. Compare the resulting locations for every available
// line or rotation, with a single allied water site in the middle.
#[test]
fn non_targeted_movement_chooses_its_geometry_after_the_ring() {
    for name in ["Wave of Eviction", "Whirlwind", "Windblast"] {
        let mut state = realm(0);
        let doomed = put(&mut state, "Foot Soldier", 0, 6);
        let survivor = put(&mut state, "Bosk Troll", 1, 7);
        for sq in [3, 11, 15, 19] {
            state.sites[sq] = Some(Site::played(card("Valley"), 0, sq as u8));
        }
        cast_through_ring(&mut state, name, doomed);
        let choices = offers(&state, 0);
        assert_eq!(
            choices.len(),
            if name == "Whirlwind" { 24 } else { 4 },
            "{name}"
        );
        let mut dest = std::collections::BTreeSet::new();
        for choice in choices {
            let mut branch = state.clone();
            play(&mut branch, choice);
            assert!(branch.players[0].cemetery.contains(&card(name)));
            dest.insert(unit(&branch, survivor).sq);
        }
        let expected = match name {
            "Whirlwind" => vec![2, 6, 7, 8, 12],
            "Wave of Eviction" => vec![2, 5, 9, 17],
            _ => vec![2, 6, 8, 12],
        };
        assert_eq!(dest.into_iter().collect::<Vec<_>>(), expected, "{name}");
    }
}

// The same location effect with an explicit target must be declared at cast.
#[test]
fn merlins_tower_declares_the_location_for_exorcism_and_mortality() {
    for (name, victim) in [("Exorcism", "Skeleton"), ("Mortality", "Field Laborers")] {
        let mut state = realm(0);
        state.sites[6] = None;
        state.players[0].hand = vec![card("Merlin's Tower"), card(name)];
        play(&mut state, Action::AvatarPlaySite { hand_idx: 0, sq: 6 });
        let doomed = put(&mut state, victim, 1, 11);
        let witness = put(&mut state, victim, 1, 12);
        let cast = |target_sq| Action::CastSiteMagic {
            hand_idx: 0,
            sq: 6,
            region: Region::Surface,
            target_sq,
        };
        refused(&state, 0, cast(None));
        play(&mut state, cast(Some(11)));
        assert!(state.unit_index(doomed).is_none(), "{name}");
        assert!(state.unit_index(witness).is_some(), "{name}");
    }
}

#[test]
fn merlins_tower_chooses_each_unravel_location_independently_of_the_orb() {
    let mut state = realm(0);
    state.sites[6] = None;
    state.players[0].hand = vec![card("Merlin's Tower"), card("Unravel")];
    play(&mut state, Action::AvatarPlaySite { hand_idx: 0, sq: 6 });
    let first = put(&mut state, "Skeleton", 1, 12);
    let second = put(&mut state, "Skeleton", 1, 11);
    conjure_artifact_for(
        &mut state,
        "Orb of Ba'al Berith",
        0,
        7,
        Region::Surface,
        None,
    );
    let cast = |target_sq| Action::CastSiteMagic {
        hand_idx: 0,
        sq: 6,
        region: Region::Surface,
        target_sq,
    };
    refused(&state, 0, cast(Some(11)));
    play(&mut state, cast(None));
    play(&mut state, Action::ChooseSquare { sq: Some(12) });
    assert!(state.unit_index(first).is_none());
    assert!(state.unit_index(second).is_some());
    assert!(!state.players[0].cemetery.contains(&card("Unravel")));
    play(&mut state, Action::ChooseSquare { sq: Some(11) });
    assert!(state.unit_index(second).is_none());
    assert_eq!(
        state.players[0]
            .cemetery
            .iter()
            .filter(|&&id| id == card("Unravel"))
            .count(),
        1
    );
}

// Codex, Magic Characteristics. An interrupted push is still the paid
// spell. The physical card is unavailable during each nested decision.
#[test]
fn windblast_stays_on_the_storyline_while_each_pseudopod_is_chosen() {
    use sorcery_engine::engine::{CastTarget, MovementTarget};
    let mut state = realm(0);
    let caster_id = state.players[0].avatar_unit_id;
    let spell = card("Windblast");
    state.players[0].hand.push(spell);
    let ids = [6, 11].map(|sq| {
        let id = put(&mut state, "Megamoeba", 1, sq);
        sorcery_engine::effects::move_unit_to(&mut state, id, sq + 2, Region::Surface);
        (id, sq)
    });
    play(
        &mut state,
        Action::CastSpell {
            source: CastSource::Hand(0),
            caster_id,
            target: CastTarget::Movement(MovementTarget::Direction(CardinalDirection::East)),
        },
    );
    for (unit_id, sq) in ids {
        let choice = Action::ChooseStepOrigin {
            unit_id,
            from: surface(sq),
            dest: surface(sq + 1),
        };
        assert_eq!(state.pending_choice_source(Player::P0, choice), Some(spell));
        assert!(state.players[0].hand.is_empty());
        assert!(!state.players[0].cemetery.contains(&spell));
        play(&mut state, choice);
    }
    assert_eq!(state.players[0].cemetery.as_slice(), [spell]);
}

#[test]
fn wave_of_eviction_waits_for_the_vaults_draw_even_when_it_ends_the_game() {
    use sorcery_engine::engine::{CastTarget, MovementTarget};
    for terminal in [false, true] {
        let mut state = realm(0);
        let caster_id = state.players[0].avatar_unit_id;
        let enemy = state.players[1].avatar_unit_id;
        unit_mut(&mut state, caster_id).sq = 5;
        unit_mut(&mut state, enemy).sq = 2;
        state.sites[0] = Some(Site::played(card("Pond"), 0, 0));
        state.sites[3] = Some(Site::played(card("Vaults of Zul"), 0, 3));
        if terminal {
            state.players[1].atlas.clear();
        }
        let spell = card("Wave of Eviction");
        state.players[0].hand.push(spell);
        play(
            &mut state,
            Action::CastSpell {
                source: CastSource::Hand(0),
                caster_id,
                target: CastTarget::Movement(MovementTarget::Line {
                    origin: 0,
                    direction: CardinalDirection::East,
                }),
            },
        );
        assert_eq!(unit(&state, enemy).sq, 3);
        assert!(state.players[0].hand.is_empty());
        assert!(!state.players[0].cemetery.contains(&spell));
        play(&mut state, Action::DeclareDrawSplit { sites: 1 });
        play(
            &mut state,
            Action::DrawChoice {
                deck: DeckChoice::Atlas,
            },
        );
        if terminal {
            assert_eq!(state.phase, Phase::Over);
            assert_eq!(unit(&state, enemy).sq, 3);
        } else {
            for _ in 0..2 {
                assert!(!state.players[0].cemetery.contains(&spell));
                play(
                    &mut state,
                    Action::DrawChoice {
                        deck: DeckChoice::Spellbook,
                    },
                );
            }
            assert_eq!(unit(&state, enemy).sq, 4);
        }
        assert_eq!(state.players[0].cemetery.as_slice(), [spell]);
    }
}
