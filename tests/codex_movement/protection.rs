//! Codex, Protected from X. Exercise both unit effects and the named effects
//! that still apply to players, spellbooks, other cards and the game itself.
use sorcery_engine::session::Player;
use super::*;
use sorcery_engine::engine::{Activation, CardinalDirection};

fn key(s: &mut GameState, id: u16) {
    let holder = unit(s, id);
    artifact(
        s,
        "Key to the City",
        holder.controller,
        surface(holder.sq),
        Some(id),
    );
}

fn play(s: &mut GameState, name: &str) {
    s.sites[3] = None;
    s.players[0].hand.push(card(name));
    act(s, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 3 });
}

#[test]
fn remote_desert_damages_only_the_unprotected_minion() {
    let mut s = realm();
    let bearer = put(&mut s, "Bosk Troll", 1, surface(7));
    let other = put(&mut s, "Bosk Troll", 1, surface(7));
    key(&mut s, bearer);
    play(&mut s, "Remote Desert");
    act(
        &mut s,
        0,
        Action::ChooseSiteGenesisTarget {
            source_sq: 3,
            target_sq: 7,
        },
    );
    assert_eq!(unit(&s, bearer).damage, 0);
    assert_eq!(unit(&s, other).damage, 1);
}

#[test]
fn magic_protection_blocks_targeting_and_area_damage() {
    let mut s = realm();
    let bearer = put(&mut s, "Ghoul", 1, surface(7));
    let other = put(&mut s, "Ghoul", 1, surface(7));
    artifact(&mut s, "Amulet of Niniane", 1, surface(7), Some(bearer));
    s.players[0].hand.push(card("Zap!"));
    let offers = s.actions(Player::P0);
    for id in [bearer, other] {
        let offered = offers.iter().any(|a| {
            matches!(a,
            Action::CastMagic {target_unit:Some(target),..} if *target == id)
        });
        assert_eq!(offered, id == other);
    }
    let mut blast = s.clone();
    let caster_id = blast.players[0].avatar_unit_id;
    blast.players[0].hand[0] = card("Minor Explosion");
    act(
        &mut blast,
        0,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: Some(7),
            target_unit: None,
        },
    );
    assert_eq!(unit(&blast, bearer).damage, 0);
    assert!(blast.unit_index(other).is_none() || unit(&blast, other).damage > 0);
}

#[test]
fn a_ghoul_protected_from_non_units_is_not_banished_by_day_of_judgment() {
    let mut s = realm();
    let bearer = put(&mut s, "Ghoul", 0, surface(7));
    let other = put(&mut s, "Ghoul", 1, surface(7));
    artifact(&mut s, "Amulet of Niniane", 1, surface(7), Some(other));
    play(&mut s, "Humming Hummocks");
    let view = sorcery_engine::ecs::query::View::new(&s);
    assert!(
        view.effective_unit(bearer.try_into().unwrap())
            .unwrap()
            .protected_from_magic
    );
    cast_spell(&mut s, "Day of Judgment");
    act(&mut s, 0, Action::ChooseSquare { sq: Some(7) });
    act(
        &mut s,
        0,
        Action::ChooseDirection {
            direction: CardinalDirection::South,
        },
    );
    assert!(
        s.unit_index(bearer).is_some(),
        "Hummocks-protected Ghoul was removed, banished {:?}",
        s.players[0].banished
    );
    assert_eq!(unit(&s, bearer).damage, 0);
    assert!(s.unit_index(other).is_none());
    assert_eq!(s.players[1].banished, [card("Ghoul")]);
}

#[test]
fn wizards_den_and_garden_of_eden_affect_the_player_of_a_key_bearer() {
    for garden in [false, true] {
        let mut s = realm();
        let avatar = s.players[0].avatar_unit_id;
        key(&mut s, avatar);
        s.players[0].spellbook.push(card("Zap!"));
        play(&mut s, "Wizard's Den");
        assert_eq!(s.players[0].hand, [card("Zap!")]);
        if garden {
            site(&mut s, 8, 1, "Garden of Eden");
        }
        let before = s.players[0].spellbook.len();
        s.players[0].hand.push(card("Apprentice Wizard"));
        act(
            &mut s,
            0,
            Action::CastMinion {
                hand_idx: 1,
                sq: 6,
                region: Surface,
            },
        );
        assert_eq!(s.players[0].spellbook.len(), before - usize::from(!garden));
    }
}

#[test]
fn beacon_counts_each_site_with_an_enemy_even_if_the_enemy_has_the_key() {
    for count in 0..=2 {
        let mut s = realm();
        for _ in 0..count {
            let enemy = put(&mut s, "Bosk Troll", 1, surface(7));
            key(&mut s, enemy);
        }
        s.sites[3] = None;
        let before = s.available_mana(0);
        play(&mut s, "Beacon");
        assert_eq!(s.available_mana(0) - before, 1 + u16::from(count > 0));
    }
}

