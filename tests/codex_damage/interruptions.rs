use super::*;
use sorcery_engine::effects::conjure_artifact_for;
use sorcery_engine::engine::{
    Activation, DamagePrevention, DamageRedirect, HandChoice, PreventionKind,
};

fn turtles(s: &mut GameState, seat: u8, sq: u8) -> u16 {
    let id = minion(s, "Tufted Turtles", seat, sq);
    get_mut(s, id).ward = true;
    id
}

fn prevent(unit_id: u16, effect: DamagePrevention) -> Action {
    Action::ChooseDamagePrevention { unit_id, effect }
}

const SHELL: DamagePrevention = DamagePrevention::Spend(PreventionKind::Printed);

fn supply(s: &mut GameState, name: &str) {
    let seat = s.active_player;
    for (sq, site) in s.sites.iter_mut().enumerate() {
        let face = ["Valley", "Spire", "Arid Desert", "Stream"][sq % 4];
        *site = Some(Site::played(card(face), seat, sq as u8));
    }
    s.players[s.active_player as usize].hand.push(card(name));
    s.gain_mana(s.active_player, 20);
}

fn cast(s: &mut GameState, name: &str, target: u16) {
    supply(s, name);
    let seat = s.active_player;
    let caster_id = s.players[seat as usize].avatar_unit_id;
    act(
        s,
        seat,
        Action::CastMagic {
            hand_idx: 0,
            caster_id,
            target_sq: None,
            target_unit: Some(target),
        },
    );
}

// Codex, Redirecting Damage. The recipient of the hit can change without
// changing which unit the next instruction pulls.
#[test]
fn a_harpoon_pulls_its_original_target_only_after_the_redirect() {
    for seat in [0, 1] {
        let mut s = realm(seat);
        s.sites[8] = Some(Site::played(card("Stream"), seat, 8));
        let source_id = minion(&mut s, "Ormund Harpooneers", seat, 7);
        let victim = minion(&mut s, "Bosk Troll", 1 - seat, 8);
        let guards = [3, 13].map(|sq| minion(&mut s, "Sir Gawain", 1 - seat, sq));
        act(
            &mut s,
            seat,
            Action::ActivateAbility {
                source_id,
                ability: Activation::PullUnit { unit_id: victim },
            },
        );
        assert_eq!(get(&s, victim).sq, 8);
        for guard in guards {
            let mut b = s.clone();
            act(
                &mut b,
                1 - seat,
                Action::ChooseDamageRedirect {
                    from: victim,
                    choice: Some(DamageRedirect::Printed { unit_id: guard }),
                },
            );
            assert_eq!((get(&b, victim).sq, get(&b, victim).damage), (7, 0));
            for (id, sq) in guards.into_iter().zip([3, 13]) {
                assert_eq!(
                    (get(&b, id).sq, get(&b, id).damage),
                    (sq, i16::from(guard == id))
                );
            }
            assert!(!b.has_pending_response());
        }
    }
}

// Codex, Preventing Damage and End Phase. An Aura dealing damage on turn end
// leaves both prevention methods available until the bearer chooses.
#[test]
fn cursed_iron_waits_for_the_bearer_before_passing_the_turn() {
    for seat in [0, 1] {
        let mut s = realm(seat);
        let bearer = turtles(&mut s, seat, 6);
        conjure_artifact_for(
            &mut s,
            "Amulet of Niniane",
            seat,
            6,
            Region::Surface,
            Some(bearer),
        );
        supply(&mut s, "Cursed Iron");
        act(
            &mut s,
            seat,
            Action::CastAura {
                hand_idx: 0,
                anchor_sq: 6,
            },
        );
        act(&mut s, seat, Action::EndTurn);
        assert_eq!(s.active_player, seat);
        for method in [SHELL, DamagePrevention::Ward] {
            let mut b = s.clone();
            act(&mut b, seat, prevent(bearer, method));
            assert_eq!(get(&b, bearer).ward, method == SHELL);
            assert_eq!(b.active_player, 1 - seat);
        }
    }
}

