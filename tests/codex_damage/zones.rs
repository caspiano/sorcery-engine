use super::*;
use sorcery_engine::cards::{CardType, Keywords, Rarity};
use sorcery_engine::ecs::{observation::observe_for_policy, world::Player};
use sorcery_engine::effects::conjure_artifact_for;
use sorcery_engine::grid::CardinalDirection;

fn cast_minion(s: &mut GameState, name: &str, sq: u8) -> u16 {
    s.players[0].hand.insert(0, card(name));
    act(
        s,
        0,
        Action::CastMinion {
            hand_idx: 0,
            sq,
            region: Region::Surface,
        },
    );
    s.units
        .iter()
        .find(|u| u.sq == sq && u.card == card(name))
        .unwrap()
        .id
}

#[test]
fn discarding_the_top_two_spells_uses_the_spellbook_and_never_the_hand() {
    for n in 0..=4 {
        let mut state = realm(0);
        state.gain_mana(0, 1);
        let spells = ["Bosk Troll", "Zap!", "Apprentice Wizard", "Blink"].map(card);
        state.players[0].spellbook = spells[..n].iter().copied().collect();
        let hand = vec![card("Valley"), card("Vile Imp")];
        state.players[0].hand = hand.clone();
        cast_minion(&mut state, "Cemetery Rats", 6);
        let (left, discard) = spells[..n].split_at(n.saturating_sub(2));
        assert_eq!(state.players[0].hand, hand);
        assert_eq!(state.players[0].spellbook.as_slice(), left);
        assert_eq!(state.players[0].cemetery.len(), discard.len());
        for c in discard {
            assert!(state.players[0].cemetery.contains(c));
        }
        assert_eq!(state.phase, Phase::Main);
    }
}

fn morgana_state() -> GameState {
    let mut state = realm(0);
    for sq in 1..=3 {
        state.sites[sq as usize] = Some(Site::played(card("Wasteland"), 0, sq));
    }
    state.sites[4] = Some(Site::played(card("Spire"), 0, 4));
    state.players[0]
        .spellbook
        .extend(["Bosk Troll", "Vile Imp", "Zap!"].map(card));
    state.gain_mana(0, 10);
    state
}

#[test]
fn dreadwing_cannot_discard_from_morganas_private_hand() {
    for ordinary in [None, Some("Valley"), Some("Bosk Troll")] {
        let mut state = morgana_state();
        let morgana = cast_minion(&mut state, "Morgana le Fay", 3);
        if let Some(name) = ordinary {
            state.players[0].hand.push(card(name));
        }
        let before = state.avatar_of(0).unwrap().life;
        cast_minion(&mut state, "Dreadwing", 6);
        assert!(!choices(&state, 0).contains(&Action::discard(1)));
        if let Some(name) = ordinary {
            act(&mut state, 0, Action::discard(0));
            assert!(state.players[0].cemetery.contains(&card(name)));
            assert_eq!(state.avatar_of(0).unwrap().life, before);
        } else {
            assert!(!state.has_pending_response());
            assert_eq!(state.avatar_of(0).unwrap().life, before - 4);
        }
        for (i, name) in ["Zap!", "Vile Imp", "Bosk Troll"].iter().enumerate() {
            assert_eq!(state.private_spell_at(morgana, i, 0), Some(card(name)));
        }
    }
}

#[test]
fn each_private_draw_for_morgana_triggers_the_players_chains() {
    let mut state = morgana_state();
    let units = ["Ten-tonne Slug", "Greater Blood Demon", "Amazon Warriors"]
        .map(|name| minion(&mut state, name, 0, 6));
    conjure_artifact_for(
        &mut state,
        "Chains of Prometheus",
        0,
        5,
        Region::Surface,
        None,
    );
    let morgana = cast_minion(&mut state, "Morgana le Fay", 3);
    assert_eq!(
        state.private_spell_at(morgana, 2, 0),
        Some(card("Bosk Troll"))
    );
    assert!(state.players[0].hand.is_empty());
    for id in units {
        assert!(
            get(&state, id).tapped,
            "Chains missed private draw for unit {id}"
        );
    }
}

#[test]
fn the_opponents_view_distinguishes_hand_backs_and_hides_faces() {
    for owner in 0..=1u8 {
        let mut state = realm(owner);
        let seat = owner as usize;
        let hand = ["Bosk Troll", "Valley", "Zap!"].map(card);
        state.players[seat].hand = hand.to_vec();
        let view =
            |s: &GameState| observe_for_policy(s, Player::try_from(1 - owner).unwrap(), &*CARDS);
        let before = view(&state);
        assert_eq!(before.players[seat].hand_count, 3);
        assert!(before.players[seat].revealed_hand.is_empty());
        assert_eq!(
            observe_for_policy(&state, Player::try_from(owner).unwrap(), &*CARDS).hand,
            hand
        );
        state.players[seat].hand = ["Blink", "Bosk Troll", "Pond"].map(card).to_vec();
        assert_eq!(
            before,
            view(&state),
            "permutation and same-back substitutions are private"
        );
        state.players[seat].hand[0] = card("Valley");
        assert!(
            before != view(&state),
            "the opponent must see a change from two spells and one site to one spell and two sites"
        );
    }
}

