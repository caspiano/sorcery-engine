//! Disabled is a state that applies independently of Silence.
use super::*;
use sorcery_engine::cards::Keywords;
use sorcery_engine::effects::conjure_artifact_for;
use sorcery_engine::engine::{Activation, LaunchCost};

#[test]
fn a_disabled_unit_can_be_tapped_by_an_effect_but_not_for_a_cost() {
    for disabled in [false, true] {
        let mut s = realm(0);
        for sq in 1..=2 {
            s.sites[sq as usize] = Some(Site::played(card("Spire"), 0, sq));
        }
        let helper = minion(&mut s, "Bosk Troll", 0, 5);
        get_mut(&mut s, helper).disabled = disabled;
        let bearer = minion(&mut s, "Bosk Troll", 0, 5);
        conjure_artifact_for(
            &mut s,
            "Payload Trebuchet",
            0,
            5,
            Region::Surface,
            Some(bearer),
        );
        let source_id = s.artifacts[0].id;
        s.players[0].hand.push(card("Arc Lightning"));
        let launch = Action::ActivateAbility {
            source_id,
            ability: Activation::LaunchAt {
                helper_id: helper,
                sq: 2,
                cost: LaunchCost::Discard,
                index: 0,
            },
        };
        assert_eq!(choices(&s, 0).contains(&launch), !disabled);
        assert_eq!(
            apply_action_with::<false, _>(&mut s.clone(), 0, launch, &*CARDS, &mut vec![]).is_ok(),
            !disabled
        );
        s.players[0].hand = vec![card("Dhol Chants")];
        s.gain_mana(0, 5);
        let caster_id = s.players[0].avatar_unit_id;
        act(
            &mut s,
            0,
            Action::CastMagic {
                hand_idx: 0,
                caster_id,
                target_sq: None,
                target_unit: None,
            },
        );
        act(&mut s, 0, Action::TapForReveal { unit_id: helper });
        assert!(get(&s, helper).tapped);
        assert_eq!(get(&s, helper).is_disabled(), disabled);
    }
}

#[test]
fn silence_does_not_restore_a_disabled_units_basic_actions_or_strikes() {
    for silenced in [false, true] {
        let mut s = realm(0);
        let id = minion(&mut s, "Bosk Troll", 0, 6);
        get_mut(&mut s, id).disabled = true;
        let attacker_id = minion(&mut s, "Ten-tonne Slug", 1, 6);
        for sq in 1..=2 {
            s.sites[sq as usize] = Some(Site::played(card("Pond"), 0, sq));
        }
        if silenced {
            s.players[0].hand.push(card("Silence"));
            s.gain_mana(0, 3);
            act(
                &mut s,
                0,
                Action::CastAura {
                    hand_idx: 0,
                    anchor_sq: 6,
                },
            );
        }
        let u = get(&s, id);
        assert_eq!(u.silenced, silenced);
        assert!(u.is_disabled());
        let actions = choices(&s, 0);
        assert!(!actions.contains(&Action::MoveUnit {
            unit_id: id,
            dest: surface(7)
        }));
        assert!(!actions.contains(&Action::AttackUnit {
            attacker_id: id,
            target_id: attacker_id
        }));
        s.active_player = 1;
        act(
            &mut s,
            1,
            Action::AttackUnit {
                attacker_id,
                target_id: id,
            },
        );
        assert_eq!(get(&s, attacker_id).damage, 0);
        assert!(s.unit_index(id).is_none());
    }
}

fn disable_from_below(s: &mut GameState, id: u16, disabled: bool) {
    if disabled {
        let sq = get(s, id).sq;
        summon_token_at(s, "Root Spider", 1, sq, Region::Underground).unwrap();
    }
    settle(s);
    assert_eq!(get(s, id).is_disabled(), disabled);
}

