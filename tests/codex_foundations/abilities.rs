use sorcery_engine::session::Player;
use super::*;
use sorcery_engine::abilities_layer::{GrantDuration, grant_abilities};
use sorcery_engine::engine::{CemeteryCard, Picks, SearchPick};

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

// Codex, Nearby and Abilities that Reference the Card's Own Name.
// Both borrowed abilities summon a namesake nearby. The new unit must
// appear in the source's region, even when that region is below a site.
#[test]
fn a_borrowed_nearby_summon_uses_the_receivers_region() {
    for (name, region, land) in [
        ("Cave Trolls", Region::Underground, Some("Valley")),
        ("Sewer Rats", Region::Underwater, Some("Stream")),
        ("Phase Assassin", Region::Void, None),
    ] {
        for donor in ["Adept Illusionist", "Locusts of Illyria"] {
            let mut state = realm(0);
            let nearby = [0, 1, 2, 5, 6, 7, 10, 11, 12];
            for sq in nearby {
                // Leave the Avatar on its own surface site.
                if sq != 2 {
                    state.sites[usize::from(sq)] = land.map(|n| Site::played(card(n), 1, sq));
                }
            }
            let source = summon_token_at(&mut state, name, 0, 6, region).unwrap();
            unit_mut(&mut state, source).entered_turn = 1;
            grant_abilities(&mut state, source, card(donor), GrantDuration::ThisTurn);
            if donor == "Adept Illusionist" {
                state.players[0].hand.push(card(name));
                play(&mut state, Action::activate(source, Activation::Search));
                play(
                    &mut state,
                    Action::ChooseFoundCard {
                        card: Some(SearchPick::Hand(0)),
                    },
                );
            } else {
                play(&mut state, Action::EndTurn);
            }
            let choices = offers(&state, 0);
            for sq in nearby {
                let legal = sq != 2 || region == Region::Underground;
                assert_eq!(
                    choices.contains(&Action::ChooseDestination {
                        dest: Loc { sq, region }
                    }),
                    legal,
                    "{donor} on {name} at {sq}: {choices:?}"
                );
            }
            assert!(choices.iter().all(|action| {
                matches!(action, Action::ChooseDestination { dest } if dest.region == region && nearby.contains(&dest.sq))
            }));
            play(
                &mut state,
                Action::ChooseDestination {
                    dest: Loc { sq: 7, region },
                },
            );
            let copy = state
                .units
                .iter()
                .find(|u| u.id != source && u.card == card(name))
                .unwrap();
            assert_eq!((copy.sq, copy.region, copy.controller), (7, region, 0));
            assert_eq!(copy.tapped, donor == "Locusts of Illyria");
        }
    }
}

pub(super) fn equip_bust(state: &mut GameState, player: u8, bearer: u16, source: &str) {
    use sorcery_engine::engine::{CastSource, CastTarget};
    let host = unit(state, bearer);
    let cast = if sorcery_engine::ecs::geometry::occupied_squares(host).count_ones() > 1 {
        Action::CastSpell {
            source: CastSource::Hand(0),
            caster_id: state.players[usize::from(player)].avatar_unit_id,
            target: CastTarget::Equip {
                unit_id: bearer,
                at: Loc {
                    sq: host.sq,
                    region: host.region,
                },
            },
        }
    } else {
        Action::CastCarriedArtifact {
            hand_idx: 0,
            unit_id: bearer,
        }
    };
    let seat = &mut state.players[usize::from(player)];
    seat.cemetery.push(card(source));
    seat.hand.push(card("The Pallid Bust"));
    play(state, cast);
    play(
        state,
        Action::ChooseCemeteryCard {
            card: Some(CemeteryCard {
                owner: player,
                index: 0,
            }),
        },
    );
}

