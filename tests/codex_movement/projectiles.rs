use sorcery_engine::session::Player;
use super::*;
use proptest::prelude::*;
use sorcery_engine::effects::HookKind;
use sorcery_engine::engine::{
    CardinalDirection::{self, *},
    apply_action_with,
};
use sorcery_engine::grid::Region::Underground;

fn shoot(unit_id: u16, direction: CardinalDirection) -> Action {
    Action::ShootRanged { unit_id, direction }
}

fn row(state: &mut GameState) {
    for sq in 0..20 {
        site(state, sq, 1, "Valley");
    }
    for sq in [0, 1, 2] {
        site(state, sq, 0, "Wasteland");
    }
}

// Codex, Projectile and Ranged. An independent line scan uses row and column
// arithmetic, first checking the origin itself. Include joined edges and a
// variety of friend, foe, Stealth, subsurface and void blockers.
proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: None,
        rng_seed: proptest::test_runner::RngSeed::Fixed(192),
        ..ProptestConfig::default()
    })]
    #[test]
    fn a_ranged_hit_matches_a_cardinal_scan_of_the_current_region(
        start in 0u8..20, facing in 0usize..4, wrap in any::<bool>(),
        cells in prop::array::uniform5(0u8..7), hills in any::<bool>(),
    ) {
        let mut s = realm();
        s.magellan_wrap = wrap;
        let (direction,dx,dy) = [(North,0,1),(East,1,0),(South,0,-1),(West,-1,0)][facing];
        let (mut x,mut y) = (i16::from(start % 5),i16::from(start / 5));
        let avatar = s.players[0].avatar_unit_id;
        let other = s.players[1].avatar_unit_id;
        unit_mut(&mut s,avatar).sq = start;
        unit_mut(&mut s,other).sq = (start % 5 + 1) % 5 + ((start / 5 + 1) % 4)*5;
        if hills {site(&mut s,start,0,"Vantage Hills");}
        let archer = put(&mut s,"Bosk Troll",0,surface(start));
        artifact(&mut s,"Fail-not Bow",0,surface(start),Some(archer));
        let mut occupants = vec![];
        let mut expected = None;
        let mut blocked = false;
        for (distance,cell) in cells.into_iter().enumerate() {
            let sq = (y*5+x) as u8;
            if distance>0 && sq==start {break;}
            match cell {
                0 => (),
                1 if distance>0 => {
                    s.sites[usize::from(sq)] = None;
                    blocked = true;
                }
                _ => {
                    let player = u8::from(cell != 2);
                    let at = if cell == 4 {
                        if distance > 0 || !hills {site(&mut s,sq,0,"Valley");}
                        Loc {sq,region:Underground}
                    } else {surface(sq)};
                    let victim = put(&mut s,if cell == 4 {"Cave Trolls"} else {"Ten-tonne Slug"},player,at);
                    if cell == 3 {unit_mut(&mut s,victim).stealth = true;}
                    occupants.push(victim);
                    if !blocked && distance <= 3 + usize::from(hills) && (distance>0 || player==1)
                        && cell != 3 && cell != 4 {
                        expected.get_or_insert(victim);
                    }
                }
            }
            x+=dx;
            y+=dy;
            if wrap {
                x=x.rem_euclid(5);
                y=y.rem_euclid(4);
            } else if !(0..5).contains(&x) || !(0..4).contains(&y) {break;}
        }
        act(&mut s,0,shoot(archer,direction));
        prop_assert!(unit(&s,archer).tapped);
        prop_assert_eq!(unit(&s,archer).damage,0);
        for id in occupants {
            prop_assert_eq!(unit(&s,id).damage,if Some(id)==expected {3} else {0},"victim {}",id);
        }
    }
}

#[test]
fn extra_ranged_grants_use_the_longest_range_and_explicit_bonuses_add() {
    for grants in [
        &["Peacemaker Arbalest"][..],
        &["Peacemaker Arbalest", "Peacemaker Arbalest"],
        &["Fail-not Bow"],
        &["Fail-not Bow", "Fail-not Bow"],
        &["Peacemaker Arbalest", "Fail-not Bow"],
        &["Fail-not Bow", "Peacemaker Arbalest"],
    ] {
        for hills in [false, true] {
            let range = if grants.contains(&"Fail-not Bow") {
                3
            } else {
                1
            } + u8::from(hills);
            for distance in 1..=4 {
                let mut s = realm();
                let bearer = put(&mut s, "Bosk Troll", 0, surface(5));
                for name in grants {
                    artifact(&mut s, name, 0, surface(5), Some(bearer));
                }
                if hills {
                    site(&mut s, 5, 0, "Vantage Hills");
                }
                let victim = put(&mut s, "Bosk Troll", 1, surface(5 + distance));
                unit_mut(&mut s, victim).power_mod = 8;
                let power = s.unit_attack(unit(&s, bearer));
                assert!(power > 0);
                act(&mut s, 0, shoot(bearer, East));
                assert_eq!(
                    unit(&s, victim).damage,
                    if distance <= range { power } else { 0 },
                    "grants {grants:?}, hills {hills}, distance {distance}"
                );
                assert_eq!(unit(&s, bearer).damage, 0);
            }
        }
    }
}

