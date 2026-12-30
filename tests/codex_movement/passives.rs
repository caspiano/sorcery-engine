//! Codex, Passive Ability and Printed Ability. A grant supplies a card's
//! printed rules without changing the identity or base power of its host.
use sorcery_engine::session::Player;
use super::*;
use sorcery_engine::abilities_layer::{GrantDuration, grant_abilities, remove_mask};
use sorcery_engine::cards::Keywords;
use sorcery_engine::effects::{EffectCtx, deal_damage_from_effect};
use sorcery_engine::engine::CardinalDirection;
use sorcery_engine::grid::Region::Underground;

fn source(state: &mut GameState, name: &str, seat: u8, sq: u8, borrowed: bool) -> u16 {
    let id = put(
        state,
        if borrowed { "Bosk Troll" } else { name },
        seat,
        surface(sq),
    );
    if borrowed {
        grant_abilities(state, id, card(name), GrantDuration::Mask);
    }
    settle(state);
    id
}

pub(super) fn reaches(state: &GameState, id: u16, sq: u8) -> bool {
    state
        .actions(Player::try_from(state.active_player).unwrap())
        .iter()
        .any(|action| match action {
            Action::MoveUnit { unit_id, dest } => *unit_id == id && *dest == surface(sq),
            Action::MoveByPath { unit_id, path, .. } => {
                *unit_id == id && path.destination() == Some(surface(sq))
            }
            _ => false,
        })
}

#[test]
fn grants_add_or_restrict_the_same_moves_as_the_printed_source_in_either_seat() {
    let mut missed = vec![];
    for (name, start, dest, allowed) in [
        ("Polar Bears", 1, 16, true),
        ("Jussi Puffins", 5, 9, true),
        ("Felbog Frog Men", 6, 8, true),
        ("Sir Pelleas", 5, 9, true),
        ("Outback Strider", 5, 9, true),
        ("East-West Dragon", 5, 9, true),
        ("Dalcean Phalanx", 6, 7, false),
        ("Sedge Crabs", 6, 11, false),
        ("Polar Explorers", 1, 16, true),
        ("Ruler of Thul", 1, 16, true),
        ("Undesirables", 6, 7, false),
        ("Maze Minotaur", 7, 8, false),
    ] {
        for seat in [0, 1] {
            let square = |sq| if seat == 0 { sq } else { 19 - sq };
            for borrowed in [false, true] {
                let mut s = realm();
                s.active_player = seat;
                for sq in 0..20 {
                    site(
                        &mut s,
                        sq,
                        seat,
                        if name == "Sir Pelleas" {
                            "Pond"
                        } else {
                            "Valley"
                        },
                    );
                }
                let (at, owner) = match name {
                    "Maze Minotaur" => (6, 1 - seat),
                    "Undesirables" => (7, seat),
                    "Ruler of Thul" => (12, seat),
                    _ => (start, seat),
                };
                let giver = source(&mut s, name, owner, square(at), borrowed);
                let mover = if matches!(
                    name,
                    "Polar Explorers" | "Ruler of Thul" | "Undesirables" | "Maze Minotaur"
                ) {
                    put(&mut s, "Foot Soldier", seat, surface(square(start)))
                } else {
                    giver
                };
                if reaches(&s, mover, square(dest)) != allowed {
                    missed.push((name, seat, borrowed));
                }
                if borrowed {
                    remove_mask(&mut s, giver);
                    settle(&mut s);
                    assert_eq!(unit(&s, giver).card, card("Bosk Troll"));
                    assert_ne!(reaches(&s, mover, square(dest)), allowed, "{name}");
                }
            }
        }
    }
    assert!(
        missed.is_empty(),
        "movement changed by source or seat: {missed:?}"
    );
}

#[test]
fn a_granted_condition_controls_allies_and_enemies_only_while_the_source_is_active() {
    let mut missed = vec![];
    for name in ["Finwife", "Sky Baron", "White Hart", "Putrid Presence"] {
        for borrowed in [false, true] {
            let mut s = realm();
            let sq = if name == "Finwife" { 16 } else { 6 };
            site(&mut s, 7, 1, "Valley");
            let enemy = put(&mut s, "Cloud Spirit", 1, surface(7));
            let ally = put(&mut s, "Foot Soldier", 0, surface(7));
            let worm = put(
                &mut s,
                "Sand Worm",
                0,
                Loc {
                    sq: 7,
                    region: Underground,
                },
            );
            let mana = s.source_mana(0);
            let id = source(&mut s, name, 0, sq, borrowed);
            for active in [true, false, true] {
                unit_mut(&mut s, id).disabled = !active;
                settle(&mut s);
                let actual = match name {
                    "Finwife" => s.source_mana(0) == mana + 2,
                    "Sky Baron" => !s.unit_keywords(unit(&s, enemy)).has(Keywords::AIRBORNE),
                    "White Hart" => !s.actions(Player::P0).contains(&Action::AttackSite {
                        attacker_id: ally,
                        sq: 7,
                    }),
                    "Putrid Presence" => s.actions(Player::P0).contains(&Action::AttackSite {
                        attacker_id: worm,
                        sq: 7,
                    }),
                    _ => unreachable!(),
                };
                if actual != active {
                    missed.push((name, borrowed, active));
                }
            }
        }
    }
    assert!(
        missed.is_empty(),
        "passive failed to switch with its source: {missed:?}"
    );
}

#[test]
fn a_granted_guide_stops_site_damage_while_active() {
    check_protection("Highgate Guide");
}