// Codex, Simultaneous Damage. Site damage to the whole location waits for
// every decision, independent of the order the minions entered the realm.
#[test]
fn stinging_kelp_waits_for_both_players_before_dealing_any_damage() {
    for seat in [0, 1] {
        let mut s = realm(seat);
        s.sites[2] = None;
        s.sites[3] = Some(Site::played(card("Pond"), seat, 3));
        s.sites[1] = Some(Site::played(card("Valley"), seat, 1));
        let enemy = turtles(&mut s, 1 - seat, 3);
        let other = minion(&mut s, "Bosk Troll", 1 - seat, 3);
        let ally = turtles(&mut s, seat, 3);
        s.players[seat as usize].hand.push(card("Stinging Kelp"));
        act(&mut s, seat, Action::AvatarPlaySite { hand_idx: 0, sq: 2 });
        act(&mut s, seat, Action::ChooseSquare { sq: Some(3) });
        assert_eq!(get(&s, other).damage, 0);
        assert!(choices(&s, 1 - seat).is_empty());
        act(&mut s, seat, prevent(ally, SHELL));
        assert_eq!(get(&s, other).damage, 0);
        act(&mut s, 1 - seat, prevent(enemy, DamagePrevention::Ward));
        assert_eq!(get(&s, other).damage, 1);
        assert!(get(&s, ally).ward);
        assert!(!get(&s, enemy).ward);
        assert!(!s.has_pending_response());
    }
}

// Codex, New Events Interrupt the Storyline. Declining the discard is a
// separate choice from preventing damage or choosing an attack.
#[test]
fn a_toll_can_be_prevented_before_the_move_and_attack_resumes() {
    for seat in [0, 1] {
        let mut s = realm(seat);
        s.sites[7] = Some(Site::played(card("Troll Bridge"), 1 - seat, 7));
        let unit_id = turtles(&mut s, seat, 6);
        s.players[seat as usize].hand.push(card("Zap!"));
        act(
            &mut s,
            seat,
            Action::MoveUnit {
                unit_id,
                dest: surface(7),
            },
        );
        act(
            &mut s,
            seat,
            Action::ChooseHandCard {
                choice: HandChoice::DeclineDiscard,
            },
        );
        for method in [SHELL, DamagePrevention::Ward] {
            let mut b = s.clone();
            act(&mut b, seat, prevent(unit_id, method));
            assert_eq!(get(&b, unit_id).ward, method == SHELL);
            assert_eq!(get(&b, unit_id).damage, 0);
            act(
                &mut b,
                seat,
                Action::ChooseMoveAttack {
                    attacker_id: unit_id,
                    target: None,
                },
            );
            assert!(!b.has_pending_response());
        }
    }
}

// Codex, Modifying Damage. The landing has happened. Damage at that
// location is still pending, including the thrown unit's own damage.
#[test]
fn a_twister_lands_once_before_anyone_at_the_destination_takes_damage() {
    for seat in [0, 1] {
        let mut s = realm(seat);
        let knight = minion(&mut s, "White Knight", 1 - seat, 7);
        let observers: Vec<_> = (0..20).map(|sq| turtles(&mut s, seat, sq)).collect();
        cast(&mut s, "Chaos Twister", knight);
        let sq = get(&s, knight).sq;
        let struck = observers[usize::from(sq)];
        assert_eq!(get(&s, knight).damage, 0);
        act(&mut s, seat, prevent(struck, DamagePrevention::Ward));
        assert_eq!((get(&s, knight).sq, get(&s, knight).damage), (sq, 4));
        for id in observers {
            assert_eq!(get(&s, id).ward, id != struck);
        }
        assert!(!s.has_pending_response());
    }
}

