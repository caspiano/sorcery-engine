use super::*;
use sorcery_engine::ecs::geometry::locations;
use sorcery_engine::effects::{HookKind, TraceHit};

fn step(id: u16, sq: u8) -> Action {
    Action::MoveUnit {
        unit_id: id,
        dest: surface(sq),
    }
}

fn traced(s: &mut GameState, action: Action) -> Vec<TraceHit> {
    assert!(choices(s, 0).contains(&action), "{action:?}");
    let mut trace = vec![];
    apply_action_with::<true, _>(s, 0, action, &*CARDS, &mut trace).unwrap();
    trace
}

// A Dark Alley hides its first entrant. Test one square at a time to distinguish
// retained, vacated, newly occupied and untouched portions of the two footprints.
#[test]
fn mountain_giant_enters_exactly_the_difference_of_its_footprints() {
    for dest in [2, 6, 8, 12] {
        for alley in 0..20u8 {
            let mut state = realm(0);
            let giant = minion(&mut state, "Mountain Giant", 0, 7);
            state.sites[alley as usize] = Some(Site::played(card("Dark Alley"), 0, alley));
            let after = [dest, dest + 1, dest + 5, dest + 6];
            let enters = after.contains(&alley) && ![7, 8, 12, 13].contains(&alley);
            act(&mut state, 0, step(giant, dest));
            assert_eq!(
                locations(&state, get(&state, giant))
                    .map(|l| l.sq)
                    .collect::<Vec<_>>(),
                after
            );
            assert_eq!(
                get(&state, giant).stealth,
                enters,
                "step 7 -> {dest}, Alley at {alley}"
            );
        }
    }
}

#[test]
fn vertical_steps_enter_a_location_without_entering_its_site() {
    for (from, region) in [
        (Region::Surface, Region::Underground),
        (Region::Underground, Region::Surface),
    ] {
        let mut state = realm(0);
        let id = summon_token_at(&mut state, "Sand Worm", 0, 7, from).unwrap();
        get_mut(&mut state, id).entered_turn = 1;
        state.sites[7] = Some(Site::played(card("Dark Alley"), 0, 7));
        let dest = Loc { sq: 7, region };
        let trace = traced(&mut state, Action::MoveUnit { unit_id: id, dest });
        assert_eq!(get(&state, id).region, region);
        assert!(trace.iter().any(|event| matches!(event.hook_kind,HookKind::MovementStep{mover,to} if mover==id && to==dest)));
        assert!(
            !get(&state, id).stealth,
            "a level change cannot consume the Alley"
        );
        let next = minion(&mut state, "Bosk Troll", 0, 6);
        act(&mut state, 0, step(next, 7));
        assert!(get(&state, next).stealth);
    }
}

#[test]
fn playing_an_alley_under_an_existing_unit_preserves_its_first_entry() {
    for rubble in [false, true] {
        let mut state = realm(0);
        let id = if rubble {
            let mut site = Site::played(card("Rubble"), 0, 5);
            site.is_rubble = true;
            state.sites[5] = Some(site);
            minion(&mut state, "Bosk Troll", 0, 5)
        } else {
            state.sites[5] = None;
            let id = summon_token_at(&mut state, "Phase Assassin", 0, 5, Region::Void).unwrap();
            get_mut(&mut state, id).stealth = false;
            id
        };
        state.players[0].hand.push(card("Dark Alley"));
        let trace = traced(&mut state, Action::AvatarPlaySite { hand_idx: 0, sq: 5 });
        assert!(
            !trace.iter().any(
                |event| matches!(event.hook_kind,HookKind::MovementStep{mover,..} if mover==id)
            )
        );
        assert_eq!(get(&state, id).region, Region::Surface);
        assert!(!get(&state, id).stealth);
        let next = minion(&mut state, "Bosk Troll", 0, 6);
        act(&mut state, 0, step(next, 5));
        assert!(get(&state, next).stealth);
    }
}

