use sorcery_engine::session::Player;
use super::*;
use sorcery_engine::cards::Keywords;
use sorcery_engine::effects::deal_damage_to_unit_id;
use sorcery_engine::engine::{check_state_based, strike_unit};

// Codex, Split Power. Distinguish the three reads of the same unit with
// unequal stats. In particular, 3/2 strikes for 3 but enters Gnome Hollows.
#[test]
fn strike_lethal_total_and_entry_restriction_read_the_correct_side_of_split_power() {
    for (name, attack, defence) in [("White Knight", 3, 5), ("Brother Knight", 3, 2)] {
        let mut state = realm();
        let id = veteran(&mut state, name, 0, 7);
        let knight = unit(&state, id);
        assert_eq!(state.unit_attack(knight), attack);
        assert_eq!(state.unit_defence(knight), defence);
        let power = (attack + defence) / 2;
        assert_eq!(state.unit_power(knight), power);
        site(&mut state, "Gnome Hollows", 0, 8);
        assert_eq!(state.actions(Player::P0).contains(&step(id, 8)), power < 3);
        assert_eq!(state.clone().apply(Player::P0, step(id, 8)).is_ok(), power < 3);
        let victim = veteran(&mut state, "Brown Bears", 1, 7);
        strike_unit(&mut state, id, victim);
        assert_eq!(unit(&state, victim).damage, attack);
        for amount in 0..=defence + 1 {
            let mut branch = state.clone();
            deal_damage_to_unit_id(&mut branch, id, amount);
            check_state_based(&mut branch);
            assert_eq!(
                branch.unit_index(id).is_none(),
                amount >= defence,
                "{name} took {amount}"
            );
        }
    }
}

// Codex, Silenced. Test every combination of existing marks independently of
// granted abilities. Silence removes printed spellcasting and leaves movement.
#[test]
fn silence_preserves_existing_marks_and_granted_abilities_but_removes_spellcasting() {
    for stealth in [false, true] {
        for ward in [false, true] {
            let mut state = realm();
            let id = veteran(&mut state, "Apprentice Wizard", 0, 7);
            cast(&mut state, "Charge", Some(7), Some(id));
            cast(&mut state, "Power of Flight", None, Some(id));
            unit_mut(&mut state, id).stealth = stealth;
            unit_mut(&mut state, id).ward = ward;
            let summon = Action::CastMinionWithCaster {
                hand_idx: 0,
                caster_id: id,
                sq: 7,
                region: Region::Surface,
            };
            assert!(state.actions(Player::P0).contains(&summon));
            veteran(&mut state, "Sisters of Silence", 1, 6);
            check_state_based(&mut state);
            let wizard = unit(&state, id);
            assert!(wizard.silenced);
            assert_eq!((wizard.stealth, wizard.ward), (stealth, ward));
            let keywords = state.unit_keywords(wizard);
            assert!(!keywords.has(Keywords::SPELLCASTER));
            assert!(keywords.has(Keywords::AIRBORNE));
            assert!(keywords.has(Keywords::CHARGE));
            assert_eq!(
                (state.unit_attack(wizard), state.unit_defence(wizard)),
                (1, 1)
            );
            let offers = state.actions(Player::P0);
            assert!(offers.contains(&step(id, 13)));
            assert!(!offers.contains(&summon));
            assert!(state.apply(Player::P0, summon).is_err());
        }
    }
}

