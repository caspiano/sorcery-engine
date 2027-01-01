use super::*;
use sorcery_engine::cards::{CardType, Keywords, Rarity};
use sorcery_engine::effects::conjure_artifact_for;
use sorcery_engine::engine::{DeckChoice, Picks};

#[test]
fn printed_airborne_survives_the_expiry_of_power_of_flight() {
    for (name, printed) in [("Plumed Pegasus", true), ("Bosk Troll", false)] {
        let mut state = realm(0);
        state.sites[1] = Some(Site::played(card("Spire"), 0, 1));
        let ally = minion(&mut state, name, 0, 7);
        let flies = |s: &GameState| s.unit_keywords(get(s, ally)).has(Keywords::AIRBORNE);
        assert_eq!(flies(&state), printed);
        state.players[0].hand.push(card("Power of Flight"));
        state.gain_mana(0, 2);
        let caster_id = state.players[0].avatar_unit_id;
        act(
            &mut state,
            0,
            Action::CastMagic {
                hand_idx: 0,
                caster_id,
                target_unit: Some(ally),
                target_sq: None,
            },
        );
        assert!(flies(&state));
        act(&mut state, 0, Action::EndTurn);
        act(
            &mut state,
            1,
            Action::DrawChoice {
                deck: DeckChoice::Spellbook,
            },
        );
        assert!(flies(&state));
        act(&mut state, 1, Action::EndTurn);
        act(
            &mut state,
            0,
            Action::DrawChoice {
                deck: DeckChoice::Spellbook,
            },
        );
        assert_eq!(flies(&state), printed, "{name} after expiry");
    }
}

#[test]
fn bonfire_can_destroy_a_lance_as_an_ordinary_weapon_token() {
    let lance = card("Lance");
    assert_eq!(lance.def().card_type, CardType::Artifact);
    assert_eq!(lance.def().rarity, Rarity::Ordinary);
    assert!(lance.def().is_token);
    for player in 0..=1 {
        let mut state = realm(0);
        let knight = minion(&mut state, "Blue Knight", player, 6);
        assert!(
            state
                .artifacts
                .iter()
                .any(|a| a.card == lance && a.carried_by == Some(knight))
        );
        // A second Weapon keeps the Genesis prompt available even if the token is missed.
        conjure_artifact_for(&mut state, "Excalibur", 0, 6, Region::Surface, None);
        state.sites[5] = None;
        state.players[0].hand.push(card("Bonfire"));
        act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 5 });
        act(&mut state, 0, Action::ChoosePayment { pay: true });
        assert!(!state.artifacts.iter().any(|a| a.card == card("Excalibur")));
        assert!(
            !state.artifacts.iter().any(|a| a.card == lance),
            "Bonfire must also find the Weapon token"
        );
    }
}

#[test]
fn lances_can_be_transferred_and_leave_every_zone_on_the_next_strike() {
    for name in ["Blue Knight", "Thankless Squire"] {
        let mut state = realm(0);
        let knight = minion(&mut state, name, 0, 6);
        let ally = minion(&mut state, "Foot Soldier", 0, 6);
        let target_id = minion(&mut state, "Ten-tonne Slug", 1, 6);
        let lances: Vec<_> = state
            .artifacts
            .iter()
            .filter(|a| a.card == card("Lance"))
            .map(|a| a.id)
            .collect();
        assert_eq!(lances.len(), if name == "Blue Knight" { 1 } else { 3 });
        assert!(card(name).def().keywords.has(Keywords::LANCE));
        // Moving several artifacts together uses each participant's single transfer.
        if lances.len() == 1 {
            let artifact_id = lances[0];
            act(
                &mut state,
                0,
                Action::Drop {
                    unit_id: knight,
                    artifact_id,
                },
            );
            act(
                &mut state,
                0,
                Action::PickUp {
                    unit_id: ally,
                    artifact_id,
                },
            );
        } else {
            act(
                &mut state,
                0,
                Action::DropCargo {
                    unit_id: knight,
                    cargo: Picks::new(&lances).unwrap(),
                },
            );
            act(
                &mut state,
                0,
                Action::PickUpCargo {
                    unit_id: ally,
                    cargo: Picks::new(&lances).unwrap(),
                },
            );
        }
        for &artifact_id in &lances {
            assert!(
                state
                    .artifacts
                    .iter()
                    .any(|a| a.id == artifact_id && a.carried_by == Some(ally))
            );
        }
        act(
            &mut state,
            0,
            Action::AttackUnit {
                attacker_id: ally,
                target_id,
            },
        );
        assert_eq!(get(&state, target_id).damage, 1 + lances.len() as i16);
        assert!(state.unit_index(ally).is_none());
        assert!(state.artifacts.is_empty());
        for player in &state.players {
            for zone in [
                &player.cemetery[..],
                &player.banished[..],
                &player.hand[..],
                &player.atlas[..],
                &player.spellbook[..],
            ] {
                assert!(!zone.contains(&card("Lance")));
            }
        }
    }
}

