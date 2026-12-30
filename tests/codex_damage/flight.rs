use super::*;
use sorcery_engine::cards::Keywords;
use sorcery_engine::engine::Activation;
use sorcery_engine::grid::{Border, CardinalDirection, bit};
use sorcery_engine::state::Aura;

fn fly(avatar: u16, id: u16) -> Action {
    Action::ActivateAbility {
        source_id: avatar,
        ability: Activation::Printed {
            slot: 0,
            target_sq: Some(11),
            target_unit: Some(id),
        },
    }
}

fn thorn_wall(state: &mut GameState) {
    let id = state.alloc_id();
    state.auras.push(Aura {
        id,
        card: card("Wall of Brambles"),
        owner: 1,
        controller: 1,
        sq_mask: bit(6) | bit(11),
        entered_turn: 1,
        entered_at: 1,
        animation: None,
        copied_from: None,
        mesmerism: None,
        border: Some(Border {
            square: 6,
            direction: CardinalDirection::North,
        }),
    });
}

fn flyer(impairment: &str) -> (GameState, u16, u16) {
    let mut state = realm_with_avatar(0, "Avatar of Air");
    let avatar = state.players[0].avatar_unit_id;
    get_mut(&mut state, avatar).sq = 6;
    state.sites[6] = Some(Site::played(card("Windmill"), 0, 6));
    let id = minion(&mut state, "Bosk Troll", 0, 6);
    match impairment {
        "disabled" => get_mut(&mut state, id).disabled = true,
        "silenced" => get_mut(&mut state, id).silenced = true,
        "baron" => {
            minion(&mut state, "Sky Baron", 1, 18);
        }
        _ => {}
    }
    (state, avatar, id)
}

#[test]
fn forced_flight_crosses_ground_barriers_without_granting_airborne() {
    for impairment in ["none", "disabled", "silenced", "baron"] {
        for obstacle in ["Perilous Bridge", "Great Wall", "Wall of Brambles"] {
            let (mut s, avatar, id) = flyer(impairment);
            match obstacle {
                "Perilous Bridge" => s.sites[6] = Some(Site::played(card(obstacle), 0, 6)),
                "Great Wall" => s.sites[11] = Some(Site::played(card(obstacle), 1, 11)),
                _ => thorn_wall(&mut s),
            }
            let ground = Action::MoveUnit {
                unit_id: id,
                dest: surface(11),
            };
            if impairment == "none" {
                if obstacle == "Wall of Brambles" {
                    let mut walk = s.clone();
                    act(&mut walk, 0, ground);
                    assert_eq!(get(&walk, id).damage, 2);
                } else {
                    assert!(!choices(&s, 0).contains(&ground));
                }
            }
            act(&mut s, 0, fly(avatar, id));
            let unit = get(&s, id);
            assert_eq!(
                (unit.sq, unit.damage),
                (11, 0),
                "{obstacle} with {impairment}"
            );
            assert!(!s.unit_keywords(unit).has(Keywords::AIRBORNE));
        }
    }
}

#[test]
fn a_flight_over_brambles_still_lands_in_bottomless_pit() {
    for impairment in ["none", "disabled", "silenced", "baron"] {
        let (mut s, avatar, id) = flyer(impairment);
        s.sites[11] = Some(Site::played(card("Bottomless Pit"), 1, 11));
        thorn_wall(&mut s);
        act(&mut s, 0, fly(avatar, id));
        assert!(s.unit_index(id).is_none(), "{impairment}");
        assert!(s.players[0].cemetery.contains(&card("Bosk Troll")));
    }
}

#[test]
fn cloud_city_flies_its_occupants_over_a_ground_obstacle() {
    use sorcery_engine::engine::SiteTarget;
    let mut state = realm(0);
    for (sq, name) in [(6, "Cloud City"), (7, "Spire"), (8, "Spire")] {
        state.sites[sq as usize] = Some(Site::played(card(name), 0, sq));
    }
    state.sites[11] = None;
    let riders = ["Bosk Troll", "Pudge Butcher"].map(|name| minion(&mut state, name, 1, 6));
    thorn_wall(&mut state);
    state.auras[0].controller = 0;
    state.auras[0].owner = 0;
    act(
        &mut state,
        0,
        Action::ActivateSite {
            sq: 6,
            target: SiteTarget::Destination(11),
        },
    );
    for id in riders {
        assert_eq!((get(&state, id).sq, get(&state, id).damage), (11, 0));
        assert!(!state.unit_keywords(get(&state, id)).has(Keywords::AIRBORNE));
    }
}