// Codex, Spellcaster and Silenced. Each Spellcaster ability grants its
// own permission. The prohibition on a silenced caster still wins.
#[test]
fn granted_spellcasting_is_independent_of_a_restricted_printed_spellcaster() {
    use sorcery_engine::effects::conjure_artifact_for;
    for caster in ["Lava Salamander", "Wind Sylph", "Bosk Troll"] {
        for grant in [
            None,
            Some("Hand of Glory"),
            Some("Merlin's Staff"),
            Some("Standing Stones"),
        ] {
            let mut base = realm();
            let caster_id = veteran(&mut base, caster, 0, 7);
            match grant {
                Some("Standing Stones") => site(&mut base, "Standing Stones", 0, 7),
                Some(name) => {
                    conjure_artifact_for(&mut base, name, 0, 7, Region::Surface, Some(caster_id))
                }
                None => {}
            }
            for silence in [false, true] {
                let mut branch = base.clone();
                if silence {
                    veteran(&mut branch, "Sisters of Silence", 1, 6);
                }
                check_state_based(&mut branch);
                let actor = unit(&branch, caster_id);
                assert_eq!(actor.silenced, silence);
                if grant.is_some() {
                    assert!(branch.unit_keywords(actor).has(Keywords::SPELLCASTER));
                }
                for spell in ["Wild Fanatic", "Cloud Spirit", "Bosk Troll"] {
                    let mut state = branch.clone();
                    state.players[0].hand.push(card(spell));
                    let printed = matches!(
                        (caster, spell),
                        ("Lava Salamander", "Wild Fanatic") | ("Wind Sylph", "Cloud Spirit")
                    );
                    let granted = match grant {
                        None => false,
                        Some("Hand of Glory") => spell == "Wild Fanatic",
                        _ => true,
                    };
                    let permitted = (printed || granted) && !silence;
                    let cast = Action::CastMinionWithCaster {
                        hand_idx: 0,
                        caster_id,
                        sq: 12,
                        region: Region::Surface,
                    };
                    let mana = state.available_mana(0);
                    let label = format!("{caster}, {grant:?}, {spell}, silenced={silence}");
                    assert_eq!(
                        state.actions(Player::P0).contains(&cast),
                        permitted,
                        "offer, {label}"
                    );
                    assert_eq!(state.apply(Player::P0, cast).is_ok(), permitted, "apply, {label}");
                    assert_eq!(state.players[0].hand.is_empty(), permitted);
                    assert_eq!(state.available_mana(0) < mana, permitted);
                }
            }
        }
    }
}

#[test]
fn silence_removes_pudges_printed_immobility_but_keeps_entangle_terrain() {
    for entangled in [false, true] {
        let mut state = realm();
        let id = veteran(&mut state, "Pudge Butcher", 0, 7);
        if entangled {
            state.players[0].hand.push(card("Entangle Terrain"));
            play(
                &mut state,
                Action::CastAura {
                    hand_idx: 0,
                    anchor_sq: 6,
                },
            );
        }
        assert!(!state.actions(Player::P0).contains(&step(id, 8)));
        veteran(&mut state, "Sisters of Silence", 1, 6);
        check_state_based(&mut state);
        assert!(unit(&state, id).silenced);
        assert_eq!(
            state
                .unit_keywords(unit(&state, id))
                .has(Keywords::IMMOBILE),
            entangled
        );
        assert_eq!(state.actions(Player::P0).contains(&step(id, 8)), !entangled);
        assert_eq!(state.apply(Player::P0, step(id, 8)).is_ok(), !entangled);
    }
}

// Codex, Strikes vs. Multiple Units. The victim stays in the fight with
// one defender. Both strike the attacker simultaneously.
fn two_defenders(state: &mut GameState, attacker_id: u16, target_id: u16, guard: u16) {
    play(
        state,
        Action::AttackUnit {
            attacker_id,
            target_id,
        },
    );
    let units = 1 << state.unit_index(guard).unwrap();
    play(state, Action::Defend { units });
    play(state, Action::StayInFight { stay: true });
    assert_eq!(state.action_player(), 0);
}