fn cast_by_ally(s: &mut GameState, name: &str, target: u16, enabled: bool) {
    s.players[0].hand.push(card(name));
    s.gain_mana(0, 5);
    let spell = choices(s, 0).into_iter().find(|a| {
        matches!(a,
            Action::CastMagic{target_unit:Some(id),..} if *id==target
        )
    });
    if let Some(action) = spell {
        act(s, 0, action);
    } else {
        assert!(!enabled, "{name} must work with a ready ally");
    }
}

#[test]
fn raze_cannot_make_a_disabled_ally_destroy_its_site() {
    for disabled in [false, true] {
        let mut s = realm(0);
        for sq in 1..=2 {
            s.sites[sq as usize] = Some(Site::played(card("Wasteland"), 0, sq));
        }
        let ally = minion(&mut s, "Bosk Troll", 0, 7);
        disable_from_below(&mut s, ally, disabled);
        cast_by_ally(&mut s, "Raze", ally, true);
        assert_eq!(
            s.sites[7].unwrap().is_rubble,
            !disabled,
            "Raze with disabled={disabled}"
        );
    }
}

#[test]
fn only_an_enabled_ally_can_ward_or_strike_its_site() {
    for disabled in [false, true] {
        for name in ["Consecrate", "Desecrate", "Ground Slam", "Spin Attack"] {
            let mut s = realm(0);
            for sq in 1..=2 {
                s.sites[sq as usize] = Some(Site::played(card("Spire"), 0, sq));
            }
            s.sites[3] = Some(Site::played(card("Wasteland"), 0, 3));
            s.sites[7] = Some(Site::played(card("Valley"), 1, 7));
            let ally = minion(&mut s, "Skeleton", 0, 7);
            let victim = minion(&mut s, "Amazon Warriors", 1, 7);
            get_mut(&mut s, ally).tapped = true;
            get_mut(&mut s, ally).stealth = true;
            disable_from_below(&mut s, ally, disabled);
            cast_by_ally(&mut s, name, ally, true);
            assert_eq!(
                s.sites[7].unwrap().ward,
                !disabled && name == "Consecrate",
                "{name}"
            );
            let strike = !disabled && matches!(name, "Desecrate" | "Ground Slam");
            assert_eq!(
                s.avatar_of(1).unwrap().life,
                20 - i16::from(strike),
                "{name}"
            );
            assert_eq!(
                get(&s, ally).stealth,
                !disabled && name == "Consecrate",
                "{name}"
            );
            let hits = match name {
                "Spin Attack" => 1,
                "Ground Slam" => 2,
                _ => 0,
            };
            assert_eq!(
                get(&s, victim).damage,
                if disabled { 0 } else { hits },
                "{name}"
            );
        }
    }
}

#[test]
fn allies_can_act_at_any_occupied_site_and_interact_even_if_a_strike_is_prevented() {
    for name in ["Raze", "Consecrate", "Ground Slam"] {
        let mut s = realm(0);
        for sq in 1..=2 {
            s.sites[sq as usize] = Some(Site::played(card("Wasteland"), 0, sq));
        }
        let giant = minion(&mut s, "Mountain Giant", 0, 6);
        get_mut(&mut s, giant).stealth = true;
        let at_edge = minion(&mut s, "Amazon Warriors", 1, 18);
        s.sites[12].as_mut().unwrap().ward = name == "Ground Slam";
        s.players[0].hand.push(card(name));
        s.gain_mana(0, 10);
        let cast = Action::CastMagic {
            caster_id: s.players[0].avatar_unit_id,
            hand_idx: 0,
            target_sq: Some(12),
            target_unit: Some(giant),
        };
        act(&mut s, 0, cast);
        let anchor = s.sites[6].unwrap();
        assert!(!anchor.is_rubble && !anchor.ward, "{name}");
        assert_eq!(s.sites[12].unwrap().is_rubble, name == "Raze");
        assert_eq!(s.sites[12].unwrap().ward, name == "Consecrate");
        assert_eq!(get(&s, giant).stealth, name != "Ground Slam");
        assert_eq!(s.avatar_of(1).unwrap().life, 20);
        assert_eq!(
            get(&s, at_edge).damage,
            if name == "Ground Slam" { 2 } else { 0 }
        );
    }
}