#[test]
fn asmodeus_with_the_key_still_cannot_destroy_bedrock() {
    for name in ["Bedrock", "Valley"] {
        let mut s = realm();
        site(&mut s, 6, 1, name);
        let bearer = put(&mut s, "Asmodeus", 0, surface(6));
        key(&mut s, bearer);
        act(
            &mut s,
            0,
            Action::ActivateAbility {
                source_id: bearer,
                ability: Activation::BreakStealth,
            },
        );
        assert_eq!(s.sites[6].unwrap().is_rubble, name == "Valley");
        assert!(!unit(&s, bearer).stealth);
    }
}

#[test]
fn the_bureau_taxes_a_key_bearers_player_for_collection_access() {
    for taxed in [false, true] {
        let mut s = realm();
        let bearer = s.players[0].avatar_unit_id;
        key(&mut s, bearer);
        let toolbox = artifact(&mut s, "Toolbox", 0, surface(2), Some(bearer));
        s.players[0].collection = vec![card("Bosk Troll")];
        if taxed {
            site(&mut s, 19, 1, "Bureau of Occult Control");
        }
        let mana = s.available_mana(0);
        act(
            &mut s,
            0,
            Action::ActivateAbility {
                source_id: toolbox,
                ability: Activation::Printed {
                    slot: 0,
                    target_sq: None,
                    target_unit: None,
                },
            },
        );
        assert_eq!(s.available_mana(0), mana - if taxed { 2 } else { 0 });
    }
}

#[test]
fn the_empyrean_still_provides_threshold_to_a_key_bearers_player() {
    let mut s = realm();
    for sq in 0..20 {
        site(&mut s, sq, 1, "Valley");
    }
    site(&mut s, 7, 0, "The Empyrean");
    let avatar = s.players[0].avatar_unit_id;
    key(&mut s, avatar);
    let without = s.thresholds_of(0);
    unit_mut(&mut s, avatar).ward = true;
    let active = s.thresholds_of(0);
    assert_ne!(without, active);
    assert_eq!(
        (active.air, active.earth, active.fire, active.water),
        (1, 1, 1, 1)
    );
    s.players[0].hand.push(card("Zap!"));
    assert!(
        s.actions(Player::P0)
            .iter()
            .any(|a| matches!(a, Action::CastMagic { .. }))
    );
}

#[test]
fn the_void_banishes_a_key_bearer_without_voidwalk() {
    for name in ["Bosk Troll", "Hounds of Ondaros"] {
        let mut s = realm();
        let bearer = put(&mut s, name, 0, surface(6));
        key(&mut s, bearer);
        site(&mut s, 6, 1, "The Void");
        settle(&mut s);
        assert_eq!(s.unit_index(bearer).is_some(), name == "Hounds of Ondaros");
        assert_eq!(
            s.players[0].banished.contains(&card(name)),
            name == "Bosk Troll"
        );
        assert_eq!(
            s.artifacts[0].carried_by.is_some(),
            name == "Hounds of Ondaros"
        );
    }
}

#[test]
fn a_mortal_protected_from_non_units_survives_mortality() {
    let mut s = realm();
    let protected = put(&mut s, "Foot Soldier", 0, surface(7));
    let exposed = put(&mut s, "Foot Soldier", 1, surface(7));
    artifact(&mut s, "Amulet of Niniane", 1, surface(7), Some(exposed));
    play(&mut s, "Humming Hummocks");
    s.players[0].hand.push(card("Mortality"));
    let caster_id = s.players[0].avatar_unit_id;
    act(
        &mut s,
        0,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: Some(7),
            target_unit: None,
        },
    );
    assert!(s.unit_index(protected).is_some());
    assert!(s.unit_index(exposed).is_none());
}

#[test]
fn an_amulet_does_not_prevent_an_untargeted_freeze() {
    let mut s = realm();
    let bearer = put(&mut s, "Bosk Troll", 1, surface(7));
    artifact(&mut s, "Amulet of Niniane", 1, surface(7), Some(bearer));
    cast_spell(&mut s, "Frost Nova");
    assert!(unit(&s, bearer).is_disabled());
}

#[test]
fn a_bust_grant_floods_only_while_the_artifact_can_affect_its_bearer() {
    use sorcery_engine::engine::CemeteryCard;
    let mut s = realm();
    let id = put(&mut s, "Bosk Troll", 0, surface(7));
    s.players[0].cemetery.push(card("Tide Naiads"));
    s.players[0].hand.push(card("The Pallid Bust"));
    act(
        &mut s,
        0,
        Action::CastCarriedArtifact {
            hand_idx: 0,
            unit_id: id,
        },
    );
    act(
        &mut s,
        0,
        Action::ChooseCemeteryCard {
            card: Some(CemeteryCard { owner: 0, index: 0 }),
        },
    );
    let flooded = |state: &GameState| state.terrain_masks().water & (1 << 7) != 0;
    assert!(flooded(&s));
    play(&mut s, "Humming Hummocks");
    assert!(!flooded(&s));
    pass_turn(&mut s);
    pass_turn(&mut s);
    assert!(flooded(&s));
}