#[test]
fn enchantress_animating_an_aura_in_place_is_not_site_entry() {
    for alley in [6, 7, 11, 12] {
        let mut state = realm_with_avatar(0, "Enchantress");
        state.sites[alley as usize] = Some(Site::played(card("Dark Alley"), 0, alley));
        state.gain_mana(0, 8);
        state.players[0].hand = vec![card("Entangle Terrain"), card("Kythera Mechanism")];
        act(
            &mut state,
            0,
            Action::CastAura {
                hand_idx: 0,
                anchor_sq: 6,
            },
        );
        let id = state.auras[0].id;
        let unit_id = state.players[0].avatar_unit_id;
        act(
            &mut state,
            0,
            Action::CastCarriedArtifact {
                hand_idx: 0,
                unit_id,
            },
        );
        act(&mut state, 0, Action::AnimateAura { aura_id: Some(id) });
        assert!(!get(&state, id).stealth, "animation entered Alley {alley}");
        state.players[0].hand.push(card("Bosk Troll"));
        act(
            &mut state,
            0,
            Action::CastMinion {
                hand_idx: 0,
                sq: alley,
                region: Region::Surface,
            },
        );
        if choices(&state, 0).contains(&Action::AnimateAura { aura_id: None }) {
            act(&mut state, 0, Action::AnimateAura { aura_id: None });
        }
        assert!(!state.has_pending_response(), "{:?}", choices(&state, 0));
        assert!(
            state
                .units
                .iter()
                .any(|u| u.card == card("Bosk Troll") && u.sq == alley && u.stealth)
        );
    }
}

#[test]
fn summoning_from_hand_enters_the_site_without_a_move() {
    for sq in 0..10 {
        let mut state = realm(0);
        state.sites[sq as usize] = Some(Site::played(card("Dark Alley"), 0, sq));
        state.players[0].hand.push(card("Bosk Troll"));
        state.gain_mana(0, 2);
        let trace = traced(
            &mut state,
            Action::CastMinion {
                hand_idx: 0,
                sq,
                region: Region::Surface,
            },
        );
        let entrant = state
            .units
            .iter()
            .find(|u| u.card == card("Bosk Troll"))
            .unwrap();
        assert_eq!(entrant.sq, sq);
        assert!(entrant.stealth);
        assert!(!trace.iter().any(|event| matches!(
            event.hook_kind,
            HookKind::MovementStep { .. } | HookKind::Teleport { .. }
        )));
    }
}

#[test]
fn dome_of_osiros_protects_minions_at_both_levels_of_its_own_site() {
    for region in [Region::Surface, Region::Underground] {
        for sq in [6, 7] {
            let mut state = realm(0);
            state.sites[7] = Some(Site::played(card("Dome of Osiros"), 1, 7));
            let attacker_id = summon_token_at(&mut state, "Sand Worm", 0, sq, region).unwrap();
            get_mut(&mut state, attacker_id).entered_turn = 1;
            let target_id = summon_token_at(&mut state, "Sand Worm", 1, sq, region).unwrap();
            settle(&mut state);
            let attack = Action::AttackUnit {
                attacker_id,
                target_id,
            };
            assert_eq!(
                choices(&state, 0).contains(&attack),
                sq != 7,
                "{sq} {region:?}"
            );
        }
    }
}

#[test]
fn evil_presence_includes_surface_and_void_locations_across_its_footprint() {
    use sorcery_engine::cards::Keywords;
    for region in [Region::Surface, Region::Void] {
        for sq in [1, 2, 6, 7, 5, 8] {
            let mut state = realm(0);
            let affected = [1, 2, 6, 7].contains(&sq);
            state.sites[0] = Some(Site::played(card("Spire"), 0, 0));
            state.sites[3] = Some(Site::played(card("Wasteland"), 0, 3));
            if region == Region::Void {
                state.sites[sq as usize] = None;
            }
            state.gain_mana(0, 5);
            let aura = card("Evil Presence");
            let spirit = card("Wills-o'-the-Wisp");
            state.players[0].hand = vec![aura, spirit];
            act(
                &mut state,
                0,
                Action::CastAura {
                    hand_idx: 0,
                    anchor_sq: 1,
                },
            );
            act(
                &mut state,
                0,
                Action::CastMinion {
                    hand_idx: 0,
                    sq,
                    region,
                },
            );
            let unit = state.units.iter().find(|u| u.card == spirit).unwrap();
            assert_eq!(
                state.unit_keywords(unit).has(Keywords::CHARGE),
                affected,
                "Spirit summoned at {sq} in {region:?}"
            );
            assert_eq!(state.players[0].hand.contains(&aura), affected);
            assert_eq!(state.auras.is_empty(), affected);
        }
    }
}