#[test]
fn a_single_strike_can_split_every_way_and_one_ward_prevents_both_return_strikes() {
    for power in 1i16..=8 {
        let mut state = realm();
        let attacker = veteran(&mut state, "Bosk Troll", 0, 7);
        unit_mut(&mut state, attacker).power_mod = (power - 3) as i8;
        unit_mut(&mut state, attacker).ward = true;
        let [target, guard] = [0, 1].map(|_| {
            let id = veteran(&mut state, "Brown Bears", 1, 7);
            unit_mut(&mut state, id).power_mod = 10;
            id
        });
        two_defenders(&mut state, attacker, target, guard);
        let offers = state.actions(Player::P0);
        for amount in -1..=power + 1 {
            let mut branch = state.clone();
            // Giving the entire strike to the guard is how zero is assigned.
            let split = if amount == 0 {
                Action::AllocateDamage {
                    target_id: guard,
                    amount: power,
                }
            } else {
                Action::AllocateDamage {
                    target_id: target,
                    amount,
                }
            };
            let legal = (0..=power).contains(&amount);
            assert_eq!(offers.contains(&split), legal, "{amount} of {power}");
            assert_eq!(branch.apply(Player::P0, split).is_ok(), legal);
            if legal {
                let damage = [target, guard].map(|id| unit(&branch, id).damage);
                assert_eq!(damage, [amount, power - amount]);
                let attacker = unit(&branch, attacker);
                assert_eq!((attacker.ward, attacker.damage), (false, 0));
            }
        }
    }
}

#[test]
fn phantasmal_shade_is_struck_even_when_assigned_no_damage() {
    let mut state = realm();
    let attacker = veteran(&mut state, "Bosk Troll", 0, 7);
    let target = veteran(&mut state, "Brown Bears", 1, 7);
    let shade = veteran(&mut state, "Phantasmal Shade", 1, 7);
    two_defenders(&mut state, attacker, target, shade);
    play(
        &mut state,
        Action::AllocateDamage {
            target_id: target,
            amount: 3,
        },
    );
    assert_eq!(unit(&state, target).damage, 3);
    assert!(state.unit_index(shade).is_none(), "struck for zero");
}

#[test]
fn only_strictly_weaker_allies_can_be_carried_using_average_split_power() {
    for delta in -2..=3 {
        let mut state = realm();
        let unit_id = veteran(&mut state, "Haast Eagle", 0, 7);
        let knight = veteran(&mut state, "Brother Knight", 0, 7);
        unit_mut(&mut state, knight).power_mod = delta;
        let action = Action::PickUpCargo {
            unit_id,
            units: 1 << state.unit_index(knight).unwrap(),
            artifacts: 0,
        };
        let weaker = (3 + 2) / 2 + delta < 3;
        assert_eq!(state.actions(Player::P0).contains(&action), weaker);
        assert_eq!(state.apply(Player::P0, action).is_ok(), weaker);
    }
}

// Codex, Zero. No positive damage means no damage event or Ward loss.
// Phantasmal Shade still reacts to a zero-power strike.
#[test]
fn zero_power_is_nonlethal_until_positive_damage_and_zero_damage_preserves_ward() {
    for amount in [0, 1] {
        let mut state = realm();
        let id = veteran(&mut state, "Grandmaster Wizard", 0, 7);
        let protected = veteran(&mut state, "Holy Warrior", 1, 7);
        check_state_based(&mut state);
        assert_eq!(state.unit_power(unit(&state, id)), 0);
        assert!(unit(&state, protected).ward);
        deal_damage_to_unit_id(&mut state, protected, amount);
        deal_damage_to_unit_id(&mut state, id, amount);
        check_state_based(&mut state);
        assert_eq!(unit(&state, protected).ward, amount == 0);
        assert_eq!(state.unit_index(id).is_some(), amount == 0);
        if amount == 0 {
            let shade = veteran(&mut state, "Phantasmal Shade", 1, 7);
            strike_unit(&mut state, id, shade);
            check_state_based(&mut state);
            assert!(state.unit_index(shade).is_none());
        }
    }
}

// Codex, Wounded. A changed maximum replaces the printed life total.
// Minions compare damage marks even if their life field is different.
#[test]
fn wounds_use_current_maximum_life_only_for_avatars() {
    use sorcery_engine::catalog::minion_conditions::set_avatar_max_life;
    let mut state = realm();
    for owner in [0, 1] {
        let avatar = state.players[usize::from(owner)].avatar_unit_id;
        let troll = veteran(&mut state, "Bosk Troll", owner, 6);
        for maximum in [1, 7, 20, 24] {
            set_avatar_max_life(&mut state, owner, maximum);
            for life in 0..=maximum {
                for damage in [0, 1, 2] {
                    for id in [avatar, troll] {
                        let u = unit_mut(&mut state, id);
                        u.life = life;
                        u.damage = damage;
                        let wounded = if id == avatar {
                            life < maximum
                        } else {
                            damage > 0
                        };
                        assert_eq!(u.is_wounded(), wounded);
                    }
                }
            }
        }
    }
}