fn cast_motion(
    s: &mut GameState,
    player: u8,
    name: &str,
    movement: sorcery_engine::engine::MovementTarget,
) {
    use sorcery_engine::engine::{CastSource, CastTarget};
    let caster_id = s.players[player as usize].avatar_unit_id;
    s.active_player = player;
    s.players[player as usize].hand = vec![card(name)];
    act(
        s,
        player,
        Action::CastSpell {
            source: CastSource::Hand(0),
            caster_id,
            target: CastTarget::Movement(movement),
        },
    );
}

// Protected from X §195.2 includes untargeted movement by either seat.
// The Amulet only restricts damage and targeting. The Key ignores sites.
#[test]
fn group_pushes_leave_protected_units_but_move_amulet_bearers() {
    use CardinalDirection::East;
    use sorcery_engine::engine::MovementTarget;
    for (name, geometry, end, casters) in [
        ("Windblast", MovementTarget::Direction(East), 8, &[0, 1][..]),
        (
            "Whirlwind",
            MovementTarget::Rotation {
                anchor: 7,
                clockwise: true,
            },
            12,
            &[0, 1][..],
        ),
        (
            "Wave of Eviction",
            MovementTarget::Line {
                origin: 5,
                direction: East,
            },
            9,
            &[1][..],
        ),
    ] {
        for &who in casters {
            for protection in ["Humming Hummocks", "Amulet of Niniane", "Key to the City"] {
                let mut s = realm();
                let id = put(&mut s, "Bosk Troll", 0, surface(7));
                if protection == "Humming Hummocks" {
                    play(&mut s, protection);
                } else {
                    artifact(&mut s, protection, 0, surface(7), Some(id));
                }
                for sq in 10..20 {
                    site(&mut s, sq, who, if sq < 15 { "Spire" } else { "Pond" });
                }
                site(&mut s, 5, who, "Pond");
                cast_motion(&mut s, who, name, geometry);
                let expected = if protection == "Humming Hummocks" {
                    7
                } else {
                    end
                };
                assert_eq!(
                    unit(&s, id).sq,
                    expected,
                    "{name}, {protection}, seat {who}"
                );
            }
        }
    }
}

// Declare a portion only if the non-unit effect can move the body.
#[test]
fn a_protected_pseudopod_never_prompts_during_a_push() {
    use sorcery_engine::engine::MovementTarget;
    let mut s = realm();
    play(&mut s, "Humming Hummocks");
    let id = put(&mut s, "Megamoeba", 0, surface(7));
    sorcery_engine::effects::move_unit_to(&mut s, id, 8, Surface);
    let before = sorcery_engine::ecs::geometry::occupied_squares(unit(&s, id));
    cast_motion(
        &mut s,
        0,
        "Windblast",
        MovementTarget::Direction(CardinalDirection::North),
    );
    assert!(!s.has_pending_response());
    assert_eq!(
        sorcery_engine::ecs::geometry::occupied_squares(unit(&s, id)),
        before
    );
    assert_eq!(s.players[0].cemetery.as_slice(), [card("Windblast")]);
}

// Carrying Units §45.3–4. An ineligible rider left behind by a site
// push drops from the mount. When only the mount is protected, the site
// still moves the rider in its own right.
#[test]
fn mudslide_checks_each_member_of_a_mounted_pair_for_site_protection() {
    for protected in [0, 1, 2, 3] {
        let mut s = realm();
        let horse = put(&mut s, "War Horse", 0, surface(8));
        let rider = put(&mut s, "Bosk Troll", 0, surface(8));
        let units = 1 << s.unit_index(rider).unwrap();
        act(
            &mut s,
            0,
            Action::PickUpCargo {
                unit_id: horse,
                units,
                artifacts: 0,
            },
        );
        if protected & 1 != 0 {
            key(&mut s, horse);
        }
        if protected & 2 != 0 {
            key(&mut s, rider);
        }
        play(&mut s, "Mudslide");
        act(
            &mut s,
            0,
            Action::ChooseDirection {
                direction: CardinalDirection::East,
            },
        );
        assert_eq!(unit(&s, horse).sq, if protected & 1 == 0 { 9 } else { 8 });
        assert_eq!(unit(&s, rider).sq, if protected & 2 == 0 { 9 } else { 8 });
        assert_eq!(
            unit(&s, rider).carried_by,
            matches!(protected, 0 | 3).then_some(horse)
        );
    }
}