// Codex, Can vs. Can't. A prohibited untap never consumes "next time".
// The prevention belongs to the current source, including when granted.
#[test]
fn a_prohibition_preserves_the_next_untap_skip_even_when_borrowed() {
    use sorcery_engine::effects::untap_unit;

    for player in [0, 1] {
        for borrowed in [false, true] {
            let mut state = realm(player);
            let rhitta = "Rhitta Gawr of Snowdonia";
            let source = put(
                &mut state,
                if borrowed { "Bosk Troll" } else { rhitta },
                player,
                6,
            );
            if borrowed {
                equip_bust(&mut state, player, source, rhitta);
            }
            let queen = put(&mut state, "Queen Guinevere", player, 12);
            let target = put(&mut state, "Field Laborers", player, 13);
            let enemy = put(&mut state, "Foot Soldier", 1 - player, 8);
            let avatar = state.players[usize::from(player)].avatar_unit_id;
            for id in [source, target, enemy, avatar] {
                unit_mut(&mut state, id).tapped = true;
            }
            unit_mut(&mut state, target).skip_untap = true;
            let restore = Action::activate(
                queen,
                Activation::Printed {
                    slot: 0,
                    target_sq: None,
                    target_unit: Some(target),
                },
            );
            play(&mut state, restore);
            refused(&state, player, restore);
            assert!(unit(&state, target).tapped);
            assert!(unit(&state, target).skip_untap, "borrowed={borrowed}");
            for id in [source, avatar, enemy] {
                untap_unit(&mut state, id);
                assert_eq!(unit(&state, id).tapped, id == enemy);
            }
            unit_mut(&mut state, source).disabled = true;
            untap_unit(&mut state, target);
            assert!(unit(&state, target).tapped);
            assert!(!unit(&state, target).skip_untap);
            untap_unit(&mut state, target);
            assert!(!unit(&state, target).tapped);
        }
    }
}

// Codex, Silenced. The bearer loses its own printed powers. Its active
// equipment remains an external source until it is dropped or suppressed.
#[test]
fn silence_on_the_bearer_does_not_silence_the_bust() {
    use sorcery_engine::effects::untap_unit;
    use sorcery_engine::engine::check_state_based;
    for source in ["Wyvern", "Rhitta Gawr of Snowdonia", "Field Laborers"] {
        let mut state = realm(0);
        let bearer = put(&mut state, "Cave Trolls", 0, 6);
        let enemy = put(&mut state, "Foot Soldier", 1, 18);
        equip_bust(&mut state, 0, bearer, source);
        put(&mut state, "Sisters of Silence", 1, 5);
        check_state_based(&mut state);
        assert!(unit(&state, bearer).silenced);
        let abilities = state.unit_keywords(unit(&state, bearer));
        assert!(!abilities.has(Keywords::BURROWING));
        assert_eq!(abilities.has(Keywords::AIRBORNE), source == "Wyvern");
        unit_mut(&mut state, enemy).tapped = true;
        untap_unit(&mut state, enemy);
        assert_eq!(
            unit(&state, enemy).tapped,
            source == "Rhitta Gawr of Snowdonia"
        );
        if source == "Field Laborers" {
            let before = state.available_mana(0);
            play(&mut state, printed(bearer));
            assert_eq!(state.available_mana(0), before + 2);
            assert!(unit(&state, bearer).tapped);
            assert!(unit(&state, bearer).silenced);
        }
    }
}

#[test]
fn constriction_from_an_artifact_replaces_only_an_actual_untap() {
    use sorcery_engine::effects::untap_unit;
    use sorcery_engine::engine::check_state_based;

    let mut state = realm(0);
    let source = put(&mut state, "Bosk Troll", 0, 6);
    let victim = put(&mut state, "Foot Soldier", 1, 7);
    equip_bust(&mut state, 0, source, "Tringh Constrictor");
    play(
        &mut state,
        Action::Constrict {
            source_id: source,
            target_id: victim,
            at: surface(7),
        },
    );
    assert_eq!(unit(&state, victim).carried_by, Some(source));
    unit_mut(&mut state, source).skip_untap = true;
    untap_unit(&mut state, source);
    check_state_based(&mut state);
    assert!(unit(&state, source).tapped);
    assert!(unit(&state, victim).is_disabled());
    untap_unit(&mut state, source);
    check_state_based(&mut state);
    assert!(unit(&state, source).tapped);
    assert!(state.unit_index(victim).is_none());
}