#[test]
fn an_immobile_unit_can_be_flown_but_cannot_fly_itself() {
    for (name, moves) in [("Bosk Troll", true), ("Pudge Butcher", false)] {
        let mut state = realm(0);
        state.sites[0] = Some(Site::played(card("Wasteland"), 0, 0));
        let ally = minion(&mut state, name, 0, 6);
        let target = minion(&mut state, "Foot Soldier", 1, 12);
        state.players[0].hand.push(card("Harpyon Urge"));
        state.gain_mana(0, 3);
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
        if state.has_pending_response() {
            act(&mut state, 0, Action::ChooseUnit { unit_id: target });
        }
        assert_eq!(get(&state, ally).sq, if moves { 12 } else { 6 }, "{name}");
        assert_eq!(state.unit_index(target).is_none(), moves);

        let (mut air, avatar, _) = flyer("none");
        let passenger = minion(&mut air, name, 0, 6);
        act(&mut air, 0, fly(avatar, passenger));
        assert_eq!(get(&air, passenger).sq, 11);
    }
}

// Exhaust all 128 bodies of water in a 3x3 patch with opposite corners fixed.
// Build shortest footpaths by breadth, with no calls to the engine's route helpers.
fn shortest_water_paths(wet: &[u8]) -> Vec<Vec<u8>> {
    let mut paths = vec![vec![6u8]];
    while !paths.is_empty() {
        let goal: Vec<_> = paths
            .iter()
            .filter(|p| p.last() == Some(&18))
            .map(|p| p[1..].to_vec())
            .collect();
        if !goal.is_empty() {
            return goal;
        }
        let mut next = vec![];
        for p in paths {
            let from = *p.last().unwrap();
            for &sq in wet {
                if !p.contains(&sq)
                    && (sq % 5).abs_diff(from % 5) + (sq / 5).abs_diff(from / 5) == 1
                {
                    let mut extended = p.clone();
                    extended.push(sq);
                    next.push(extended);
                }
            }
        }
        paths = next;
    }
    vec![]
}

#[test]
fn every_tied_shortest_shark_route_is_a_choice_for_the_sharks_controller() {
    use sorcery_engine::movement::MovePath;
    for mask in 0..128 {
        let mut s = realm(0);
        let opponent = s.players[1].avatar_unit_id;
        get_mut(&mut s, opponent).sq = 4;
        let mut wet = vec![6, 18];
        for (bit, sq) in [7, 8, 11, 12, 13, 16, 17].into_iter().enumerate() {
            if mask & (1 << bit) != 0 {
                wet.push(sq);
            }
        }
        for &sq in &wet {
            s.sites[sq as usize] = Some(Site::played(card("Stream"), 0, sq));
        }
        let shark = minion(&mut s, "Giant Shark", 1, 6);
        let visitor = minion(&mut s, "Foot Soldier", 0, 19);
        let expected = shortest_water_paths(&wet);
        act(
            &mut s,
            0,
            Action::MoveUnit {
                unit_id: visitor,
                dest: surface(18),
            },
        );
        if expected.is_empty() {
            assert_eq!(get(&s, shark).sq, 6);
            assert_eq!(get(&s, visitor).sq, 18);
            continue;
        }
        let finish = |s: &GameState| {
            assert_eq!(get(s, shark).sq, 18, "{wet:?}");
            assert!(s.unit_index(visitor).is_none());
        };
        if expected.len() == 1 && !s.has_pending_response() {
            finish(&s);
            continue;
        }
        let offered = choices(&s, 1);
        assert_eq!(s.action_player(), 1);
        assert_eq!(offered.len(), expected.len(), "{wet:?}");
        for path in expected {
            let steps = path.into_iter().map(surface).collect::<Vec<_>>();
            let action = Action::Pursue {
                source_id: shark,
                path: MovePath::from_steps(&steps).unwrap(),
            };
            assert!(offered.contains(&action), "{wet:?} missing {steps:?}");
            let mut branch = s.clone();
            act(&mut branch, 1, action);
            finish(&branch);
        }
    }
}