// Codex, Redirecting Damage and Draw. Both reveals resolve before the
// damage choice. Neither branch of the choice can draw those cards twice.
#[test]
fn a_guard_may_take_the_damage_after_the_two_revealed_draws() {
    for seat in [0, 1] {
        let mut s = realm(seat);
        let defender = 1 - seat;
        let from = s.players[defender as usize].avatar_unit_id;
        get_mut(&mut s, from).sq = 7;
        let guard = minion(&mut s, "Royal Bodyguard", defender, 8);
        let revealed = [card("Twist of Fate"), card("Sleep")];
        s.players[defender as usize]
            .spellbook
            .extend(revealed.into_iter().rev());
        cast(&mut s, "Searing Truth", from);
        assert_eq!(s.players[defender as usize].hand, revealed);
        assert_eq!(get(&s, from).life, 20);
        for accept in [false, true] {
            let mut b = s.clone();
            let choice = accept.then_some(DamageRedirect::Printed { unit_id: guard });
            act(
                &mut b,
                defender,
                Action::ChooseDamageRedirect { from, choice },
            );
            assert_eq!(b.players[defender as usize].hand, revealed);
            assert_eq!(get(&b, from).life, if accept { 20 } else { 18 });
            assert_eq!(get(&b, guard).damage, if accept { 2 } else { 0 });
            assert!(!b.has_pending_response());
        }
    }
}

fn sword(strike_is_attack: bool) {
    for seat in [0, 1] {
        let mut s = realm(seat);
        let name = if strike_is_attack {
            "Foot Soldier"
        } else {
            "Gloam Toads"
        };
        let attacker_id = minion(&mut s, name, seat, 6);
        conjure_artifact_for(
            &mut s,
            "Flaming Sword",
            seat,
            6,
            Region::Surface,
            Some(attacker_id),
        );
        let target_id = minion(
            &mut s,
            "Ten-tonne Slug",
            1 - seat,
            if strike_is_attack { 6 } else { 7 },
        );
        // Survive both a normal attack and the Toads' seven-point strike.
        get_mut(&mut s, target_id).power_mod = 2;
        let bystander = turtles(&mut s, 1 - seat, 6);
        get_mut(&mut s, bystander).tapped = true;
        let action = if strike_is_attack {
            Action::AttackUnit {
                attacker_id,
                target_id,
            }
        } else {
            Action::ActivateAbility {
                source_id: attacker_id,
                ability: Activation::Printed {
                    slot: 0,
                    target_unit: Some(target_id),
                    target_sq: Some(6),
                },
            }
        };
        act(&mut s, seat, action);
        let damage = get(&s, target_id).damage;
        assert!(damage > 0);
        for method in [SHELL, DamagePrevention::Ward] {
            let mut b = s.clone();
            act(&mut b, 1 - seat, prevent(bystander, method));
            assert_eq!(get(&b, bystander).ward, method == SHELL);
            assert_eq!(get(&b, bystander).damage, 0);
            assert_eq!(get(&b, target_id).damage, damage);
            assert!(!b.has_pending_response());
        }
    }
}

// Codex, Strike. The artifact deals its own damage after a strike.
// Its recipients get prevention choices in and out of combat.
#[test]
fn flaming_sword_damage_in_a_fight_has_its_own_prevention_step() {
    sword(true);
}

#[test]
fn flaming_sword_damage_after_an_ability_has_its_own_prevention_step() {
    sword(false);
}

// Codex, Projectiles and Preventing Damage. A projectile hits only the
// chosen enemy. Each bystander waits for its own prevention decision.
#[test]
fn a_ranged_sword_waits_for_all_bystanders_before_the_archers_step() {
    use sorcery_engine::grid::CardinalDirection;
    for seat in [0, 1] {
        let mut s = realm(seat);
        let archer = minion(&mut s, "Kite Archer", seat, 6);
        conjure_artifact_for(
            &mut s,
            "Flaming Sword",
            seat,
            6,
            Region::Surface,
            Some(archer),
        );
        let target = minion(&mut s, "Ten-tonne Slug", 1 - seat, 7);
        let bystanders = [(); 2].map(|_| turtles(&mut s, 1 - seat, 7));
        let witness = minion(&mut s, "Ten-tonne Slug", 1 - seat, 7);
        act(
            &mut s,
            seat,
            Action::ShootRanged {
                unit_id: archer,
                direction: CardinalDirection::East,
            },
        );
        act(
            &mut s,
            seat,
            Action::ChooseProjectileHit { unit_id: target },
        );
        let damage = get(&s, target).damage;
        assert!(damage > 0);
        for [first, last] in [bystanders, [bystanders[1], bystanders[0]]] {
            let mut b = s.clone();
            assert!(choices(&b, seat).is_empty());
            act(&mut b, 1 - seat, prevent(first, SHELL));
            assert_eq!(get(&b, witness).damage, 0);
            act(&mut b, 1 - seat, prevent(last, DamagePrevention::Ward));
            assert_eq!(get(&b, witness).damage, damage);
            assert!(get(&b, first).ward);
            assert!(!get(&b, last).ward);
            act(&mut b, seat, Action::ChooseStep { dest: None });
            assert!(!b.has_pending_response());
        }
    }
}