#[test]
fn a_ranged_strike_breaks_a_lance_but_a_shot_over_empty_sites_does_not() {
    for hit in [true, false] {
        let mut s = realm();
        row(&mut s);
        let shooter = put(&mut s, "Blue Knight", 0, surface(5));
        artifact(&mut s, "Fail-not Bow", 0, surface(5), Some(shooter));
        assert!(s.artifacts.iter().any(|a| a.card == card("Lance")));
        let target = hit.then(|| put(&mut s, "Ten-tonne Slug", 1, surface(8)));
        act(&mut s, 0, shoot(shooter, East));
        if let Some(target) = target {
            assert_eq!(unit(&s, target).damage, 4);
        }
        assert_eq!(s.artifacts.iter().any(|a| a.card == card("Lance")), !hit);
        assert_eq!(s.avatar_of(1).unwrap().life, 20);
        assert!((5..=9).all(|sq| s.sites[sq].is_some_and(|site| !site.is_rubble)));
    }
}

#[test]
fn heat_ray_hits_each_giant_only_once_then_keeps_flying() {
    for (origin, direction, giant_sq, target_sq) in [
        (5, East, 6, 9),
        (9, West, 6, 5),
        (1, North, 6, 16),
        (16, South, 6, 1),
    ] {
        let mut s = realm();
        let caster = s.players[0].avatar_unit_id;
        unit_mut(&mut s, caster).sq = origin;
        let giant = put(&mut s, "Mountain Giant", 1, surface(giant_sq));
        let target = put(&mut s, "Bosk Troll", 0, surface(target_sq));
        cast_spell(&mut s, "Heat Ray");
        act(&mut s, 0, Action::ChooseDirection { direction });
        assert_eq!(unit(&s, giant).damage, 2, "direction {direction:?}");
        assert_eq!(unit(&s, target).damage, 2);
    }
}

// Codex, Projectiles That Cause Forced Movement. Magellan makes the target
// adjacent in the opposite direction. Neither the outgoing shooter nor a
// victim dragged backwards can switch to that shortcut.
#[test]
fn the_drag_follows_the_shot_even_when_the_other_way_around_is_shorter() {
    for (direction, from, to, path) in [
        (East, 6, 5, &[7, 8, 9, 5][..]),
        (North, 1, 16, &[6, 11, 16]),
    ] {
        for pulls_target in [true, false] {
            let mut s = realm();
            if direction == East {
                s.magellan_wrap = true;
            } else {
                put(&mut s, "Ruler of Thul", 0, surface(9));
            }
            let shooter = put(
                &mut s,
                if pulls_target {
                    "Pudge Butcher"
                } else {
                    "Bosk Troll"
                },
                0,
                surface(from),
            );
            let victim = put(&mut s, "Ten-tonne Slug", 1, surface(to));
            if pulls_target {
                let hook = s
                    .actions(Player::P0)
                    .into_iter()
                    .find(|action| {
                        matches!(action,
                    Action::ActivateAbility {source_id,..} if *source_id == shooter)
                    })
                    .unwrap();
                act(&mut s, 0, hook);
            } else {
                grapple(&mut s, shooter);
            }
            let mut trace = vec![];
            apply_action_with::<true, _>(
                &mut s,
                0,
                Action::ChooseDirection { direction },
                &sorcery_engine::StaticScriptRegistry::build(),
                &mut trace,
            )
            .unwrap();
            let moved = if pulls_target { victim } else { shooter };
            let steps: Vec<_> = trace
                .iter()
                .filter_map(|event| match event.hook_kind {
                    HookKind::ForcedStep { mover, to } if mover == moved => Some(to.sq),
                    _ => None,
                })
                .collect();
            let expected = if pulls_target {
                path.iter().rev().skip(1).copied().chain([from]).collect()
            } else {
                path.to_vec()
            };
            assert_eq!(steps, expected);
            assert_eq!(unit(&s, victim).sq, unit(&s, shooter).sq);
        }
    }
}

// Codex Projectile, Nearby,
// and Oversized Units. A borrowed Congregation is adjacent through its
// north-east portion. Its ally is the projectile's first ordinary impact.
#[test]
fn projectiles_skip_granted_crawlers_and_the_congregations_adjacent_allies() {
    use sorcery_engine::abilities_layer::{GrantDuration, grant_abilities};
    for name in ["Crawler", "Crawling Congregation"] {
        for borrowed in [false, true] {
            let mut s = realm();
            site(&mut s, 8, 0, "Vantage Hills");
            let archer = put(&mut s, "Hailstriker", 0, surface(8));
            let back = put(&mut s, "Wraetannis Titan", 1, surface(18));
            let (host, front) = if name == "Crawler" {
                let front = put(
                    &mut s,
                    if borrowed { "Bosk Troll" } else { name },
                    1,
                    surface(13),
                );
                (front, front)
            } else {
                let host = if borrowed {
                    put(&mut s, "Mountain Giant", 1, surface(6))
                } else {
                    put(&mut s, name, 1, surface(12))
                };
                (host, put(&mut s, "Bosk Troll", 1, surface(13)))
            };
            if borrowed {
                grant_abilities(&mut s, host, card(name), GrantDuration::Mask);
            }
            settle(&mut s);
            act(&mut s, 0, shoot(archer, North));
            assert_eq!(unit(&s, back).damage, 3, "{name}, borrowed {borrowed}");
            assert_eq!(unit(&s, front).damage, 0);
        }
    }
}