// §§107.4 and 115.3. The shooter may be immobile. Every leg of the drag
// is forced and arrives before the optional strike.
#[test]
fn grapple_shot_drags_an_immobile_shooter_without_own_steps() {
    use sorcery_engine::effects::HookKind;
    for (start, end, direction) in [
        (5, 9, CardinalDirection::East),
        (14, 10, CardinalDirection::West),
    ] {
        let mut s = realm(0);
        s.sites[0] = Some(Site::played(card("Spire"), 0, 0));
        let shooter = minion(&mut s, "Pudge Butcher", 0, start);
        let victim = minion(&mut s, "Foot Soldier", 1, end);
        assert!(s.unit_keywords(get(&s, shooter)).has(Keywords::IMMOBILE));
        cast_unbound(&mut s, "Grapple Shot");
        act(&mut s, 0, Action::ChooseUnit { unit_id: shooter });
        let mut trace = vec![];
        apply_action_with::<true, _>(
            &mut s,
            0,
            Action::ChooseDirection { direction },
            &*CARDS,
            &mut trace,
        )
        .unwrap();
        assert_eq!(get(&s, shooter).sq, end);
        assert_eq!(
            trace
                .iter()
                .filter(
                    |hit| matches!(hit.hook_kind, HookKind::ForcedStep { mover, .. } if mover == shooter)
                )
                .count(),
            4
        );
        assert!(!trace.iter().any(
            |hit| matches!(hit.hook_kind, HookKind::MovementStep { mover, .. } if mover == shooter)
        ));
        for strike in [false, true] {
            let mut branch = s.clone();
            act(
                &mut branch,
                0,
                Action::ChooseTarget {
                    target_id: strike.then_some(victim),
                },
            );
            assert_eq!(branch.unit_index(victim).is_none(), strike);
        }
    }
}

// §104. Both piercing spells pass over a protected front unit, including
// at an adjacent location. Traversing that square costs Ice Lance distance.
#[test]
fn piercing_projectiles_count_a_location_even_when_they_fly_over_its_unit() {
    use sorcery_engine::engine::DamageOrigin;
    for spell in ["Heat Ray", "Ice Lance"] {
        for source in ["Crawler", "Crawling Congregation"] {
            for disabled in [false, true] {
                let mut s = realm(0);
                for (i, name) in ["Wasteland", "Wasteland", "Pond", "Pond"]
                    .iter()
                    .enumerate()
                {
                    s.sites[i] = Some(Site::played(card(name), 0, i as u8));
                }
                let avatar = s.players[0].avatar_unit_id;
                get_mut(&mut s, avatar).sq = 5;
                let (front, host) = if source == "Crawler" {
                    let id = minion(&mut s, source, 1, 6);
                    (id, id)
                } else {
                    (
                        minion(&mut s, "Bosk Troll", 1, 6),
                        minion(&mut s, source, 1, 11),
                    )
                };
                get_mut(&mut s, front).power_mod = 6;
                let back = minion(&mut s, "Bosk Troll", 1, 7);
                if disabled {
                    let sq = get(&s, host).sq;
                    summon_token_at(&mut s, "Root Spider", 0, sq, Region::Underground).unwrap();
                }
                settle(&mut s);
                assert_eq!(get(&s, host).is_disabled(), disabled);
                cast_unbound(&mut s, spell);
                act(
                    &mut s,
                    0,
                    Action::ChooseDirection {
                        direction: CardinalDirection::East,
                    },
                );
                if spell == "Ice Lance" {
                    for _ in 0..=usize::from(disabled) {
                        act(
                            &mut s,
                            0,
                            Action::ChooseDamage {
                                origin: DamageOrigin::Projectile,
                                deal: true,
                            },
                        );
                    }
                }
                assert!(!s.has_pending_response());
                assert_eq!(
                    get(&s, front).damage,
                    if disabled { 2 } else { 0 },
                    "{spell} {source}"
                );
                assert_eq!(
                    get(&s, back).damage,
                    if spell == "Ice Lance" { 1 } else { 2 },
                    "{spell} {source}"
                );
                assert_eq!(
                    s.players[0]
                        .cemetery
                        .iter()
                        .filter(|&&c| c == card(spell))
                        .count(),
                    1
                );
            }
        }
    }
}

// §144. "Can leap" permits the normal step and the leap over the same
// site. Neither option obliges the unit to activate its movement.
#[test]
fn felbog_can_stop_short_or_leap_over_the_same_site() {
    for player in 0..=1 {
        for (start, adjacent, across) in [(7, 6, 5), (7, 8, 9), (7, 12, 17), (12, 7, 2)] {
            let mut state = realm(player);
            let unit_id = minion(&mut state, "Felbog Frog Men", player, start);
            let offered = choices(&state, player);
            assert!(offered.contains(&Action::EndTurn));
            for sq in [adjacent, across] {
                let mut branch = state.clone();
                act(
                    &mut branch,
                    player,
                    Action::MoveUnit {
                        unit_id,
                        dest: surface(sq),
                    },
                );
                assert_eq!(get(&branch, unit_id).sq, sq);
                assert!(get(&branch, unit_id).tapped);
            }
        }
    }
}