fn grant_with_bust(state: &mut GameState, unit_id: u16, source: &str) {
    use sorcery_engine::engine::CemeteryCard;
    state.players[0].cemetery.push(card(source));
    state.players[0].hand.push(card("The Pallid Bust"));
    play(
        state,
        Action::CastCarriedArtifact {
            hand_idx: 0,
            unit_id,
        },
    );
    play(
        state,
        Action::ChooseCemeteryCard {
            card: Some(CemeteryCard { owner: 0, index: 0 }),
        },
    );
}

// Codex, Silenced. A printed Sawbones loses its healing ability under
// Sister Stefánia. The same ability from a carried Bust stays active.
#[test]
fn a_granted_sawbones_heals_nearby_survivors_even_when_the_bearer_is_silenced() {
    for granted in [false, true] {
        for silenced in [true, false] {
            let mut state = realm();
            let name = if granted { "Bosk Troll" } else { "Sawbones" };
            let host = veteran(&mut state, name, 0, 7);
            if granted {
                grant_with_bust(&mut state, host, "Sawbones");
            }
            if silenced {
                veteran(&mut state, "Sister Stefánia", 1, 6);
            }
            let ally = veteran(&mut state, "Amazon Warriors", 0, 8);
            let enemy = veteran(&mut state, "Amazon Warriors", 1, 8);
            let distant = veteran(&mut state, "Amazon Warriors", 0, 9);
            check_state_based(&mut state);
            assert_eq!(unit(&state, host).silenced, silenced);
            for target in [enemy, distant, ally] {
                deal_damage_to_unit_id(&mut state, target, 1);
                let healed = target == ally && (granted || !silenced);
                assert_eq!(
                    unit(&state, target).damage,
                    i16::from(!healed),
                    "granted {granted}, silenced {silenced}, target {target}"
                );
            }
            deal_damage_to_unit_id(&mut state, ally, 5);
            check_state_based(&mut state);
            assert!(state.unit_index(ally).is_none());
        }
    }
}

// Codex, Split Power. The Pallid Bust lends a Monster's type to a Knight,
// making both unequal-power orders legal for Abyssal Assault.
#[test]
fn a_monster_with_split_power_allocates_the_rounded_average_for_abyssal_assault() {
    for (knight, expected) in [
        ("Brother Knight", 2),
        ("White Knight", 4),
        ("Black Knight", 4),
    ] {
        let mut state = realm();
        let unit_id = veteran(&mut state, knight, 0, 6);
        let victim = veteran(&mut state, "Ten-tonne Slug", 1, 7);
        grant_with_bust(&mut state, unit_id, "Horrible Hybrids");
        cast(&mut state, "Abyssal Assault", None, None);
        play(&mut state, Action::ChooseUnit { unit_id });
        let point = Action::ChooseTarget {
            target_id: Some(victim),
        };
        for n in 0..=expected {
            let available = state.actions(Player::P0).contains(&point);
            assert_eq!(available, n < expected, "{knight} after {n} points");
            if !available {
                break;
            }
            play(&mut state, point);
        }
        assert_eq!(unit(&state, victim).damage, expected);
        assert!(!state.has_pending_response());
    }
}