// Codex, Carrying Units. Only the four movement keywords pass through
// each link. A mounted rider can itself be another unit's carrier.
#[test]
fn movement_granted_to_a_mount_reaches_each_passenger_while_attached() {
    for (name, flag) in [
        ("Wyvern", Keywords::AIRBORNE),
        ("Cave Trolls", Keywords::BURROWING),
        ("Coral-Reef Kelpie", Keywords::SUBMERGE),
        ("Phase Assassin", Keywords::VOIDWALK),
    ] {
        for depth in [1, 2] {
            let mut state = realm(0);
            let horse = put(&mut state, "War Horse", 0, 6);
            let mut passenger = put(&mut state, "Bosk Troll", 0, 6);
            let rider = passenger;
            equip_bust(&mut state, 0, horse, name);
            for n in 0..depth {
                let carrier = if n + 1 == depth {
                    horse
                } else {
                    put(&mut state, "War Horse", 0, 6)
                };
                let units = Picks::from([passenger]);
                play(
                    &mut state,
                    Action::PickUpCargo {
                        unit_id: carrier,
                        cargo: units,
                    },
                );
                passenger = carrier;
            }
            assert!(state.unit_keywords(unit(&state, horse)).has(flag), "{name}");
            let borrowed = state.unit_keywords(unit(&state, rider));
            assert!(borrowed.has(flag), "{name}, depth {depth}");
            assert!(!borrowed.has(Keywords::CHARGE));
            sorcery_engine::effects::bounce_minion(&mut state, horse);
            sorcery_engine::engine::check_state_based(&mut state);
            assert!(!state.unit_keywords(unit(&state, rider)).has(flag));
        }
    }
}

#[test]
fn a_silenced_bearer_keeps_the_mount_ability_and_only_the_granted_deathrite() {
    use sorcery_engine::engine::check_state_based;
    for donor in ["War Horse", "Muddy Pigs"] {
        let mut state = realm(0);
        let bearer = put(&mut state, "Bosk Troll", 0, 6);
        equip_bust(&mut state, 0, bearer, donor);
        let rider = put(&mut state, "Foot Soldier", 0, 6);
        if donor == "War Horse" {
            let units = Picks::from([rider]);
            play(
                &mut state,
                Action::PickUpCargo {
                    unit_id: bearer,
                    cargo: units,
                },
            );
        }
        put(&mut state, "Sisters of Silence", 1, 5);
        check_state_based(&mut state);
        assert!(unit(&state, bearer).silenced);
        assert_eq!(
            unit(&state, rider).carried_by,
            (donor == "War Horse").then_some(bearer)
        );
        let avatar = state.players[0].avatar_unit_id;
        unit_mut(&mut state, avatar).life = 10;
        sorcery_engine::effects::kill_minion(&mut state, bearer);
        check_state_based(&mut state);
        assert_eq!(unit(&state, rider).carried_by, None);
        assert_eq!(
            unit(&state, avatar).life,
            if donor == "Muddy Pigs" { 13 } else { 10 }
        );
    }
}

// Codex, Can vs. Can't. A conditional grant is still a grant. A later
// Ward must not restore Airborne while Sky Baron is present.
#[test]
fn losing_airborne_takes_precedence_over_conditional_ward_grants() {
    for name in ["Angel Ascendant", "Zeppelin of Zealots"] {
        for first in [false, true] {
            let mut state = realm(0);
            let (a, b) = if first {
                (name, "Sky Baron")
            } else {
                ("Sky Baron", name)
            };
            let x = put(&mut state, a, 0, 6);
            let y = put(&mut state, b, 1, 12);
            let (recipient, baron) = if first { (x, y) } else { (y, x) };
            unit_mut(&mut state, recipient).ward = true;
            let flying =
                |s: &GameState| s.unit_keywords(unit(s, recipient)).has(Keywords::AIRBORNE);
            assert!(!flying(&state), "{name}, first={first}");
            unit_mut(&mut state, baron).silenced = true;
            assert!(flying(&state), "{name}");
            unit_mut(&mut state, recipient).ward = false;
            assert!(!flying(&state));
        }
    }
}

// Codex, Can't Be Modified. A new ability can't be added to an
// unmodifiable host by changing the kind of source supplying it.
#[test]
fn an_unmodifiable_unit_cannot_gain_a_new_keyword_or_activation() {
    use sorcery_engine::abilities_layer::has_source;
    for name in ["Monks of Kobalsa", "The Doom of Dilmun"] {
        for external in [false, true] {
            for donor in ["Wyvern", "Field Laborers"] {
                let mut state = realm(0);
                let recipient = put(&mut state, name, 0, 6);
                if external {
                    equip_bust(&mut state, 0, recipient, donor);
                    assert_eq!(state.artifacts[0].carried_by, Some(recipient));
                } else {
                    grant_abilities(&mut state, recipient, card(donor), GrantDuration::ThisTurn);
                }
                let host = unit(&state, recipient);
                assert!(
                    !has_source(&state, host, card(donor)),
                    "{name}, {donor}, external={external}"
                );
                assert!(!state.unit_keywords(host).has(Keywords::AIRBORNE));
                refused(&state, 0, printed(recipient));
            }
        }
    }
}