#[test]
fn disabled_on_entry_blocks_each_printed_lance_permanently() {
    for name in ["Blue Knight", "Thankless Squire"] {
        for player in 0..=1 {
            let mut state = realm(0);
            let spider =
                summon_token_at(&mut state, "Root Spider", 1, 6, Region::Underground).unwrap();
            let knight = minion(&mut state, name, player, 6);
            settle(&mut state);
            assert!(get(&state, knight).is_disabled());
            assert!(
                state.artifacts.is_empty(),
                "disabled {name} entered with a Lance"
            );
            get_mut(&mut state, spider).sq = 7;
            settle(&mut state);
            assert!(!get(&state, knight).is_disabled());
            assert!(state.artifacts.is_empty());
        }
    }
}

#[test]
fn a_single_lance_and_three_lances_strike_in_the_same_window() {
    for [first, second] in [
        ["Blue Knight", "Thankless Squire"],
        ["Thankless Squire", "Blue Knight"],
    ] {
        let mut state = realm(0);
        let attacker_id = minion(&mut state, first, 0, 6);
        let target_id = minion(&mut state, second, 1, 6);
        assert_eq!(state.artifacts.len(), 4);
        act(
            &mut state,
            0,
            Action::AttackUnit {
                attacker_id,
                target_id,
            },
        );
        assert!(state.artifacts.is_empty());
        for (player, id, name) in [(0, attacker_id, first), (1, target_id, second)] {
            assert!(state.unit_index(id).is_none());
            assert!(state.players[player].cemetery.contains(&card(name)));
        }
    }
}

// Strike / Multiple Simultaneous Strikes. Each Lance applies once to a
// single split strike. Its controller allocates the entire adjusted amount.
#[test]
fn lance_bonuses_are_shared_across_the_single_split_strike() {
    for lances in 1..=3 {
        let total = 3 + lances;
        for allocation in 0..=total {
            let mut state = realm(0);
            let attacker_id = minion(&mut state, "Bosk Troll", 0, 7);
            for _ in 0..lances {
                conjure_artifact_for(
                    &mut state,
                    "Lance",
                    0,
                    7,
                    Region::Surface,
                    Some(attacker_id),
                );
            }
            let target_id = minion(&mut state, "Ten-tonne Slug", 1, 7);
            let guard = minion(&mut state, "Ten-tonne Slug", 1, 7);
            act(
                &mut state,
                0,
                Action::AttackUnit {
                    attacker_id,
                    target_id,
                },
            );
            let join = Action::Defend {
                units: Picks::from([guard]),
            };
            act(&mut state, 1, join);
            act(&mut state, 1, Action::StayInFight { stay: true });
            let (victim, amount) = if allocation == 0 {
                (guard, total)
            } else {
                (target_id, allocation)
            };
            act(
                &mut state,
                0,
                Action::AllocateDamage {
                    target_id: victim,
                    amount,
                },
            );
            assert_eq!(get(&state, target_id).damage, allocation);
            assert_eq!(get(&state, guard).damage, total - allocation);
            assert!(state.artifacts.is_empty());
        }
    }
}

// §137.1. A continuous loss prevents a later grant and removes the mark
// permanently. Once the remover leaves, a new spell can grant a new mark.
#[test]
fn stealth_loss_denies_new_grants_until_the_source_leaves() {
    for name in ["Scent Hounds", "Hounds of Ondaros", "Master Tracker"] {
        let mut s = realm(0);
        for sq in [0, 1] {
            s.sites[sq] = Some(Site::played(card("Spire"), 0, sq as u8));
        }
        let victim = minion(&mut s, "Bosk Troll", 0, 7);
        let other = minion(&mut s, "Bosk Troll", 0, 15);
        get_mut(&mut s, victim).stealth = true;
        let suppressor = minion(&mut s, name, 1, 6);
        settle(&mut s);
        assert!(!get(&s, victim).stealth, "{name}");
        cast_unbound(&mut s, "Vanishment");
        assert!(!get(&s, victim).stealth, "{name}");
        assert_eq!(get(&s, other).stealth, name != "Master Tracker", "{name}");
        sorcery_engine::effects::kill_unit_id(&mut s, suppressor);
        settle(&mut s);
        assert!(!get(&s, victim).stealth);
        cast_unbound(&mut s, "Vanishment");
        assert!(get(&s, victim).stealth);
    }
}