// Codex, Square. A "square near it" is measured on the grid, including
// the subsurface and void. The source is on the surface in all cases.
#[test]
fn a_nearby_square_reaches_every_region_but_still_excludes_the_next_ring() {
    for (region, name) in [
        (Region::Surface, "Brown Bears"),
        (Region::Underground, "Cave Trolls"),
        (Region::Underwater, "Sea Witch"),
        (Region::Void, "Barging Barghest"),
    ] {
        let mut state = realm();
        let unit_id = veteran(&mut state, "Horrible Hybrids", 0, 6);
        let [near, far] = [7, 8].map(|sq| {
            match region {
                Region::Underwater => site(&mut state, "Stream", 1, sq),
                Region::Void => state.sites[sq as usize] = None,
                _ => site(&mut state, "Valley", 1, sq),
            }
            summon_token_at(&mut state, name, 1, sq, region).unwrap()
        });
        cast(&mut state, "Abyssal Assault", None, None);
        play(&mut state, Action::ChooseUnit { unit_id });
        let point = |id| Action::ChooseTarget {
            target_id: Some(id),
        };
        assert!(!state.actions(Player::P0).contains(&point(far)), "{region:?}");
        assert!(state.apply(Player::P0, point(far)).is_err());
        play(&mut state, point(near));
        play(&mut state, Action::ChooseTarget { target_id: None });
        assert_eq!(
            (unit(&state, near).damage, unit(&state, far).damage),
            (1, 0)
        );
    }
}

// Codex, Silenced, Special Ability and Stronger. The Pallid Bust gives
// Sir Kay's attack trigger to a bearer with its own unequal printed stats.
// The recipient still has that ability if its printed abilities are silenced.
#[test]
fn sir_kays_granted_trigger_compares_both_units_by_their_rounded_average() {
    for attacker in ["Sir Kay", "White Knight", "Black Knight"] {
        for (victim, weaker) in [
            ("Bosk Troll", true),
            ("Brother Knight", true),
            ("White Knight", false),
            ("Black Knight", false),
        ] {
            let mut state = realm();
            let attacker_id = veteran(&mut state, attacker, 0, 6);
            let target_id = veteran(&mut state, victim, 1, 6);
            veteran(&mut state, "Field Laborers", 1, 7);
            if attacker != "Sir Kay" {
                grant_with_bust(&mut state, attacker_id, "Sir Kay");
            }
            for silenced in [false, true] {
                let mut branch = state.clone();
                if silenced {
                    veteran(&mut branch, "Sisters of Silence", 0, 5);
                    check_state_based(&mut branch);
                    assert!(unit(&branch, attacker_id).silenced);
                }
                play(
                    &mut branch,
                    Action::AttackUnit {
                        attacker_id,
                        target_id,
                    },
                );
                assert!(branch.actions(Player::P1).contains(&Action::Defend { units: 0 }));
                let should_untap = weaker && (!silenced || attacker != "Sir Kay");
                assert_eq!(
                    !unit(&branch, attacker_id).tapped,
                    should_untap,
                    "{attacker} vs {victim} silenced={silenced}"
                );
            }
        }
    }
}

// Codex, Strongest. The active player decides which of two tied minions
// is strongest, even if the opposing Knight earns the draw on defense.
#[test]
fn pellinore_cannot_assume_the_victim_was_the_strongest_when_tied() {
    use sorcery_engine::engine::DeckChoice;
    for controller in [0, 1] {
        let mut state = realm();
        let knight = veteran(&mut state, "Sir Pellinore", controller, 7);
        let victim = veteran(&mut state, "Foot Soldier", 1 - controller, 7);
        veteran(&mut state, "Foot Soldier", 1 - controller, 15);
        let (attacker_id, target_id) = if controller == 0 {
            (knight, victim)
        } else {
            (victim, knight)
        };
        play(
            &mut state,
            Action::AttackUnit {
                attacker_id,
                target_id,
            },
        );
        if state.actions(Player::P1).contains(&Action::Defend { units: 0 }) {
            play(&mut state, Action::Defend { units: 0 });
        }
        assert!(state.unit_index(victim).is_none());
        let draw = Action::ChooseDeck {
            deck: Some(DeckChoice::Spellbook),
        };
        assert!(state.has_pending_response());
        assert_eq!(state.action_player(), 0);
        let choices = state.actions(Player::P0);
        assert!(
            !choices.contains(&draw),
            "choose which tied minion is strongest before drawing"
        );
        let mut can_draw = false;
        let mut can_finish = false;
        for action in choices {
            let mut branch = state.clone();
            play(&mut branch, action);
            can_draw |= branch.actions(Player::try_from(controller).unwrap()).contains(&draw);
            can_finish |= !branch.has_pending_response();
        }
        assert!(can_draw && can_finish);
    }
}