// Interact, Stealth and Infiltrate. A special activation ends the temporary
// control at settlement. Sneak Thief explicitly keeps Stealth on a theft.
// The same board supplies an enemy, an ally, a projectile target and cargo.
#[test]
fn infiltrated_minions_relinquish_control_after_their_special_abilities_resolve() {
    use sorcery_engine::cards::CardType;
    use sorcery_engine::effects::conjure_artifact_for;
    let mut exercised = std::collections::BTreeSet::new();
    let mut problems = Vec::new();
    for def in sorcery_engine::generated_cards::CARDS {
        if def.card_type != CardType::Minion || def.is_token {
            continue;
        }
        let mut s = realm(0);
        let other = put(&mut s, "Bosk Troll", 1, 7);
        put(&mut s, "Foot Soldier", 1, 8);
        put(&mut s, "Foot Soldier", 0, 7);
        let Some(id) = summon_token_at(&mut s, def.name, 1, 7, Region::Surface) else {
            continue;
        };
        unit_mut(&mut s, id).entered_turn = s.turn - 1;
        // A veteran may already have spent its printed Stealth.
        unit_mut(&mut s, id).stealth = false;
        let caster_id = s.players[0].avatar_unit_id;
        s.players[0].hand = vec![card("Infiltrate"), card("Pudge Butcher"), card("Zap!")];
        s.players[0].cemetery.push(card("Bosk Troll"));
        conjure_artifact_for(&mut s, "Ruby Core", 1, 7, Region::Surface, Some(other));
        let cast = Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: None,
            target_unit: Some(id),
        };
        if !offers(&s, 0).contains(&cast) {
            continue;
        }
        s.apply(Player::P0, cast).unwrap();
        let Some(slot) = s.unit_index(id) else {
            continue;
        };
        if s.has_pending_response() || !s.units[slot].stealth || s.units[slot].controller != 0 {
            continue;
        }
        // Prepare the next ready activation without altering the control grant.
        s.units[slot].tapped = false;
        s.units[slot].entered_turn = s.turn - 1;
        for activation in offers(&s, 0) {
            let actor = match activation {
                Action::ActivateAbility { source_id, .. }
                | Action::Constrict { source_id, .. }
                | Action::SummonEvil { source_id, .. } => source_id,
                Action::ShootRanged { unit_id, .. } => unit_id,
                _ => continue,
            };
            if actor != id {
                continue;
            }
            let keep = matches!(
                activation,
                Action::ActivateAbility {
                    ability: Activation::StealArtifact { .. },
                    ..
                }
            );
            let mut branch = s.clone();
            if let Err(err) = branch.apply(Player::P0, activation) {
                panic!(
                    "{} {activation:?} was offered and then refused: {err}",
                    def.name
                );
            }
            for _ in 0..16 {
                if !branch.has_pending_response() || branch.phase == Phase::Over {
                    break;
                }
                let p = branch.action_player();
                let actions = offers(&branch, p);
                // Lord of Lies acts once both targets are declared. Until then a player can take it back.
                let back = Action::ChooseTarget { target_id: None };
                let next = *actions.iter().find(|&&reply| reply != back).or(actions.first()).expect(def.name);
                branch.apply(Player::try_from(p).unwrap(), next).unwrap_or_else(|err| {
                    panic!("{} {activation:?}, then {next:?} failed: {err}", def.name)
                });
            }
            if branch.phase == Phase::Over {
                continue;
            }
            assert!(
                !branch.has_pending_response(),
                "{} {activation:?} did not settle",
                def.name
            );
            let Some(j) = branch.unit_index(id) else {
                continue;
            };
            let u = &branch.units[j];
            exercised.insert(def.name);
            let expected = if keep { (true, 0) } else { (false, 1) };
            if (u.stealth, u.controller) != expected {
                problems.push((def.name, activation, u.stealth, u.controller));
            }
        }
    }
    for name in [
        "Sneak Thief",
        "Pudge Butcher",
        "Tringh Constrictor",
        "Mephistopheles",
        "Siege Giant",
        "Hailstriker",
    ] {
        assert!(exercised.contains(name), "{name} was not exercised");
    }
    assert!(
        exercised.len() >= 54,
        "only {} active minions",
        exercised.len()
    );
    assert!(problems.is_empty(), "{problems:?}");
}