#[test]
fn a_granted_earl_rejects_ordinary_targeting_and_damage_while_active() {
    check_protection("Earl of the Ivory Towers");
}

fn check_protection(name: &str) {
    for borrowed in [false, true] {
        let mut s = realm();
        let id = source(&mut s, name, 1, 7, borrowed);
        let (target, damage) = if name == "Highgate Guide" {
            (put(&mut s, "Bosk Troll", 1, surface(6)), "Arid Desert")
        } else {
            s.players[0].hand.push(card("Zap!"));
            assert!(
                !s.actions(Player::P0).iter().any(|a| matches!(a,
                    Action::CastMagic { target_unit: Some(target), .. } if *target == id
                )),
                "borrowed {borrowed}"
            );
            (id, "Zap!")
        };
        let ctx = EffectCtx {
            source_card: card(damage),
            source_unit: None,
            controller: 0,
            sq: unit(&s, target).sq,
            region: Surface,
            target_unit: Some(target),
            target_sq: None,
        };
        deal_damage_from_effect(&mut s, &ctx, [(target, 1)]);
        assert_eq!(unit(&s, target).damage, 0, "{name} borrowed {borrowed}");
        if borrowed {
            remove_mask(&mut s, id);
            settle(&mut s);
            if name == "Earl of the Ivory Towers" {
                assert!(s.actions(Player::P0).iter().any(|a| matches!(a,
                    Action::CastMagic { target_unit: Some(target), .. } if *target == id
                )));
            }
            deal_damage_from_effect(&mut s, &ctx, [(target, 1)]);
            assert_eq!(unit(&s, target).damage, 1, "{name}");
        }
    }
}

#[test]
fn a_surface_maze_confines_the_surface_and_allows_movement_underneath() {
    for borrowed in [false, true] {
        let mut s = realm();
        for sq in [6, 7, 8] {
            site(&mut s, sq, 0, "Valley");
        }
        let under = |sq| Loc {
            sq,
            region: Underground,
        };
        let worm = put(&mut s, "Sand Worm", 0, surface(7));
        let burrower = put(&mut s, "Sand Worm", 0, under(7));
        let descend = Action::MoveUnit {
            unit_id: worm,
            dest: under(7),
        };
        let leave = Action::MoveUnit {
            unit_id: burrower,
            dest: under(8),
        };
        assert!(s.actions(Player::P0).contains(&descend));
        assert!(s.actions(Player::P0).contains(&leave));
        source(&mut s, "Maze Minotaur", 1, 6, borrowed);
        assert!(!s.actions(Player::P0).contains(&descend));
        assert!(s.apply(Player::P0, descend).is_err());
        act(&mut s, 0, leave);
        assert_eq!(unit(&s, burrower).sq, 8);
    }
}

#[test]
fn white_hart_protects_a_nearby_location_only_in_its_own_region() {
    for borrowed in [false, true] {
        let mut s = realm();
        for sq in [6, 7, 8] {
            site(&mut s, sq, 1, "Valley");
        }
        let worm = put(
            &mut s,
            "Sand Worm",
            0,
            Loc {
                sq: 7,
                region: Underground,
            },
        );
        let walker = put(&mut s, "Foot Soldier", 0, surface(7));
        put(&mut s, "Putrid Presence", 1, surface(8));
        let attack = |attacker_id| Action::AttackSite { attacker_id, sq: 7 };
        for id in [worm, walker] {
            assert!(s.actions(Player::P0).contains(&attack(id)));
        }
        source(&mut s, "White Hart", 1, 6, borrowed);
        assert!(!s.actions(Player::P0).contains(&attack(walker)));
        assert!(s.actions(Player::P0).contains(&attack(worm)));
    }
}

#[test]
fn acquired_marksmen_can_shoot_across_the_vertical_seam() {
    for borrowed in [false, true] {
        for (from, dest, direction) in [
            (1, 16, CardinalDirection::South),
            (16, 1, CardinalDirection::North),
        ] {
            let mut s = realm();
            let shooter = source(&mut s, "Sissi Marksmen", 0, from, borrowed);
            let victim = put(&mut s, "Foot Soldier", 1, surface(dest));
            act(
                &mut s,
                0,
                Action::ShootRanged {
                    unit_id: shooter,
                    direction,
                },
            );
            assert!(s.unit_index(victim).is_none(), "borrowed {borrowed}");
        }
    }
}

#[test]
fn a_borrowed_hollow_one_recovers_only_after_a_nearby_mortal_or_beast_dies() {
    for borrowed in [false, true] {
        let mut s = realm();
        let id = source(&mut s, "Hollow One", 0, 6, borrowed);
        assert!(unit(&s, id).is_disabled(), "borrowed {borrowed}");
        for (name, sq, stays) in [
            ("Foot Soldier", 9, true),
            ("Skeleton", 7, true),
            ("Foot Soldier", 7, false),
        ] {
            let victim = put(&mut s, name, 1, surface(sq));
            unit_mut(&mut s, victim).damage = 9;
            settle(&mut s);
            assert_eq!(unit(&s, id).is_disabled(), stays, "{name} at {sq}");
        }
    }
}