// Codex, Special Ability. The printed and granted attack triggers coexist,
// regardless of which card was put beneath The Pallid Bust.
#[test]
fn a_granted_attack_trigger_does_not_replace_the_original_one() {
    for (bearer, grant) in [
        ("Captain Baldassare", "Sir Kay"),
        ("Sir Kay", "Captain Baldassare"),
    ] {
        let mut state = realm();
        let attacker_id = veteran(&mut state, bearer, 0, 6);
        let target_id = veteran(&mut state, "Foot Soldier", 1, 6);
        veteran(&mut state, "Field Laborers", 1, 7);
        grant_with_bust(&mut state, attacker_id, grant);
        play(
            &mut state,
            Action::AttackUnit {
                attacker_id,
                target_id,
            },
        );
        assert!(!unit(&state, attacker_id).tapped, "{bearer}");
        assert_eq!(state.players[1].cemetery.len(), 3, "{bearer}");
        assert!(state.actions(Player::P1).contains(&Action::Defend { units: 0 }));
    }
}

// Codex, Strongest. The same tie-break governs every trigger caused by the
// same death, even across two different sources of Sir Pellinore's text.
#[test]
fn a_shared_kill_uses_one_ranking_for_both_strongest_triggers() {
    use sorcery_engine::engine::DeckChoice;
    // Blue Knight and Pellinore both enter with Lances and strike together.
    // Black Knight gains the trigger after entry, but has no Lance and
    // never strikes a victim already killed by Pellinore's first strike.
    for (bearer, credited) in [("Blue Knight", 2), ("Black Knight", 1)] {
        let mut state = realm();
        let first = veteran(&mut state, "Sir Pellinore", 0, 7);
        let second = veteran(&mut state, bearer, 0, 7);
        grant_with_bust(&mut state, second, "Sir Pellinore");
        let attacker_id = veteran(&mut state, "Scent Hounds", 1, 7);
        let tied = veteran(&mut state, "Scent Hounds", 1, 15);
        state.active_player = 1;
        play(
            &mut state,
            Action::AttackUnit {
                attacker_id,
                target_id: first,
            },
        );
        let units = 1 << state.unit_index(second).unwrap();
        play(&mut state, Action::Defend { units });
        play(&mut state, Action::StayInFight { stay: true });
        assert!(state.unit_index(attacker_id).is_none());
        let choices = [attacker_id, tied].map(|unit_id| Action::ChooseUnit { unit_id });
        assert_eq!(super::zones::see(&state, 1).visible_choices, choices);
        assert!(super::zones::see(&state, 0).visible_choices.is_empty());
        for (choice, count) in [(choices[0], credited), (choices[1], 0)] {
            let mut branch = state.clone();
            assert_eq!(branch.action_player(), 1);
            play(&mut branch, choice);
            for _ in 0..count {
                assert_eq!(branch.action_player(), 0, "{bearer}");
                play(
                    &mut branch,
                    Action::ChooseDeck {
                        deck: Some(DeckChoice::Spellbook),
                    },
                );
            }
            assert!(!branch.has_pending_response());
            assert_eq!(branch.players[0].hand.len(), count);
        }
    }
}

// Codex, Zero. A strike still occurs at zero power, but damage triggers
// count only positive damage left after prevention.
#[test]
fn zero_or_prevented_damage_cannot_heal_flagellant_or_raise_a_skeleton() {
    for (name, power) in [("Grandmaster Wizard", 0), ("Foot Soldier", 1)] {
        for protected in [false, true] {
            let mut state = realm();
            avatar_mut(&mut state, 1).life = 15;
            let attacker = veteran(&mut state, name, 0, 6);
            let army = veteran(&mut state, "Army of the Dead", 1, 6);
            let flagellant = veteran(&mut state, "Flagellant", 1, 6);
            if protected {
                veteran(&mut state, "Shield Maidens", 1, 7);
            }
            let dealt = if protected { 0 } else { power };
            for victim in [army, flagellant] {
                strike_unit(&mut state, attacker, victim);
                check_state_based(&mut state);
                assert_eq!(unit(&state, victim).damage, dealt);
            }
            assert_eq!(state.avatar_of(1).unwrap().life, 15 + dealt);
            let skeletons = state
                .units
                .iter()
                .filter(|u| u.card == card("Skeleton"))
                .count();
            assert_eq!(skeletons, usize::from(dealt > 0));
        }
    }
}

