use super::*;
use sorcery_engine::abilities_layer::{GrantDuration, grant_abilities};
use sorcery_engine::engine::{CemeteryCard, SearchPick};

fn printed(id: u16) -> Action {
    Action::activate(
        id,
        Activation::Printed {
            slot: 0,
            target_sq: None,
            target_unit: None,
        },
    )
}

// Activated Ability, Charge and Summoning Sickness. Change one precondition
// at a time and exercise both enumeration and the public action boundary.
#[test]
fn tap_abilities_require_a_ready_source_and_an_idle_main_phase() {
    for seat in [0, 1] {
        let mut state = realm(seat);
        let source = put(&mut state, "Field Laborers", seat, 6);
        let tap = printed(source);
        refused(&state, 1 - seat, tap);
        for phase in [Phase::Mulligan, Phase::Start, Phase::Over] {
            let mut other = state.clone();
            other.phase = phase;
            refused(&other, seat, tap);
        }
        for modify in [
            |u: &mut Unit| u.controller = 1 - u.controller,
            |u: &mut Unit| u.disabled = true,
            |u: &mut Unit| u.silenced = true,
            |u: &mut Unit| u.tapped = true,
        ] {
            let mut other = state.clone();
            modify(unit_mut(&mut other, source));
            refused(&other, seat, tap);
        }
        let illusionist = put(&mut state, "Adept Illusionist", seat, 7);
        let mut pending = state.clone();
        play(
            &mut pending,
            Action::activate(illusionist, Activation::Search),
        );
        assert!(pending.has_pending_response());
        refused(&pending, seat, tap);

        let mut fresh = state.clone();
        unit_mut(&mut fresh, source).entered_turn = fresh.turn;
        refused(&fresh, seat, tap);
        unit_mut(&mut fresh, source).extra_keywords = Keywords(Keywords::CHARGE);
        for mut allowed in [state, fresh] {
            let before = allowed.available_mana(seat);
            play(&mut allowed, tap);
            assert!(unit(&allowed, source).tapped);
            assert_eq!(allowed.available_mana(seat), before + 2);
            refused(&allowed, seat, tap);
        }
    }
}

// Abilities that Reference the Card's Own Name. A borrowed search must refer
// to the actual borrower. Test both hand positions to exclude a slot heuristic.
#[test]
fn a_borrowed_same_name_search_uses_the_borrower_in_every_zone() {
    for borrower in ["Vivien the Enchantress", "Bosk Troll"] {
        for reverse in [false, true] {
            let mut state = realm(0);
            let id = put(&mut state, borrower, 0, 6);
            let donor = card("Adept Illusionist");
            if borrower == "Vivien the Enchantress" {
                put(&mut state, "Adept Illusionist", 0, 7);
            } else {
                grant_abilities(&mut state, id, donor, GrantDuration::ThisTurn);
            }
            let mut pair = vec![card(borrower), donor];
            if reverse {
                pair.reverse();
            }
            state.players[0].hand = pair.clone();
            state.players[0].cemetery = pair.clone().into();
            state.players[0].spellbook = pair.into();
            play(&mut state, Action::activate(id, Activation::Search));
            let choices = offers(&state, 0);
            let found = |i| Action::ChooseFoundCard {
                card: Some(SearchPick::Hand(i)),
            };
            assert!(
                choices.contains(&found(usize::from(reverse))),
                "{borrower}: {choices:?}"
            );
            assert!(!choices.contains(&found(usize::from(!reverse))));
            let grave = |i| Action::ChooseFoundCard {
                card: Some(SearchPick::Cemetery(CemeteryCard { owner: 0, index: i })),
            };
            assert!(choices.contains(&grave(usize::from(reverse))));
            assert!(!choices.contains(&grave(usize::from(!reverse))));
            let mut search = state.clone();
            play(&mut search, Action::SearchSpellbook);
            let book = |c| Action::ChooseFoundCard {
                card: Some(SearchPick::Spellbook(c)),
            };
            assert!(offers(&search, 0).contains(&book(card(borrower))));
            assert!(!offers(&search, 0).contains(&book(donor)));
            let mut hand = state.clone();
            play(&mut hand, found(usize::from(reverse)));
            play(&mut hand, Action::ChooseDestination { dest: surface(7) });
            assert_eq!(
                hand.units
                    .iter()
                    .filter(|u| u.card == card(borrower))
                    .count(),
                2
            );
            assert_eq!(hand.players[0].hand, [donor]);
            assert_eq!(unit(&hand, id).physical_card(), card(borrower));
        }
    }
}

// Locusts FAQ and Abilities that Reference the Card's Own Name. A "new"
// Locust is a copy made by this trigger. The limit is per name, not per seat.
#[test]
fn borrowed_locusts_compare_and_copy_the_current_name_in_both_orders() {
    for reverse in [false, true] {
        let mut state = realm(0);
        let locusts = put(&mut state, "Locusts of Illyria", 0, 6);
        let borrower = put(&mut state, "Grigori Rasputin", 0, 13);
        grant_abilities(
            &mut state,
            borrower,
            card("Locusts of Illyria"),
            GrantDuration::ThisTurn,
        );
        play(&mut state, Action::EndTurn);
        let mut order = [(locusts, 5), (borrower, 14)];
        if reverse {
            order.reverse();
        }
        for (source_id, dest) in order {
            let order = Action::OrderEndTrigger { source_id };
            if offers(&state, 0).contains(&order) {
                play(&mut state, order);
            }
            play(
                &mut state,
                Action::ChooseDestination {
                    dest: surface(dest),
                },
            );
            let namesake = unit(&state, source_id).card;
            let copies: Vec<_> = state
                .units
                .iter()
                .filter(|u| u.card == namesake && u.id != source_id)
                .collect();
            assert_eq!(copies.len(), 1);
            assert!(copies[0].tapped);
            assert_eq!(copies[0].sq, dest);
        }
        assert_eq!(state.active_player, 1);
    }
}