#[test]
fn trial_by_water_needs_a_nearby_ally_that_can_act() {
    for disabled in [false, true] {
        let mut s = realm(0);
        s.sites[7] = Some(Site::played(card("Pond"), 0, 7));
        let ally = minion(&mut s, "Bosk Troll", 0, 8);
        disable_from_below(&mut s, ally, disabled);
        let victim = minion(&mut s, "Tide Naiads", 1, 7);
        cast_by_ally(&mut s, "Trial by Water", victim, !disabled);
        assert_eq!(
            get(&s, victim).region,
            if disabled {
                Region::Surface
            } else {
                Region::Underwater
            }
        );
    }
}

#[test]
fn blightstone_suppresses_site_abilities_as_well_as_resources() {
    for disabled in [false, true] {
        let mut s = realm(0);
        s.sites[7] = Some(Site::played(card("Standing Stones"), 0, 7));
        let bear = minion(&mut s, "Brown Bears", 0, 7);
        if disabled {
            conjure_artifact_for(&mut s, "Blightstone", 0, 7, Region::Surface, None);
        }
        settle(&mut s);
        assert_eq!(
            s.unit_keywords(get(&s, bear)).has(Keywords::SPELLCASTER),
            !disabled
        );
    }
}

#[test]
fn a_disabled_animated_aura_suspends_its_ongoing_effect() {
    for disabled in [false, true] {
        let mut s = realm_with_avatar(0, "Enchantress");
        if disabled {
            summon_token_at(&mut s, "Root Spider", 1, 6, Region::Underground).unwrap();
        }
        let target = minion(&mut s, "Plumed Pegasus", 0, 7);
        s.gain_mana(0, 8);
        s.players[0].hand = vec![card("Entangle Terrain"), card("Kythera Mechanism")];
        act(
            &mut s,
            0,
            Action::CastAura {
                hand_idx: 0,
                anchor_sq: 6,
            },
        );
        let id = s.auras[0].id;
        assert!(s.unit_keywords(get(&s, target)).has(Keywords::IMMOBILE));
        let unit_id = s.players[0].avatar_unit_id;
        act(
            &mut s,
            0,
            Action::CastCarriedArtifact {
                hand_idx: 0,
                unit_id,
            },
        );
        act(&mut s, 0, Action::AnimateAura { aura_id: Some(id) });
        assert_eq!(get(&s, id).is_disabled(), disabled);
        let keywords = s.unit_keywords(get(&s, target));
        assert_eq!(keywords.has(Keywords::AIRBORNE), disabled);
        assert_eq!(keywords.has(Keywords::IMMOBILE), !disabled);
    }
}

#[test]
fn blightstone_also_stops_the_disabled_sites_entry_triggers() {
    for name in ["Dark Alley", "Bottomless Pit"] {
        for disabled in [false, true] {
            let mut state = realm(0);
            state.sites[7] = Some(Site::played(card(name), 0, 7));
            if disabled {
                conjure_artifact_for(&mut state, "Blightstone", 0, 7, Region::Surface, None);
            }
            let entrant = minion(&mut state, "Bosk Troll", 0, 6);
            settle(&mut state);
            act(
                &mut state,
                0,
                Action::MoveUnit {
                    unit_id: entrant,
                    dest: surface(7),
                },
            );
            match name {
                "Dark Alley" => assert_eq!(
                    get(&state, entrant).stealth,
                    !disabled,
                    "disabled {disabled}"
                ),
                _ => assert_eq!(
                    state.unit_index(entrant).is_some(),
                    disabled,
                    "disabled {disabled}"
                ),
            }
        }
    }
}