// Codex, Outerbound. A borrowed requirement can disable its own host.
// Check every fitting Giant, including those whose anchor is interior.
#[test]
fn outerbound_checks_all_portions_even_when_the_grant_itself_disables_the_host() {
    for anchor in (0..15).filter(|sq| sq % 5 < 4) {
        let mut s = realm();
        let id = put(&mut s, "Mountain Giant", 0, surface(anchor));
        grant_abilities(&mut s, id, card("A Yeti So Shy"), GrantDuration::Mask);
        for _ in 0..2 {
            settle(&mut s);
            assert_eq!(
                unit(&s, id).is_disabled(),
                matches!(anchor, 6 | 7),
                "anchor {anchor}"
            );
        }
        artifact(&mut s, "Magellan Globe", 1, surface(6), None);
        settle(&mut s);
        assert!(unit(&s, id).is_disabled());
        remove_mask(&mut s, id);
        settle(&mut s);
        assert!(!unit(&s, id).is_disabled());
    }
}

#[test]
fn arctic_fox_immunity_overrides_location_and_fixed_disables_until_the_grant_ends() {
    for location in [false, true] {
        let mut s = realm();
        let id = source(&mut s, "Arctic Fox", 0, 7, true);
        if location {
            put(&mut s, "Stone-gaze Gorgons", 1, surface(6));
        } else {
            unit_mut(&mut s, id).disabled = true;
        }
        settle(&mut s);
        assert!(!unit(&s, id).is_disabled(), "location {location}");
        remove_mask(&mut s, id);
        settle(&mut s);
        assert!(unit(&s, id).is_disabled());
    }
}

#[test]
fn a_granted_owl_opens_an_enemy_site_to_casting_unless_allied_entry_is_blocked() {
    let mut s = realm();
    site(&mut s, 8, 1, "Valley");
    s.players[0].hand.push(card("Bosk Troll"));
    let cast = Action::CastMinion {
        hand_idx: 0,
        sq: 8,
        region: Surface,
    };
    assert!(!s.actions(Player::P0).contains(&cast));
    source(&mut s, "Ominous Owl", 0, 8, true);
    act(&mut s.clone(), 0, cast);
    let blocker = source(&mut s, "Undesirables", 0, 8, true);
    assert!(!s.actions(Player::P0).contains(&cast));
    assert!(s.apply(Player::P0, cast).is_err());
    remove_mask(&mut s, blocker);
    settle(&mut s);
    act(&mut s, 0, cast);
}

#[test]
fn a_banished_carrier_leaves_an_immune_passenger_behind() {
    for name in ["Bosk Troll", "The Doom of Dilmun"] {
        let mut s = realm();
        let carrier = put(&mut s, "War Horse", 0, surface(7));
        let passenger = put(&mut s, name, 0, surface(7));
        let units = 1 << s.unit_index(passenger).unwrap();
        act(
            &mut s,
            0,
            Action::PickUpCargo {
                unit_id: carrier,
                units,
                artifacts: 0,
            },
        );
        assert_eq!(unit(&s, passenger).carried_by, Some(carrier));
        sorcery_engine::effects::banish_minion(&mut s, carrier, true);
        settle(&mut s);
        assert!(s.unit_index(carrier).is_none());
        if name == "Bosk Troll" {
            assert!(s.unit_index(passenger).is_none());
        } else {
            assert_eq!(unit(&s, passenger).carried_by, None);
            assert_eq!(unit(&s, passenger).sq, 7);
            assert!(!s.players[0].banished.contains(&card(name)));
        }
    }
}

#[test]
fn ward_and_lost_life_update_the_granted_keyword_and_power() {
    let mut s = realm();
    let id = source(&mut s, "Zeppelin of Zealots", 0, 7, true);
    for ward in [false, true, false] {
        unit_mut(&mut s, id).ward = ward;
        settle(&mut s);
        assert_eq!(s.unit_keywords(unit(&s, id)).has(Keywords::AIRBORNE), ward);
    }
    grant_abilities(&mut s, id, card("Enraged Familiar"), GrantDuration::Mask);
    let base = s.unit_power(unit(&s, id));
    let avatar = s.players[0].avatar_unit_id;
    sorcery_engine::effects::deal_damage_to_unit_id(&mut s, avatar, 1);
    settle(&mut s);
    assert_eq!(s.unit_power(unit(&s, id)), base + 2);
    remove_mask(&mut s, id);
    settle(&mut s);
    assert_eq!(s.unit_power(unit(&s, id)), base);
}

#[test]
fn an_allied_death_enables_both_borrowed_keywords_on_the_following_turn() {
    for borrowed in [false, true] {
        let mut s = realm();
        let id = source(&mut s, "Avenging Angel", 0, 7, borrowed);
        let relevant = Keywords::LETHAL | Keywords::CHARGE;
        assert_eq!(s.unit_keywords(unit(&s, id)).0 & relevant, 0);
        s.active_player = 1;
        let ally = put(&mut s, "Foot Soldier", 0, surface(6));
        sorcery_engine::effects::kill_minion(&mut s, ally);
        settle(&mut s);
        assert!(s.unit_index(ally).is_none());
        pass_turn(&mut s);
        assert_eq!(s.unit_keywords(unit(&s, id)).0 & relevant, relevant);
    }
}

#[test]
fn the_prophets_non_strike_damage_multiplier_follows_the_granted_source() {
    let mut s = realm();
    let source = source(&mut s, "Doomsday Prophet", 0, 6, true);
    let target = put(&mut s, "Bosk Troll", 1, surface(7));
    let effect = EffectCtx {
        source_card: card("Zap!"),
        source_unit: None,
        controller: 0,
        sq: 7,
        region: Surface,
        target_unit: Some(target),
        target_sq: None,
    };
    for (active, damage) in [(true, 2), (false, 1)] {
        if !active {
            remove_mask(&mut s, source);
        }
        settle(&mut s);
        let mut sample = s.clone();
        deal_damage_from_effect(&mut sample, &effect, [(target, 1)]);
        assert_eq!(unit(&sample, target).damage, damage);
    }
}