#[test]
fn paying_the_cost_again_repeats_the_effect_but_an_explicit_limit_persists() {
    for player in [0, 1] {
        let mut state = realm(player);
        let laborers = put(&mut state, "Field Laborers", player, 6);
        let queen = put(&mut state, "Queen Guinevere", player, 7);
        let restore = Action::activate(
            queen,
            Activation::Printed {
                slot: 0,
                target_sq: None,
                target_unit: Some(laborers),
            },
        );
        let before = state.available_mana(player);
        play(&mut state, printed(laborers));
        play(&mut state, restore);
        play(&mut state, printed(laborers));
        assert_eq!(state.available_mana(player), before + 4);
        refused(&state, player, restore);
    }
}

// Copy, both chained-copy examples. The name seen by another copy is the
// current printed form. The physical card is only relevant on departure.
#[test]
fn a_simulacrum_of_locusts_summons_a_locust_token() {
    let mut state = realm(0);
    let source = put(&mut state, "Locusts of Illyria", 1, 7);
    let spell = card("Selfsame Simulacrum");
    let locust = card("Locusts of Illyria");
    state.players[0].hand.push(spell);
    play(
        &mut state,
        Action::CastMinion {
            hand_idx: 0,
            sq: 6,
            region: Region::Surface,
        },
    );
    play(
        &mut state,
        Action::ChooseEntity {
            entity_id: Some(source),
        },
    );
    let copy = *state
        .units
        .iter()
        .find(|u| u.physical_card() == spell)
        .unwrap();
    assert_eq!(copy.card, locust);
    play(&mut state, Action::EndTurn);
    play(&mut state, Action::ChooseDestination { dest: surface(5) });
    let child = state.units.iter().find(|u| u.sq == 5).unwrap();
    assert_eq!(
        (child.card, child.physical_card(), child.controller),
        (locust, locust, 0)
    );
    assert!(child.tapped);
    assert_eq!(unit(&state, copy.id).physical_card(), spell);
    assert_eq!(state.active_player, 1);
}

#[test]
fn both_mirror_realms_become_bedrock_while_each_remains_its_own_card() {
    use sorcery_engine::engine::DeckChoice;
    let mut state = realm(0);
    for sq in [6, 7] {
        state.sites[sq] = None;
    }
    let bedrock = card("Bedrock");
    let mirror = card("Mirror Realm");
    state.sites[5] = Some(Site::played(bedrock, 0, 5));
    state.sites[8] = Some(Site::played(card("Stream"), 1, 8));
    for player in 0..=1 {
        let sq = 6 + player;
        state.players[usize::from(player)].hand.insert(0, mirror);
        play(
            &mut state,
            Action::PlaySiteCopy {
                hand_idx: Some(0),
                sq,
                source_sq: sq - 1,
            },
        );
        let site = state.sites[usize::from(sq)].unwrap();
        assert_eq!(
            (site.card, site.physical_card(), site.controller),
            (bedrock, mirror, player)
        );
        if player == 0 {
            play(&mut state, Action::EndTurn);
            play(
                &mut state,
                Action::DrawChoice {
                    deck: DeckChoice::Atlas,
                },
            );
        }
    }
}

// Deathrites granted as Genesis belong to the entry window. Compare a direct
// cast with the same entry queued during another effect. Neither may wait for
// a later, unrelated action before returning the Prince to hand.
#[test]
fn saintweald_finishes_a_granted_genesis_before_the_next_action() {
    use sorcery_engine::{effects::summon_token, engine::check_state_based_with};
    for queued in [false, true] {
        for has_mortal in [false, true] {
            let mut state = realm(0);
            state.sites[6] = Some(Site::played(card("Saintweald"), 0, 6));
            if has_mortal {
                put(&mut state, "Sir Galahad", 0, 13);
            }
            let prince = card("Crown Prince");
            if queued {
                summon_token(&mut state, prince, 0, 6, Region::Surface).unwrap();
                check_state_based_with::<false, _>(&mut state, &*REGISTRY, &mut vec![]);
            } else {
                state.players[0].hand.push(prince);
                play(
                    &mut state,
                    Action::CastMinion {
                        hand_idx: 0,
                        sq: 6,
                        region: Region::Surface,
                    },
                );
            }
            assert!(!state.has_pending_response());
            assert_eq!(
                state.units.iter().any(|u| u.card == prince),
                !has_mortal,
                "queued {queued}, mortal {has_mortal}"
            );
            if !queued {
                assert_eq!(state.players[0].hand.contains(&prince), has_mortal);
            }
        }
    }
}