// Codex, Split Power. Chaos Twister uses the same power at every possible
// landing square, even when the thrown Knight is killed by its own landing.
#[test]
fn chaos_twister_uses_rounded_power_for_the_thrown_knight_and_its_bystander() {
    for (name, expected, survives) in [
        ("Brother Knight", 2, false),
        ("White Knight", 4, true),
        ("Black Knight", 4, false),
    ] {
        let mut state = realm();
        let knight = veteran(&mut state, name, 1, 7);
        let witnesses: Vec<_> = (0..20)
            .map(|sq| veteran(&mut state, "Ten-tonne Slug", 0, sq))
            .collect();
        cast(&mut state, "Chaos Twister", None, Some(knight));
        let hits: Vec<_> = witnesses
            .iter()
            .filter_map(|&id| {
                let u = unit(&state, id);
                (u.damage > 0).then_some((u.sq, u.damage))
            })
            .collect();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].1, expected);
        assert_eq!(state.unit_index(knight).is_some(), survives);
        if survives {
            let survivor = unit(&state, knight);
            assert_eq!((survivor.sq, survivor.damage), hits[0]);
        }
    }
}

// Codex, Zero and Storyline. A zero-cost response still triggers the Ring.
// The original attack keeps both triggers while the response resolves.
#[test]
fn a_zero_mana_dodge_roll_triggers_the_ring_before_the_held_attack_resumes() {
    use sorcery_engine::effects::conjure_artifact_for;
    use sorcery_engine::engine::{CastSource, ResponseTarget};
    let mut state = realm();
    let attacker_id = veteran(&mut state, "Sir Kay", 0, 7);
    let target_id = veteran(&mut state, "Foot Soldier", 1, 7);
    grant_with_bust(&mut state, attacker_id, "Captain Baldassare");
    let caster_id = state.players[1].avatar_unit_id;
    avatar_mut(&mut state, 1).sq = 8;
    avatar_mut(&mut state, 1).life = 15;
    for sq in [8, 9] {
        site(&mut state, "Pond", 1, sq);
    }
    conjure_artifact_for(
        &mut state,
        "Ring of Morrigan",
        1,
        8,
        Region::Surface,
        Some(caster_id),
    );
    let roll = card("Dodge Roll");
    state.players[1].hand.push(roll);
    play(
        &mut state,
        Action::AttackUnit {
            attacker_id,
            target_id,
        },
    );
    assert_eq!(state.available_mana(1), 0);
    play(
        &mut state,
        Action::CastResponse {
            source: CastSource::Hand(0),
            caster_id,
            target: ResponseTarget::AttackedAlly,
        },
    );
    assert_eq!(state.available_mana(1), 0);
    assert!(state.players[1].hand.is_empty());
    let evade = Action::Evade {
        dest: Some(surface(12)),
    };
    assert!(!state.actions(Player::P1).contains(&evade));
    play(
        &mut state,
        Action::ChooseTarget {
            target_id: Some(attacker_id),
        },
    );
    assert_eq!(state.avatar_of(1).unwrap().life, 16);
    assert_eq!(unit(&state, attacker_id).damage, 1);
    assert!(unit(&state, attacker_id).tapped);
    assert!(state.players[1].cemetery.is_empty());
    play(&mut state, evade);
    assert_eq!(unit(&state, target_id).sq, 12);
    assert!(!unit(&state, attacker_id).tapped);
    assert_eq!(
        state.players[1].cemetery.as_slice(),
        [
            roll,
            card("Bosk Troll"),
            card("Bosk Troll"),
            card("Bosk Troll")
        ]
    );
}