#[test]
fn overlapping_auras_order_separate_triggers_even_in_the_void() {
    use sorcery_engine::cards::Keywords;
    let mut s = realm(0);
    s.sites[0] = Some(Site::played(card("Spire"), 0, 0));
    s.sites[3] = Some(Site::played(card("Wasteland"), 0, 3));
    s.sites[7] = None;
    s.gain_mana(0, 8);
    let aura = card("Evil Presence");
    let spirit = card("Wills-o'-the-Wisp");
    s.players[0].hand = vec![aura, aura, spirit];
    for anchor_sq in [1, 2] {
        act(
            &mut s,
            0,
            Action::CastAura {
                hand_idx: 0,
                anchor_sq,
            },
        );
    }
    let ids = [s.auras[0].id, s.auras[1].id];
    act(
        &mut s,
        0,
        Action::CastMinion {
            hand_idx: 0,
            sq: 7,
            region: Region::Void,
        },
    );
    let unit_id = s.units.iter().find(|unit| unit.card == spirit).unwrap().id;
    for aura_id in ids {
        let mut branch = s.clone();
        act(&mut branch, 0, Action::OrderSummonAura { unit_id, aura_id });
        assert!(branch.auras.is_empty());
        assert_eq!(branch.players[0].hand, [aura, aura]);
        assert!(
            branch
                .unit_keywords(get(&branch, unit_id))
                .has(Keywords::CHARGE)
        );
    }
}

#[test]
fn only_actual_movement_leaves_briar_patch() {
    use sorcery_engine::effects::kill_minion;
    for action in ["death", "stay", "blink", "step"] {
        let mut state = realm(0);
        state.sites[7] = Some(Site::played(card("Briar Patch"), 1, 7));
        state.sites[0] = Some(Site::played(card("Spire"), 0, 0));
        let id = minion(&mut state, "Bosk Troll", 0, 7);
        let trace = match action {
            "death" => {
                kill_minion(&mut state, id);
                let mut trace = vec![];
                check_state_based_with::<true, _>(&mut state, &*CARDS, &mut trace);
                assert!(state.unit_index(id).is_none());
                trace
            }
            "step" => traced(&mut state, step(id, 6)),
            _ => {
                state.players[0].hand.push(card("Blink"));
                state.gain_mana(0, 2);
                let caster_id = state.players[0].avatar_unit_id;
                act(
                    &mut state,
                    0,
                    Action::CastMagic {
                        hand_idx: 0,
                        caster_id,
                        target_unit: None,
                        target_sq: None,
                    },
                );
                let dest = surface(if action == "stay" { 7 } else { 6 });
                traced(&mut state, Action::Teleport { unit_id: id, dest })
            }
        };
        let moves = matches!(action, "step" | "blink");
        assert_eq!(
            trace.iter().any(|e| e.card == card("Briar Patch")),
            moves,
            "{action}"
        );
        if action != "death" {
            assert_eq!(get(&state, id).damage, i16::from(moves), "{action}");
        }
    }
}