pub(super) fn bust(state: &mut GameState, id: u16, name: &str) {
    use sorcery_engine::engine::{CastSource, CastTarget, CemeteryCard};
    state.players[0].cemetery.push(card(name));
    state.players[0].hand.push(card("The Pallid Bust"));
    let bearer = unit(state, id);
    let cast = if sorcery_engine::ecs::geometry::occupied_squares(bearer).count_ones() > 1 {
        Action::CastSpell {
            source: CastSource::Hand(0),
            caster_id: state.players[0].avatar_unit_id,
            target: CastTarget::Equip {
                unit_id: id,
                at: surface(bearer.sq),
            },
        }
    } else {
        Action::CastCarriedArtifact {
            hand_idx: 0,
            unit_id: id,
        }
    };
    act(state, 0, cast);
    act(
        state,
        0,
        Action::ChooseCemeteryCard {
            card: Some(CemeteryCard { owner: 0, index: 0 }),
        },
    );
}

#[test]
fn a_silenced_bearer_still_receives_protection_from_an_active_bust() {
    let mut s = realm();
    let id = put(&mut s, "Bosk Troll", 0, surface(7));
    bust(&mut s, id, "Earl of the Ivory Towers");
    put(&mut s, "Sister Stefánia", 1, surface(6));
    settle(&mut s);
    assert!(unit(&s, id).silenced);
    let effect = EffectCtx {
        source_card: card("Zap!"),
        source_unit: None,
        controller: 1,
        sq: 7,
        region: Surface,
        target_unit: Some(id),
        target_sq: None,
    };
    deal_damage_from_effect(&mut s, &effect, [(id, 1)]);
    assert_eq!(unit(&s, id).damage, 0);
    s.artifacts.clear();
    settle(&mut s);
    deal_damage_from_effect(&mut s, &effect, [(id, 1)]);
    assert_eq!(unit(&s, id).damage, 1);
}

// The Doom of Dilmun FAQ says sacrifice is the only way it can die.
// A temporary grant that survives damage and a Bust each confer that rule.
#[test]
fn the_doom_of_dilmun_grants_immunity_to_modification_banishment_and_ordinary_death() {
    use sorcery_engine::effects::{
        banish_minion, deal_damage_to_unit_id, kill_minion, sacrifice_minion,
    };
    for mode in ["printed", "bust", "temporary"] {
        let mut s = realm();
        let doom = "The Doom of Dilmun";
        let host = if mode == "printed" {
            doom
        } else {
            "Bosk Troll"
        };
        let id = put(&mut s, host, 0, surface(7));
        let base = s.unit_power(unit(&s, id));
        if mode == "bust" {
            bust(&mut s, id, doom);
        } else if mode == "temporary" {
            grant_abilities(&mut s, id, card(doom), GrantDuration::ThisTurn);
        }
        put(&mut s, "Wicked Witch", 1, surface(6));
        put(&mut s, "Sister Stefánia", 1, surface(8));
        settle(&mut s);
        assert!(!unit(&s, id).silenced, "{mode}");
        assert_eq!(s.unit_power(unit(&s, id)), base, "{mode}");
        for attempt in ["kill", "banish", "banish with cargo", "damage", "sacrifice"] {
            let mut sample = s.clone();
            match attempt {
                "kill" => kill_minion(&mut sample, id),
                "banish" => banish_minion(&mut sample, id, false),
                "banish with cargo" => banish_minion(&mut sample, id, true),
                "damage" => deal_damage_to_unit_id(&mut sample, id, base + 1),
                "sacrifice" => sacrifice_minion(&mut sample, id),
                _ => unreachable!(),
            }
            settle(&mut sample);
            assert_eq!(
                sample.unit_index(id).is_none(),
                attempt == "sacrifice",
                "{mode} {attempt}"
            );
            if attempt == "sacrifice" {
                assert!(sample.players[0].cemetery.contains(&card(host)));
            }
            if attempt == "damage" {
                assert_eq!(unit(&sample, id).damage, base + 1);
            }
        }
    }
}

// Codex Pick Up, Passive Ability,
// and Printed Ability. The special permission modifies the basic action.
// An external source remains active if the bearer is silenced.
#[test]
fn an_active_magpie_grant_permits_low_cost_held_items_during_basic_pickup() {
    for borrowed in [false, true] {
        let mut s = realm();
        let magpie = "Thieving Magpie";
        let id = put(
            &mut s,
            if borrowed { "Bosk Troll" } else { magpie },
            0,
            surface(7),
        );
        if borrowed {
            bust(&mut s, id, magpie);
        }
        let holder = put(&mut s, "Bosk Troll", 1, surface(7));
        for (name, held) in [
            ("Mix Aqua", true),
            ("Holy Water", true),
            ("Holy Water", false),
        ] {
            let mut board = s.clone();
            let item = artifact(&mut board, name, 1, surface(7), held.then_some(holder));
            for silenced in [false, true] {
                let mut sample = board.clone();
                if silenced {
                    cast_aura(&mut sample, "Silence", 7);
                }
                let expected = !held || (name == "Mix Aqua" && (!silenced || borrowed));
                let pickup = Action::PickUp {
                    unit_id: id,
                    artifact_id: item,
                };
                assert_eq!(
                    sample.actions(Player::P0).contains(&pickup),
                    expected,
                    "{name}, borrowed {borrowed}, silenced {silenced}"
                );
                assert_eq!(sample.apply(Player::P0, pickup).is_ok(), expected);
                let cargo = sample.artifacts.iter().find(|a| a.id == item).unwrap();
                assert_eq!(
                    cargo.carried_by,
                    if expected { Some(id) } else { Some(holder) }
                );
            }
        }
    }
}

