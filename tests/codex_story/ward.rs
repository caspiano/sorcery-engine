use super::*;
use sorcery_engine::cards::Keywords;
use sorcery_engine::effects::{conjure_artifact_for, deal_damage_to_unit_id};
use sorcery_engine::engine::{Activation, DeckChoice};

// Codex, Ward. Repeated grants still protect against exactly one event.
#[test]
fn blessing_the_same_minion_twice_only_prevents_the_first_damage() {
    let mut state = realm();
    let id = veteran(&mut state, "Brown Bears", 0, 7);
    for _ in 0..2 {
        cast(&mut state, "Bless", None, Some(id));
        assert!(unit(&state, id).ward);
    }
    for damage in [0, 1] {
        deal_damage_to_unit_id(&mut state, id, 1);
        assert_eq!(
            (unit(&state, id).ward, unit(&state, id).damage),
            (false, damage)
        );
    }
}

// The first hostile effect to resolve breaks Ward. With the Ring, its
// optional damage can consume the mark before Bury resolves.
#[test]
fn bury_rechecks_ward_after_the_ring_of_morrigan_trigger() {
    for shoot in [false, true] {
        let mut state = realm();
        let caster = state.players[0].avatar_unit_id;
        avatar_mut(&mut state, 0).life = 10;
        conjure_artifact_for(
            &mut state,
            "Ring of Morrigan",
            0,
            2,
            Region::Surface,
            Some(caster),
        );
        let id = veteran(&mut state, "Cave Trolls", 1, 6);
        unit_mut(&mut state, id).ward = true;
        cast(&mut state, "Bury", None, Some(id));
        assert!(unit(&state, id).ward);
        assert!(state.players[0].cemetery.is_empty());
        play(
            &mut state,
            Action::ChooseTarget {
                target_id: shoot.then_some(id),
            },
        );
        let troll = unit(&state, id);
        assert_eq!(
            troll.region,
            if shoot {
                Region::Underground
            } else {
                Region::Surface
            }
        );
        assert!(!troll.ward);
        assert_eq!(troll.damage, 0);
        assert_eq!(state.avatar_of(0).unwrap().life, 10);
        assert!(state.players[0].cemetery.contains(&card("Bury")));
    }
}

// "There" requires the original site. The independent draw still happens.
#[test]
fn geyser_only_floods_and_grants_flight_when_the_site_is_not_protected() {
    for seat in 0..2 {
        let mut state = realm();
        site(&mut state, "Valley", seat, 6);
        state.sites[6].as_mut().unwrap().ward = true;
        let ids = [0, 1].map(|player| veteran(&mut state, "Bosk Troll", player, 6));
        cast(&mut state, "Geyser", Some(6), None);
        play(&mut state, Action::DeclareDrawSplit { sites: 0 });
        play(
            &mut state,
            Action::DrawChoice {
                deck: DeckChoice::Spellbook,
            },
        );
        let site = state.sites[6].unwrap();
        assert_eq!(site.ward, seat == 0);
        assert_eq!(site.temporary_flood_at.is_some(), seat == 0);
        for id in ids {
            assert_eq!(
                state
                    .unit_keywords(unit(&state, id))
                    .has(Keywords::AIRBORNE),
                seat == 0
            );
        }
        assert_eq!(state.players[0].hand.len(), 1);
    }
}

// The FAQ allows healing even if damage on arrival is prevented. Ward
// instead blocks the initial targeting and there is no arrival.
#[test]
fn ward_stops_the_entire_lure_but_damage_prevention_allows_healing() {
    for ward in [false, true] {
        let mut state = realm();
        avatar_mut(&mut state, 0).life = 10;
        let source_id = veteran(&mut state, "Abaddon Succubus", 0, 6);
        let enemy = veteran(&mut state, "Brown Bears", 1, 7);
        unit_mut(&mut state, enemy).ward = ward;
        for sq in [5, 10] {
            veteran(&mut state, "Shield Maidens", 1, sq);
        }
        let ability = Activation::Printed {
            slot: 0,
            target_sq: None,
            target_unit: Some(enemy),
        };
        play(&mut state, Action::ActivateAbility { source_id, ability });
        let target = unit(&state, enemy);
        assert_eq!((target.ward, target.damage), (false, 0));
        assert_eq!(target.sq, if ward { 7 } else { 6 });
        assert_eq!(state.avatar_of(0).unwrap().life, if ward { 10 } else { 12 });
    }
}

#[test]
fn a_friendly_targeted_special_ability_does_not_consume_ward() {
    let mut state = realm();
    let source_id = veteran(&mut state, "Queen Guinevere", 0, 6);
    let id = veteran(&mut state, "Bosk Troll", 0, 7);
    unit_mut(&mut state, id).tapped = true;
    unit_mut(&mut state, id).ward = true;
    let ability = Activation::Printed {
        slot: 0,
        target_sq: None,
        target_unit: Some(id),
    };
    play(&mut state, Action::ActivateAbility { source_id, ability });
    assert_eq!(
        (unit(&state, id).ward, unit(&state, id).tapped),
        (true, false)
    );
}

// The first destruction effect, friendly or hostile, consumes the only
// Ward on both the site and the minion. The second destroys each.
#[test]
fn repeated_grants_still_protect_a_site_and_minion_from_only_one_destruction() {
    for controller in 0..2 {
        let mut state = realm();
        site(&mut state, "Valley", controller, 6);
        let id = veteran(&mut state, "Bosk Troll", controller, 6);
        for _ in 0..2 {
            cast(&mut state, "Bless", Some(6), None);
            cast(&mut state, "Bless", None, Some(id));
        }
        assert!(state.sites[6].unwrap().ward);
        assert!(unit(&state, id).ward);
        for second in [false, true] {
            let source_id = veteran(&mut state, "Asmodeus", 0, 6);
            play(
                &mut state,
                Action::ActivateAbility {
                    source_id,
                    ability: Activation::BreakStealth,
                },
            );
            let site = state.sites[6].unwrap();
            assert_eq!(site.is_rubble, second);
            assert!(!site.ward);
            assert_eq!(state.unit_index(id).is_none(), second);
            if !second {
                assert!(!unit(&state, id).ward);
            }
        }
    }
}