#[test]
fn leaving_the_realm_ends_control_in_each_destination_zone() {
    use sorcery_engine::effects::{
        banish_minion, bounce_minion, conjure_artifact_for, kill_minion,
    };
    use sorcery_engine::engine::Activation;
    for zone in ["cemetery", "hand", "banished", "spellbook"] {
        let mut state = realm(0);
        let name = if zone == "spellbook" {
            "Sindbad"
        } else {
            "Bosk Troll"
        };
        let bearer = minion(&mut state, name, 0, 7);
        let victim = minion(&mut state, "Foot Soldier", 1, 7);
        conjure_artifact_for(
            &mut state,
            "Love Potion",
            0,
            7,
            Region::Surface,
            Some(bearer),
        );
        let source_id = state.artifacts[0].id;
        act(
            &mut state,
            0,
            Action::ActivateAbility {
                source_id,
                ability: Activation::Printed {
                    slot: 0,
                    target_sq: None,
                    target_unit: Some(victim),
                },
            },
        );
        assert_eq!(get(&state, victim).controller, 0);
        match zone {
            "hand" => bounce_minion(&mut state, bearer),
            "banished" => banish_minion(&mut state, bearer, false),
            _ => kill_minion(&mut state, bearer),
        }
        settle(&mut state);
        let p = &state.players[0];
        let destination = match zone {
            "cemetery" => &p.cemetery[..],
            "hand" => &p.hand[..],
            "banished" => &p.banished[..],
            _ => &p.spellbook[..],
        };
        assert!(
            destination.contains(&card(name)),
            "expected {name} in {zone}"
        );
        assert!(state.unit_index(bearer).is_none());
        assert_eq!(get(&state, victim).controller, 1, "{zone}");
    }
}

// A successful summon from the spellbook or either cemetery enters the
// realm. It must not produce either a step or a teleport event.
#[test]
fn entering_from_a_deck_or_cemetery_does_not_count_as_moving() {
    use sorcery_engine::engine::SearchPick;
    let no_move = |trace: &[TraceHit]| {
        assert!(!trace.iter().any(|event| matches!(
            event.hook_kind,
            HookKind::MovementStep { .. } | HookKind::Teleport { .. }
        )))
    };
    for owner in 0..=1 {
        let mut state = realm(0);
        state.sites[6] = Some(Site::played(card("Dark Alley"), 0, 6));
        for sq in 0..2 {
            state.sites[sq] = Some(Site::played(card("Spire"), 0, sq as u8));
        }
        state.players[owner].cemetery.push(card("Bosk Troll"));
        state.players[0].hand.push(card("Raise Dead"));
        let caster_id = state.players[0].avatar_unit_id;
        act(
            &mut state,
            0,
            Action::CastMagic {
                hand_idx: 0,
                caster_id,
                target_sq: None,
                target_unit: None,
            },
        );
        no_move(&traced(
            &mut state,
            Action::RaiseMinion { dest: surface(6) },
        ));
        let u = state
            .units
            .iter()
            .find(|u| u.card == card("Bosk Troll"))
            .unwrap();
        assert!(u.stealth && u.sq == 6);
        assert_eq!((u.owner, u.controller), (owner as u8, 0));
        assert!(!state.players[owner].cemetery.contains(&u.card));
    }
    let mut state = realm(0);
    for sq in 0..2 {
        state.sites[sq] = Some(Site::played(card("Active Volcano"), 0, sq as u8));
    }
    let knight = card("Brother Knight");
    state.players[0].hand.push(knight);
    state.players[0].spellbook.push(knight);
    act(
        &mut state,
        0,
        Action::CastMinion {
            hand_idx: 0,
            sq: 6,
            region: Region::Surface,
        },
    );
    act(&mut state, 0, Action::SearchSpellbook);
    no_move(&traced(
        &mut state,
        Action::ChooseFoundCard {
            card: Some(SearchPick::Spellbook(knight)),
        },
    ));
    act(&mut state, 0, Action::ChooseFoundCard { card: None });
    assert_eq!(
        state
            .units
            .iter()
            .filter(|u| u.card == knight && u.sq == 6)
            .count(),
        2
    );
    assert!(!state.players[0].spellbook.contains(&knight));
}
