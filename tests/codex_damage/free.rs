//! For Free. Dhol Chants waives costs but has no threshold exception.
use super::*;
use sorcery_engine::engine::CastTarget;

fn reveal(name: &str, air: u8, water: u8, extra_mana: u8) -> GameState {
    let mut s = realm(0);
    for sq in 0..air {
        s.sites[sq as usize] = Some(Site::played(card("Spire"), 0, sq));
    }
    for sq in air..air + water {
        s.sites[sq as usize] = Some(Site::played(card("Pond"), 0, sq));
    }
    s.players[0].hand.push(card("Dhol Chants"));
    s.players[0].spellbook.push(card(name));
    s.gain_mana(0, 5 + extra_mana);
    let caster_id = s.players[0].avatar_unit_id;
    let unit_id = minion(&mut s, "Field Laborers", 0, 5);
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
    act(&mut s, 0, Action::TapForReveal { unit_id });
    act(&mut s, 0, Action::FinishSelection);
    assert!(s.players[0].hand.is_empty());
    s
}

fn casts(s: &GameState) -> Vec<Action> {
    choices(s, 0)
        .into_iter()
        .filter(|a| matches!(a, Action::CastFree { .. }))
        .collect()
}

#[test]
fn free_casts_still_require_printed_thresholds() {
    let mut failures = vec![];
    for (name, threshold) in [("Twist of Fate", 3), ("Ten-tonne Slug", 2), ("Flood", 2)] {
        for water in 0..=4 {
            let s = reveal(name, 2, water, 0);
            if casts(&s).is_empty() != (water < threshold) {
                failures.push((name, water));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "free casts disagreed with printed water threshold at {failures:?}"
    );
}

#[test]
fn free_dragons_only_bypass_threshold_at_a_lair() {
    let mut s = reveal("Ancient Dragon", 2, 0, 0);
    assert_eq!(choices(&s, 0), [Action::FinishSelection]);
    s.sites[7] = Some(Site::played(card("Dragonlord's Lair"), 0, 7));
    let [cast]: [Action; 1] = casts(&s).try_into().unwrap();
    assert!(matches!(cast, Action::CastFree {
        target: CastTarget::Minion { dest, .. }, ..
    } if dest == surface(7)));
    let before = s.available_mana(0);
    let mut denied = s.clone();
    denied.sites[7] = Some(Site::played(card("Valley"), 0, 7));
    assert!(apply_action_with::<false, _>(&mut denied, 0, cast, &*CARDS, &mut vec![]).is_err());
    assert_eq!(choices(&denied, 0), [Action::FinishSelection]);
    act(&mut s, 0, cast);
    assert_eq!(s.available_mana(0), before);
    assert!(
        s.units
            .iter()
            .any(|u| u.card == card("Ancient Dragon") && u.sq == 7)
    );
}

#[test]
fn craterize_cast_for_free_waives_the_site_discard_as_well_as_mana() {
    for extra in [0, 10] {
        let mut s = reveal("Craterize", 2, 0, extra);
        let before = s.available_mana(0);
        let action = casts(&s)
            .into_iter()
            .find(|a| {
                matches!(
                    a,
                    Action::CastFree {
                        target: CastTarget::Magic {
                            target_sq: Some(12),
                            ..
                        },
                        ..
                    }
                )
            })
            .expect("a site in hand is not required for free Craterize");
        act(&mut s, 0, action);
        assert!(s.sites[12].unwrap().is_rubble);
        assert_eq!(s.available_mana(0), before);
        assert!(s.players[0].cemetery.contains(&card("Craterize")));
    }
}

#[test]
fn free_variable_costs_use_zero_for_chosen_x_and_the_rule_for_specified_x() {
    for extra in [0, 10] {
        let mut s = reveal("Arcane Barrage", 3, 0, extra);
        let before = s.available_mana(0);
        let declarations = casts(&s);
        assert_eq!(declarations.len(), 1, "{declarations:?}");
        assert!(matches!(
            declarations[0],
            Action::CastFree {
                target: CastTarget::MagicWithX { x: 0 },
                ..
            }
        ));
        act(&mut s, 0, declarations[0]);
        assert_eq!(s.available_mana(0), before);
        assert!(!s.has_pending_response(), "X = 0 fires no projectiles");
        assert!(s.players[0].cemetery.contains(&card("Arcane Barrage")));

        let mut s = reveal("Twist of Fate", 2, 3, extra);
        let id = s.players[0].avatar_unit_id;
        get_mut(&mut s, id).life = 5;
        let before = s.available_mana(0);
        let action = casts(&s).into_iter().next().unwrap();
        act(&mut s, 0, action);
        assert_eq!(s.available_mana(0), before);
        assert_eq!([0, 1].map(|p| s.avatar_of(p).unwrap().life), [20, 5]);
    }
}

// §106.1. Demonic Contract's life or sacrifice is an additional cost.
// The Demon's rarity restriction still applies when the spell is free.
#[test]
fn free_contract_skips_life_and_sacrifice_but_keeps_the_search_restriction() {
    for life in [3, 4, 20] {
        let mut s = reveal("Demonic Contract", 2, 0, 0);
        let avatar = s.players[0].avatar_unit_id;
        get_mut(&mut s, avatar).life = life;
        let demon = minion(&mut s, "Corruptor Freak", 0, 6);
        for i in [2, 3] {
            s.sites[i] = Some(Site::played(card("Wasteland"), 0, i as u8));
        }
        s.players[0].spellbook.clear();
        s.players[0]
            .spellbook
            .extend(["Zap!", "Blood Mana", "Chain Lightning"].map(card));
        let before = s.available_mana(0);
        let cast = casts(&s).into_iter().next().expect("free Demonic Contract");
        act(&mut s, 0, cast);
        let pick = |name| Action::ChooseCard {
            card: Some(card(name)),
        };
        let options = choices(&s, 0);
        assert!(options.contains(&pick("Zap!")), "{options:?}");
        assert!(options.contains(&pick("Chain Lightning")));
        assert!(!options.contains(&pick("Blood Mana")));
        assert!(
            !options
                .iter()
                .any(|item| matches!(item, Action::ChooseCost { .. }))
        );
        act(&mut s, 0, pick("Chain Lightning"));
        assert_eq!(get(&s, avatar).life, life);
        assert!(s.unit_index(demon).is_some());
        assert!(s.units.iter().any(|u| u.card == card("Field Laborers")));
        assert_eq!(s.available_mana(0), before);
        assert_eq!(s.players[0].hand, [card("Chain Lightning")]);
        assert!(s.players[0].cemetery.contains(&card("Demonic Contract")));
    }
}