#[test]
fn hand_order_and_large_hands_do_not_change_playable_cards() {
    for n in [0, 1, 7, 20, 64, 128] {
        let mut state = realm(0);
        state.gain_mana(0, 5);
        state.players[0].hand = vec![card("Valley"); n];
        state.players[0].hand.push(card("Bosk Troll"));
        for idx in [0, n / 2, n] {
            let mut branch = state.clone();
            branch.players[0].hand.swap(idx, n);
            act(
                &mut branch,
                0,
                Action::CastMinion {
                    hand_idx: idx as u8,
                    sq: 6,
                    region: Region::Surface,
                },
            );
            assert_eq!(branch.players[0].hand, vec![card("Valley"); n]);
            assert!(
                branch
                    .units
                    .iter()
                    .any(|u| u.card == card("Bosk Troll") && u.sq == 6)
            );
        }
    }
}

#[test]
fn spell_damage_uses_the_spells_own_lethal_ability() {
    for lethal in [false, true] {
        for name in ["Firebolts", "Poison Nova"] {
            let mut state = realm(0);
            state.sites[0] = Some(Site::played(card("Wasteland"), 0, 0));
            state.gain_mana(0, 5);
            let caster_id = state.players[0].avatar_unit_id;
            if lethal {
                get_mut(&mut state, caster_id).temp_keywords = Keywords(Keywords::LETHAL);
                assert!(
                    state
                        .unit_keywords(get(&state, caster_id))
                        .has(Keywords::LETHAL)
                );
            }
            let target = minion(&mut state, "Ten-tonne Slug", 1, 1);
            state.players[0].hand.push(card(name));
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
            if name == "Firebolts" {
                act(
                    &mut state,
                    0,
                    Action::ChooseDirection {
                        direction: CardinalDirection::East,
                    },
                );
                assert_eq!(get(&state, target).damage, 3);
            } else {
                assert!(state.unit_index(target).is_none());
            }
            assert_eq!(state.players[0].cemetery.as_slice(), [card(name)]);
        }
    }
}

#[test]
fn main_phase_cast_and_ability_order_only_depends_on_their_costs() {
    let mut state = realm(0);
    state.sites[0] = Some(Site::played(card("Spire"), 0, 0));
    state.gain_mana(0, 4);
    let caster_id = state.players[0].avatar_unit_id;
    let name = card("Plumed Pegasus");
    let spell = card("Zap!");
    assert_eq!(
        (
            name.def().card_type,
            name.def().cost,
            name.def().attack,
            name.def().defence
        ),
        (CardType::Minion, Some(3), Some(3), Some(3))
    );
    assert_eq!(
        (spell.def().card_type, spell.def().rarity, spell.def().cost),
        (CardType::Magic, Rarity::Ordinary, Some(1))
    );
    state.players[0].hand = vec![name, spell];
    let carrier = minion(&mut state, "Bosk Troll", 0, 8);
    conjure_artifact_for(&mut state, "Bull Whip", 0, 8, Region::Surface, None);
    let artifact_id = state.artifacts[0].id;
    let mover = minion(&mut state, "Foot Soldier", 0, 6);
    let target = minion(&mut state, "Ten-tonne Slug", 1, 1);
    let before = state.available_mana(0);
    // Permute two basic abilities and two casts. Hand indices change after a cast.
    for first in 0..4 {
        for second in (0..4).filter(|&i| i != first) {
            for third in (0..4).filter(|&i| i != first && i != second) {
                let mut s = state.clone();
                for step in [first, second, third, 6 - first - second - third] {
                    let slot = |c| s.players[0].hand.iter().position(|id| *id == c).unwrap() as u8;
                    let action = match step {
                        0 => Action::PickUp {
                            unit_id: carrier,
                            artifact_id,
                        },
                        1 => Action::MoveUnit {
                            unit_id: mover,
                            dest: surface(7),
                        },
                        2 => Action::CastMinion {
                            hand_idx: slot(name),
                            sq: 5,
                            region: Region::Surface,
                        },
                        _ => Action::CastMagic {
                            hand_idx: slot(spell),
                            caster_id,
                            target_unit: Some(target),
                            target_sq: Some(1),
                        },
                    };
                    act(&mut s, 0, action);
                }
                assert_eq!(s.available_mana(0), before - 4);
                assert!(s.players[0].hand.is_empty());
                assert_eq!(s.players[0].cemetery.as_slice(), [spell]);
                assert_eq!(get(&s, target).damage, 1);
                assert_eq!(get(&s, mover).sq, 7);
                assert!(s.units.iter().any(|u| u.card == name && u.sq == 5));
                assert_eq!(s.artifacts[0].carried_by, Some(carrier));
            }
        }
    }
}

#[test]
fn a_site_can_be_played_from_either_end_of_a_hand_larger_than_256_cards() {
    // Keep the spell slots inert so that the only possible site comes from the
    // selected slot. Looking at outcomes also detects a wrapped index in an offer.
    for slot in [0, 255, 256, 257] {
        let mut s = realm(0);
        s.sites[5] = None;
        s.players[0].hand = vec![card("Vile Imp"); 258];
        s.players[0].hand[slot] = card("Valley");
        let playable = choices(&s, 0).into_iter().any(|action| {
            let mut branch = s.clone();
            apply_action_with::<false, _>(&mut branch, 0, action, &*CARDS, &mut vec![]).is_ok()
                && branch.sites[5].is_some_and(|site| site.card == card("Valley"))
                && !branch.players[0].hand.contains(&card("Valley"))
        });
        assert!(
            playable,
            "site disappeared from the playable hand at slot {slot}"
        );
    }
}