// The same water body sets
// personal power for Anui Undine and grants power to Lord of Unland's allies.
#[test]
fn water_power_follows_every_occupied_portion_and_stops_when_the_grant_ends() {
    for name in ["Anui Undine", "Lord of Unland"] {
        for (wet, far) in [(6, 1), (7, 8), (11, 16), (12, 13)] {
            let mut s = realm();
            for sq in 0..20 {
                site(&mut s, sq, 0, "Valley");
            }
            for sq in [wet, far, 19] {
                site(&mut s, sq, 1, "Pond");
            }
            let giant = put(&mut s, "Mountain Giant", 0, surface(6));
            let ally = put(&mut s, "Foot Soldier", 0, surface(far));
            let enemy = put(&mut s, "Foot Soldier", 1, surface(far));
            let other = put(&mut s, "Foot Soldier", 0, surface(19));
            grant_abilities(&mut s, giant, card(name), GrantDuration::Mask);
            settle(&mut s);
            let power = |s: &GameState, id| s.unit_power(unit(s, id));
            assert_eq!(power(&s, giant), if name == "Anui Undine" { 10 } else { 8 });
            assert_eq!(
                power(&s, ally),
                if name == "Lord of Unland" { 2 } else { 1 },
                "{name} at {wet}"
            );
            assert_eq!((power(&s, enemy), power(&s, other)), (1, 1));
            remove_mask(&mut s, giant);
            settle(&mut s);
            assert_eq!((power(&s, giant), power(&s, ally)), (8, 1));
        }
    }
}

#[test]
fn a_borrowed_boar_gains_charge_exactly_while_either_cemetery_has_squeakers() {
    for borrowed in [false, true] {
        for pile in 0..2 {
            let mut s = realm();
            let id = source(&mut s, "Grand Old Boar", 0, 7, borrowed);
            unit_mut(&mut s, id).entered_turn = s.turn;
            for dead in [false, true, false] {
                s.players[pile].cemetery.clear();
                if dead {
                    s.players[pile].cemetery.push(card("Squeakers"));
                }
                settle(&mut s);
                assert_eq!(s.unit_keywords(unit(&s, id)).has(Keywords::CHARGE), dead);
                assert_eq!(reaches(&s, id, 8), dead);
            }
        }
    }
}

#[test]
fn a_granted_gossamer_ghost_ignores_disable_and_immobile_together() {
    for borrowed in [false, true] {
        let mut s = realm();
        let id = source(&mut s, "Gossamer Ghost", 0, 7, borrowed);
        unit_mut(&mut s, id).temp_keywords.0 |= Keywords::IMMOBILE;
        unit_mut(&mut s, id).disabled = true;
        settle(&mut s);
        assert!(!unit(&s, id).is_disabled());
        assert!(!s.unit_keywords(unit(&s, id)).has(Keywords::IMMOBILE));
        assert!(reaches(&s, id, 8));
    }
}

#[test]
fn attack_obligations_apply_to_an_active_grant_and_end_with_it() {
    for name in ["The Green Knight", "Tvinnax Berserker"] {
        for borrowed in [false, true] {
            let mut s = realm();
            let knight = name == "The Green Knight";
            let grant = source(
                &mut s,
                name,
                u8::from(knight),
                if knight { 8 } else { 7 },
                borrowed,
            );
            let other = put(
                &mut s,
                "Bosk Troll",
                u8::from(!knight),
                surface(if knight { 7 } else { 8 }),
            );
            let attacker = if knight { other } else { grant };
            let step = Action::MoveUnit {
                unit_id: attacker,
                dest: surface(8),
            };
            assert!(s.actions(Player::P0).contains(&step));
            assert!(
                !s.actions(Player::P0).contains(&Action::EndTurn),
                "{name}, borrowed {borrowed}"
            );
            assert!(s.clone().apply(Player::P0, Action::EndTurn).is_err());
            let mut walked = s.clone();
            act(&mut walked, 0, step);
            let decline = Action::ChooseMoveAttack {
                attacker_id: attacker,
                target: None,
            };
            assert!(!walked.actions(Player::P0).contains(&decline));
            assert!(walked.apply(Player::P0, decline).is_err());
            if borrowed {
                remove_mask(&mut s, grant);
            } else {
                unit_mut(&mut s, grant).disabled = true;
            }
            settle(&mut s);
            assert!(s.actions(Player::P0).contains(&Action::EndTurn));
        }
    }
}