// Codex, Draw and Modifying Damage. The revealed card belongs to the
// bearer before the choice, and preventing its damage cannot repeat the draw.
#[test]
fn an_artifact_reveal_gives_the_bearer_both_prevention_options() {
    for seat in [0, 1] {
        let mut s = realm(seat);
        let bearer = turtles(&mut s, seat, 6);
        conjure_artifact_for(
            &mut s,
            "Pnakotic Manuscript",
            seat,
            6,
            Region::Surface,
            Some(bearer),
        );
        let source_id = s.artifacts[0].id;
        let revealed = card("Firebolts");
        s.players[seat as usize].spellbook.push(revealed);
        act(
            &mut s,
            seat,
            Action::ActivateAbility {
                source_id,
                ability: Activation::Printed {
                    slot: 0,
                    target_sq: None,
                    target_unit: None,
                },
            },
        );
        assert!(get(&s, bearer).tapped);
        assert_eq!(s.players[seat as usize].hand, [revealed]);
        for method in [SHELL, DamagePrevention::Ward] {
            let mut b = s.clone();
            act(&mut b, seat, prevent(bearer, method));
            assert_eq!(get(&b, bearer).ward, method == SHELL);
            assert_eq!(get(&b, bearer).damage, 0);
            assert_eq!(b.players[seat as usize].hand, [revealed]);
            assert!(!b.has_pending_response());
        }
    }
}

// Codex, New Events Interrupt the Storyline. A draw trigger and a damage
// choice interrupt the same spell. The physical card finishes exactly once.
#[test]
fn the_reveal_spell_survives_a_draw_trigger_and_a_redirect_in_order() {
    for seat in [0, 1] {
        let mut s = realm(seat);
        let enemy = 1 - seat;
        let from = s.players[enemy as usize].avatar_unit_id;
        get_mut(&mut s, from).sq = 7;
        let guard = minion(&mut s, "Royal Bodyguard", enemy, 8);
        let first = minion(&mut s, "Brown Bears", enemy, 9);
        let second = minion(&mut s, "Brown Bears", enemy, 10);
        get_mut(&mut s, guard).tapped = true;
        conjure_artifact_for(
            &mut s,
            "Chains of Prometheus",
            seat,
            6,
            Region::Surface,
            None,
        );
        s.players[enemy as usize]
            .spellbook
            .extend([card("Sleep"); 2]);
        let count = |b: &GameState| {
            b.players[seat as usize]
                .cemetery
                .iter()
                .filter(|&&id| id == card("Searing Truth"))
                .count()
        };
        cast(&mut s, "Searing Truth", from);
        assert_eq!(s.players[enemy as usize].hand.len(), 1);
        assert_eq!(count(&s), 0);
        act(&mut s, seat, Action::ChooseUnit { unit_id: first });
        assert!(get(&s, first).tapped && get(&s, second).tapped);
        assert_eq!(s.players[enemy as usize].hand.len(), 2);
        assert_eq!(count(&s), 0);
        act(
            &mut s,
            enemy,
            Action::ChooseDamageRedirect {
                from,
                choice: Some(DamageRedirect::Printed { unit_id: guard }),
            },
        );
        assert_eq!(get(&s, from).life, 20);
        assert_eq!(get(&s, guard).damage, 2);
        assert_eq!(count(&s), 1);
        assert!(!s.has_pending_response());
    }
}