// Codex Passive Ability and Printed Ability.
// The printed combat text of the bearer and the borrowed card coexist.
#[test]
fn attacking_and_defending_modifiers_apply_to_the_bearer_of_an_active_bust() {
    let mut failed = Vec::new();
    for (rule, foe, defending) in [
        ("Albespine Pikemen", "Bosk Troll", false),
        ("Dust Devil", "Wraetannis Titan", false),
        ("Escyllion Cyclops", "Foot Soldier", true),
        ("Intrepid Hero", "Failed Mutation", false),
    ] {
        for active in [false, true] {
            let mut s = realm();
            let avatar = s.players[0].avatar_unit_id;
            unit_mut(&mut s, avatar).sq = 0;
            let bearer = put(&mut s, "Bosk Troll", 0, surface(7));
            bust(&mut s, bearer, rule);
            if !active {
                s.artifacts.clear();
                settle(&mut s);
            }
            let enemy = put(&mut s, foe, 1, surface(7));
            let (attacker_id, target_id) = if defending {
                (enemy, bearer)
            } else {
                (bearer, enemy)
            };
            let player = u8::from(defending);
            s.active_player = player;
            act(
                &mut s,
                player,
                Action::AttackUnit {
                    attacker_id,
                    target_id,
                },
            );
            let applied = if rule == "Intrepid Hero" {
                s.unit_index(target_id).is_none()
            } else {
                s.unit_index(attacker_id)
                    .is_some_and(|i| s.units[i].damage == 0)
            };
            if applied != active {
                failed.push((rule, active));
            }
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}

#[test]
fn a_borrowed_site_attack_bonus_coexists_with_the_sources_own_combat_text() {
    for active in [false, true] {
        let mut s = realm();
        site(&mut s, 7, 1, "Valley");
        let host = put(&mut s, "Albespine Pikemen", 0, surface(0));
        bust(&mut s, host, "Boudicca");
        if !active {
            s.artifacts.clear();
            settle(&mut s);
        }
        let attacker_id = put(&mut s, "Foot Soldier", 0, surface(7));
        let avatar = s.players[1].avatar_unit_id;
        let before = unit(&s, avatar).life;
        act(&mut s, 0, Action::AttackSite { attacker_id, sq: 7 });
        assert_eq!(before - unit(&s, avatar).life, if active { 4 } else { 1 });
    }
}

// Lord of Fear FAQ. A guard can tap and move alone. The restriction
// negates that defense only when the Defend window closes.
#[test]
fn a_borrowed_defense_restriction_negates_one_guard_only_after_arrival() {
    for active in [false, true] {
        let mut s = realm();
        site(&mut s, 7, 1, "Valley");
        let host = put(&mut s, "Bosk Troll", 0, surface(0));
        bust(&mut s, host, "Lord of Fear");
        if !active {
            s.artifacts.clear();
            settle(&mut s);
        }
        let attacker_id = put(&mut s, "Foot Soldier", 0, surface(7));
        let guard = put(&mut s, "Bosk Troll", 1, surface(6));
        let avatar = s.players[1].avatar_unit_id;
        let before = unit(&s, avatar).life;
        act(&mut s, 0, Action::AttackSite { attacker_id, sq: 7 });
        let units = 1 << s.unit_index(guard).unwrap();
        act(&mut s, 1, Action::Defend { units });
        assert!(unit(&s, guard).tapped);
        assert_eq!(unit(&s, guard).sq, 7);
        assert_eq!(unit(&s, guard).damage, i16::from(!active));
        assert_eq!(before - unit(&s, avatar).life, i16::from(active));
    }
}

#[test]
fn an_oversized_threshold_suppressor_affects_all_occupied_sites_once_until_the_grant_ends() {
    let mut s = realm();
    for sq in 0..20 {
        site(
            &mut s,
            sq,
            0,
            if [6, 7, 11, 12, 19].contains(&sq) {
                "Spire"
            } else {
                "Valley"
            },
        );
    }
    let host = put(&mut s, "Mountain Giant", 0, surface(6));
    assert_eq!(s.thresholds_of(0).air, 5);
    bust(&mut s, host, "Granary Rats");
    assert_eq!(s.thresholds_of(0).air, 1);
    s.artifacts.clear();
    settle(&mut s);
    assert_eq!(s.thresholds_of(0).air, 5);
}

#[test]
fn an_active_bust_protects_its_bearers_site_from_flooding() {
    for active in [false, true] {
        let mut s = realm();
        for sq in [6, 7] {
            site(&mut s, sq, 0, "Valley");
        }
        site(&mut s, 2, 0, "Pond");
        let host = put(&mut s, "Bosk Troll", 0, surface(7));
        bust(&mut s, host, "Bluecap Knockers");
        if !active {
            s.artifacts.clear();
            settle(&mut s);
        }
        cast_spell(&mut s, "Wrath of the Sea");
        assert!(s.sites[6].unwrap().temporary_flood_at.is_some());
        assert_eq!(s.sites[7].unwrap().temporary_flood_at.is_none(), active);
    }
}

#[test]
fn a_bust_can_supply_a_damage_trigger_while_the_bearer_is_silenced() {
    use sorcery_engine::effects::deal_damage_to_unit_id;
    for silenced in [false, true] {
        let mut s = realm();
        let host = put(&mut s, "Bosk Troll", 0, surface(7));
        bust(&mut s, host, "Flagellant");
        if silenced {
            put(&mut s, "Sister Stefánia", 1, surface(6));
            settle(&mut s);
        }
        assert_eq!(unit(&s, host).silenced, silenced);
        let avatar = s.players[0].avatar_unit_id;
        deal_damage_to_unit_id(&mut s, avatar, 5);
        let before = unit(&s, avatar).life;
        deal_damage_to_unit_id(&mut s, host, 1);
        assert_eq!(unit(&s, avatar).life, before + 1);
        s.artifacts.clear();
        settle(&mut s);
        deal_damage_to_unit_id(&mut s, host, 1);
        assert_eq!(unit(&s, avatar).life, before + 1);
    }
}

// Codex Passive Ability, Printed Ability and Silenced.
// Sister Stefánia suppresses the bearer's printed text, while an active
// artifact keeps granting the ability it supplies.
fn silenced_bearer(name: &str, silenced: bool) -> (GameState, u16) {
    let mut s = realm();
    let host = put(&mut s, "Bosk Troll", 0, surface(7));
    bust(&mut s, host, name);
    if silenced {
        put(&mut s, "Sister Stefánia", 1, surface(6));
    }
    settle(&mut s);
    assert_eq!(unit(&s, host).silenced, silenced);
    (s, host)
}

#[test]
fn the_bust_supplies_movement_and_ranged_even_when_the_bearer_is_silenced() {
    let mut missed = Vec::new();
    for name in ["Dust Devil", "Sissi Marksmen", "Spire Lich"] {
        for silenced in [false, true] {
            let (mut s, host) = silenced_bearer(name, silenced);
            for active in [true, false] {
                if !active {
                    s.artifacts.clear();
                    settle(&mut s);
                }
                let has_ability = match name {
                    "Dust Devil" => s.movement_range(unit(&s, host)) == 2 && reaches(&s, host, 9),
                    _ => s.actions(Player::P0).contains(&Action::ShootRanged {
                        unit_id: host,
                        direction: CardinalDirection::East,
                    }),
                };
                if has_ability != active {
                    missed.push((name, silenced, active));
                }
            }
        }
    }
    assert!(missed.is_empty(), "{missed:?}");
}

#[test]
fn passive_power_from_a_bust_tracks_position_name_terrain_and_other_allies_under_silence() {
    let mut missed = Vec::new();
    for (name, expected) in [
        ("Spire Lich", 2),
        ("Grey Wolves", 1),
        ("Anui Undine", 2),
        ("House Arn Bannerman", 1),
    ] {
        for silenced in [false, true] {
            let (mut s, host) = silenced_bearer(name, silenced);
            let beneficiary = match name {
                "House Arn Bannerman" => put(&mut s, "Foot Soldier", 0, surface(8)),
                "Grey Wolves" => {
                    put(&mut s, "Grey Wolves", 0, surface(8));
                    host
                }
                "Anui Undine" => {
                    site(&mut s, 7, 0, "Pond");
                    site(&mut s, 2, 1, "Pond");
                    site(&mut s, 1, 0, "Valley");
                    host
                }
                _ => host,
            };
            settle(&mut s);
            let with_bust = s.unit_power(unit(&s, beneficiary));
            s.artifacts.clear();
            settle(&mut s);
            let bonus = with_bust - s.unit_power(unit(&s, beneficiary));
            if bonus != expected {
                missed.push((name, silenced, bonus));
            }
        }
    }
    assert!(missed.is_empty(), "{missed:?}");
}

#[test]
fn a_bust_granting_control_keeps_it_through_silence_and_loses_it_on_removal() {
    let mut missed = Vec::new();
    for name in ["King of the Realm", "Pied Piper of Hameln"] {
        for silenced in [false, true] {
            let (mut s, _) = silenced_bearer(name, silenced);
            let mortal = put(&mut s, "Foot Soldier", 1, surface(18));
            for active in [true, false] {
                if !active {
                    s.artifacts.clear();
                }
                settle(&mut s);
                let target = unit(&s, mortal);
                let power = if active && name == "King of the Realm" {
                    2
                } else {
                    1
                };
                if target.controller != u8::from(!active) || s.unit_power(target) != power {
                    missed.push((
                        name,
                        silenced,
                        active,
                        target.controller,
                        s.unit_power(target),
                    ));
                }
            }
        }
    }
    assert!(missed.is_empty(), "{missed:?}");
}

#[test]
fn the_bust_distinguishes_its_bearers_ward_from_wards_anywhere_in_the_realm() {
    let mut missed = Vec::new();
    for (name, personal) in [("Angel Ascendant", true), ("Faith Incarnate", false)] {
        for silenced in [false, true] {
            let (mut s, host) = silenced_bearer(name, silenced);
            s.sites[19].as_mut().unwrap().ward = true;
            for ward in [false, true, false] {
                unit_mut(&mut s, host).ward = ward;
                settle(&mut s);
                let wards = s.units.iter().filter(|u| u.ward).count()
                    + s.sites.iter().flatten().filter(|site| site.ward).count();
                let expected = if personal {
                    i16::from(ward)
                } else {
                    2 * wards as i16
                };
                let power = s.unit_power(unit(&s, host));
                let flies = s.unit_keywords(unit(&s, host)).has(Keywords::AIRBORNE);
                if power != 3 + expected || flies != (personal && ward) {
                    missed.push((name, silenced, ward, power, flies));
                }
            }
        }
    }
    assert!(missed.is_empty(), "{missed:?}");
}

#[test]
fn a_void_anchor_does_not_remove_a_giants_other_portions_from_their_body_of_water() {
    use sorcery_engine::grid::Region::Void;
    let mut s = realm();
    for sq in 0..20 {
        site(&mut s, sq, 0, "Valley");
    }
    site(&mut s, 7, 1, "Pond");
    site(&mut s, 8, 0, "Pond");
    let giant = put(&mut s, "Mountain Giant", 0, surface(7));
    unit_mut(&mut s, giant).extra_keywords.0 |= Keywords::VOIDWALK;
    let _lord = put(&mut s, "Lord of Unland", 0, surface(8));
    settle(&mut s);
    assert_eq!(s.unit_power(unit(&s, giant)), 9);
    s.sites[6] = None;
    act(
        &mut s,
        0,
        Action::MoveUnit {
            unit_id: giant,
            dest: Loc {
                sq: 6,
                region: Void,
            },
        },
    );
    settle(&mut s);
    assert_eq!(unit(&s, giant).region, Void);
    assert_eq!(s.unit_power(unit(&s, giant)), 9);
    site(&mut s, 7, 1, "Valley");
    settle(&mut s);
    assert_eq!(s.unit_power(unit(&s, giant)), 8);
}

// Codex Ongoing Effect.
// A site-based layer must be able to ask about the bearer's protection
// even when the same artifact changes the sites that determine that layer.
#[test]
fn the_bust_changes_affinity_and_terrain_while_its_bearer_is_silenced() {
    let mut missed = Vec::new();
    for name in ["Castle Servants", "Granary Rats", "Tide Naiads"] {
        for silenced in [false, true] {
            let (mut s, host) = silenced_bearer(name, silenced);
            assert_eq!(unit(&s, host).sq, 7);
            let air = s.thresholds_of(0).air;
            let wet = s.terrain_masks().water & (1 << 7) != 0;
            s.artifacts.clear();
            settle(&mut s);
            let bonus = i16::from(air) - i16::from(s.thresholds_of(0).air);
            let expected = match name {
                "Castle Servants" => 1,
                "Granary Rats" => -1,
                _ => 0,
            };
            if bonus != expected || wet != (name == "Tide Naiads") {
                missed.push((name, silenced, bonus, wet));
            }
        }
    }
    assert!(missed.is_empty(), "{missed:?}");
}

#[test]
fn an_oversized_bust_rechecks_site_protection_before_suppressing_its_own_affinity() {
    let mut s = realm();
    for sq in 0..20 {
        site(
            &mut s,
            sq,
            0,
            if [6, 7, 11, 12].contains(&sq) {
                "Spire"
            } else {
                "Valley"
            },
        );
    }
    let giant = put(&mut s, "Mountain Giant", 0, surface(6));
    bust(&mut s, giant, "Granary Rats");
    assert_eq!(s.thresholds_of(0).air, 0);
    s.sites[3] = None;
    s.players[0].hand.push(card("Humming Hummocks"));
    act(&mut s, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 3 });
    assert_eq!(s.thresholds_of(0).air, 4);
    for _ in 0..2 {
        pass_turn(&mut s);
    }
    assert_eq!(s.thresholds_of(0).air, 0);
}

// Codex Body of Water and Oversized Units.
// A hunter occupying the destination already fights without taking a step.
#[test]
fn a_shark_granted_to_a_giant_fights_at_the_occupied_water_portion() {
    let mut s = realm();
    site(&mut s, 6, 0, "Valley");
    site(&mut s, 7, 1, "Pond");
    let giant = put(&mut s, "Mountain Giant", 0, surface(6));
    bust(&mut s, giant, "Giant Shark");
    assert!(!unit(&s, giant).is_disabled());
    let victim = put(&mut s, "Foot Soldier", 1, surface(8));
    s.active_player = 1;
    act(
        &mut s,
        1,
        Action::MoveUnit {
            unit_id: victim,
            dest: surface(7),
        },
    );
    assert!(s.unit_index(victim).is_none());
    assert_eq!(unit(&s, giant).sq, 6);
    assert_eq!(unit(&s, giant).damage, 1);
}

// Codex Oversized Units.
// Control of an outer-row site is immaterial to Ruler of Thul.
#[test]
fn an_outer_row_site_still_counts_when_the_giants_anchor_is_in_the_void() {
    use sorcery_engine::grid::Region::Void;
    let mut s = realm();
    for sq in 0..20 {
        site(&mut s, sq, 1, "Valley");
    }
    put(&mut s, "Ruler of Thul", 0, surface(14));
    let giant = put(&mut s, "Mountain Giant", 0, surface(6));
    unit_mut(&mut s, giant).extra_keywords.0 |= Keywords::VOIDWALK;
    s.sites[1] = None;
    settle(&mut s);
    assert_eq!(s.unit_power(unit(&s, giant)), 8);
    act(
        &mut s,
        0,
        Action::MoveUnit {
            unit_id: giant,
            dest: Loc {
                sq: 1,
                region: Void,
            },
        },
    );
    assert_eq!(unit(&s, giant).region, Void);
    assert_eq!(s.unit_power(unit(&s, giant)), 9);
}

#[test]
fn a_granted_hunter_takes_the_shortest_water_route_to_bring_any_portion_to_the_entry() {
    let mut s = realm();
    for sq in 0..20 {
        site(&mut s, sq, 0, "Valley");
    }
    for sq in [11, 12, 13] {
        site(&mut s, sq, 1, "Pond");
    }
    let giant = put(&mut s, "Mountain Giant", 0, surface(6));
    bust(&mut s, giant, "Giant Shark");
    let victim = put(&mut s, "Foot Soldier", 1, surface(14));
    s.active_player = 1;
    act(
        &mut s,
        1,
        Action::MoveUnit {
            unit_id: victim,
            dest: surface(13),
        },
    );
    assert!(s.unit_index(victim).is_none());
    assert_eq!(unit(&s, giant).sq, 7);
    assert_eq!(unit(&s, giant).damage, 1);
}
