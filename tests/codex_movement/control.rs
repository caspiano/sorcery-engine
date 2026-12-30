//! Codex, Ownership and Control. King Arthur's FAQ explicitly distinguishes
//! a relic's controller from its bearer, both during an override and after it.
use sorcery_engine::session::Player;
use super::*;
use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::abilities_layer::{GrantDuration, grant_abilities, remove_mask};
use sorcery_engine::ecs::observation::observe;
use sorcery_engine::grid::{Border, CardinalDirection, bit};
use sorcery_engine::state::Aura;

fn pickup(state: &mut GameState, name: &str, holder: u8, id: u16) -> u16 {
    state.active_player = holder;
    let item = artifact(state, name, 1 - holder, surface(unit(state, id).sq), None);
    act(
        state,
        holder,
        Action::PickUp {
            unit_id: id,
            artifact_id: item,
        },
    );
    item
}

// Banner applies its own effect. With Arthur active, the bearer counts
// as an enemy at its location. Torch and Pitchfork grants text to the bearer.
#[test]
fn an_enemy_bearing_a_relic_blocks_the_owners_banner_but_keeps_bearer_abilities() {
    for holder in [0, 1] {
        for name in ["Pendragon Banner", "Torch and Pitchfork"] {
            let mut s = realm();
            let bearer = put(&mut s, "Bosk Troll", holder, surface(7));
            let friend = put(&mut s, "Foot Soldier", holder, surface(8));
            let other = put(&mut s, "Foot Soldier", 1 - holder, surface(8));
            let id = pickup(&mut s, name, holder, bearer);
            let item = id.try_into().unwrap();
            let arthur = put(&mut s, "King Arthur", 1 - holder, surface(14));
            for active in [false, true, false, true] {
                unit_mut(&mut s, arthur).disabled = !active;
                settle(&mut s);
                let controller = if active { 1 - holder } else { holder };
                assert_eq!(s.realm.controller(item), Some(controller));
                assert_eq!(s.realm.entity(item).unwrap().carrier(), Some(bearer));
                let boosted = name == "Torch and Pitchfork" || !active;
                assert_eq!(
                    s.unit_power(unit(&s, friend)),
                    1 + i16::from(boosted),
                    "{name} active {active}"
                );
                assert_eq!(s.unit_power(unit(&s, other)), 1);
            }
            act(
                &mut s,
                holder,
                Action::Drop {
                    unit_id: bearer,
                    artifact_id: id,
                },
            );
            assert_eq!(s.realm.controller(item), None);
            assert_eq!(s.unit_power(unit(&s, friend)), 1);
        }
    }
}

// Codex, Sacrifice. The player paying this cost has insufficient mana
// (Krampus Crew) or life (Demonic Contract) unless they control the Treasure.
fn sole_payment(spell: &str) {
    for holder in [0, 1] {
        let mut s = realm();
        let bearer = put(&mut s, "Bosk Troll", holder, surface(7));
        let item = pickup(&mut s, "Treasure", holder, bearer);
        let giver = put(&mut s, "Bosk Troll", 1 - holder, surface(14));
        grant_abilities(&mut s, giver, card("King Arthur"), GrantDuration::Mask);
        for active in [false, true] {
            unit_mut(&mut s, giver).disabled = !active;
            settle(&mut s);
            let controller = if active { 1 - holder } else { holder };
            let mut dropped = s.clone();
            act(
                &mut dropped,
                holder,
                Action::Drop {
                    unit_id: bearer,
                    artifact_id: item,
                },
            );
            for player in [holder, 1 - holder] {
                for (mut sample, controlled_by) in
                    [(s.clone(), Some(controller)), (dropped.clone(), None)]
                {
                    sample.active_player = player;
                    let seat = usize::from(player);
                    for sq in 0..20 {
                        site(
                            &mut sample,
                            sq,
                            player,
                            if sq % 2 == 0 { "Valley" } else { "Wasteland" },
                        );
                    }
                    sample.players[seat].hand = vec![card(spell)];
                    let avatar = sample.players[seat].avatar_unit_id;
                    unit_mut(&mut sample, avatar).life = 3;
                    put(&mut sample, "Dead of Night Demon", player, surface(3));
                    settle(&mut sample);
                    let mana = sample.available_mana(player);
                    assert!(mana >= 6);
                    if mana > 6 {
                        assert!(sample.pay_mana(player, (mana - 6) as u8));
                    }
                    let cast = if spell == "Krampus Crew" {
                        Action::CastMinion {
                            hand_idx: 0,
                            sq: 5,
                            region: Surface,
                        }
                    } else {
                        Action::CastMagic {
                            hand_idx: 0,
                            caster_id: avatar,
                            target_sq: None,
                            target_unit: None,
                        }
                    };
                    assert_eq!(
                        sample.realm.controller(item.try_into().unwrap()),
                        controlled_by
                    );
                    let payable = controlled_by == Some(player);
                    assert_eq!(
                        sample.actions(Player::try_from(player).unwrap()).contains(&cast),
                        payable,
                        "{spell} holder {holder} player {player} controller {controlled_by:?}"
                    );
                    if !payable {
                        assert!(sample.apply(Player::try_from(player).unwrap(), cast).is_err());
                        continue;
                    }
                    act(&mut sample, player, cast);
                    if spell == "Demonic Contract" {
                        // A single mandatory payment is selected automatically.
                        act(&mut sample, player, Action::ChooseCard { card: None });
                        assert_eq!(unit(&sample, avatar).life, 3);
                    } else {
                        act(
                            &mut sample,
                            player,
                            Action::ChooseArtifact {
                                artifact_id: Some(item),
                            },
                        );
                        assert!(
                            sample
                                .units
                                .iter()
                                .any(|u| u.card == card(spell) && u.controller == player)
                        );
                        assert_eq!(sample.available_mana(player), 0);
                    }
                    assert!(!sample.artifacts.iter().any(|a| a.id == item));
                }
            }
        }
    }
}

#[test]
fn demonic_contract_accepts_a_controlled_treasure_and_excludes_a_loose_one() {
    sole_payment("Demonic Contract");
}

#[test]
fn krampus_crew_checks_control_and_carrying_separately() {
    sole_payment("Krampus Crew");
}

fn check_auras_and_monuments(s: &mut GameState, holder: u8, king: u16, aura: u16, monument: u16) {
    let registry = StaticScriptRegistry::build();
    for active in [true, false, true] {
        unit_mut(s, king).disabled = !active;
        settle(s);
        let controller = if active { 1 - holder } else { holder };
        for id in [aura, monument] {
            let item = id.try_into().unwrap();
            assert_eq!(s.realm.entity(item).unwrap().owner(), 1 - holder);
            assert_eq!(s.realm.controller(item), Some(controller));
        }
        for viewer in [0u8, 1] {
            let board = observe(s, viewer.try_into().unwrap(), &registry);
            let seats = [controller, 1 - holder].map(|seat| Player::try_from(seat).unwrap()).into();
            let row = board.auras.iter().find(|a| a.id == aura).unwrap();
            assert_eq!(
                (row.controller, row.owner.unwrap_or(row.controller)),
                seats
            );
            let item = board.artifacts.iter().find(|a| a.id == monument).unwrap();
            assert_eq!((item.controller, item.owner), seats);
        }
    }
}

#[test]
fn king_arthur_overrides_mesmerism_even_after_the_animated_aura_reverts() {
    for holder in [0, 1] {
        let mut s = realm();
        s.active_player = holder;
        for sq in 0..20 {
            site(&mut s, sq, holder, "Pond");
        }
        let player = usize::from(holder);
        let avatar = s.players[player].avatar_unit_id;
        unit_mut(&mut s, avatar).card = card("Enchantress");
        unit_mut(&mut s, avatar).sq = 5;
        let id = s.alloc_id();
        s.auras.push(Aura {
            id,
            card: card("Wall of Brambles"),
            owner: 1 - holder,
            controller: 1 - holder,
            sq_mask: bit(6) | bit(11),
            entered_turn: 1,
            entered_at: 1,
            border: Some(Border {
                square: 6,
                direction: CardinalDirection::North,
            }),
            animation: None,
            copied_from: None,
            mesmerism: None,
        });
        let victim = put(&mut s, "Foot Soldier", 1 - holder, surface(1));
        s.players[player].hand = vec![card("Shrink"), card("Mesmerism")];
        let cast = |target, target_sq| Action::CastMagic {
            hand_idx: 0,
            caster_id: avatar,
            target_sq,
            target_unit: Some(target),
        };
        act(&mut s, holder, cast(victim, Some(1)));
        act(&mut s, holder, Action::AnimateAura { aura_id: Some(id) });
        act(&mut s, holder, cast(id, None));
        act(&mut s, holder, Action::AnimateAura { aura_id: None });
        assert_eq!(unit(&s, id).controller, holder);
        let monument = artifact(&mut s, "Belfry", 1 - holder, surface(4), None);
        s.artifacts.last_mut().unwrap().controller = holder;
        let king = put(&mut s, "King Arthur", 1 - holder, surface(14));
        check_auras_and_monuments(&mut s, holder, king, id, monument);
        pass_turn(&mut s);
        pass_turn(&mut s);
        assert!(s.unit_index(id).is_none());
        check_auras_and_monuments(&mut s, holder, king, id, monument);
    }
}

// Codex, Printed Ability. A change of form removes printed control, while
// ongoing grants still track the same game object.
#[test]
fn pollimorph_replaces_printed_control_and_preserves_a_grant_on_the_same_minion() {
    for borrowed in [false, true] {
        let mut s = realm();
        let king = "King of the Realm";
        let id = put(
            &mut s,
            if borrowed { "Bosk Troll" } else { king },
            0,
            surface(7),
        );
        if borrowed {
            grant_abilities(&mut s, id, card(king), GrantDuration::Mask);
        }
        let subject = put(&mut s, "Foot Soldier", 1, surface(11));
        settle(&mut s);
        assert_eq!(unit(&s, subject).controller, 0);
        cast_on(&mut s, "Pollimorph", id);
        assert_eq!(unit(&s, id).card, card("Frog (Blue)"));
        assert_eq!(unit(&s, id).entered_turn, 1);
        assert_eq!(unit(&s, subject).controller, u8::from(!borrowed));
        remove_mask(&mut s, id);
        settle(&mut s);
        assert_eq!(unit(&s, subject).controller, 1);
    }
}

// The card belongs to the same player throughout Mesmerism, including
// when a temporary owner-control effect ends before the unit leaves.
#[test]
fn each_exit_returns_a_stolen_minion_to_the_physical_owner_in_both_seats() {
    use sorcery_engine::effects::{banish_minion, bounce_minion, sacrifice_minion};
    for player in [0u8, 1] {
        let mut s = realm();
        s.active_player = player;
        for sq in 0..20 {
            site(&mut s, sq, player, "Pond");
        }
        let seat = usize::from(player);
        let caster = s.players[seat].avatar_unit_id;
        unit_mut(&mut s, caster).sq = 6;
        let name = "Bosk Troll";
        let id = put(&mut s, name, 1 - player, surface(7));
        s.players[seat].hand = vec![card("Mesmerism")];
        act(
            &mut s,
            player,
            Action::CastMagic {
                hand_idx: 0,
                caster_id: caster,
                target_sq: None,
                target_unit: Some(id),
            },
        );
        assert_eq!(unit(&s, id).controller, player);
        let arthur = put(&mut s, "King Arthur", 1 - player, surface(14));
        settle(&mut s);
        assert_eq!(unit(&s, id).controller, 1 - player);
        unit_mut(&mut s, arthur).disabled = true;
        settle(&mut s);
        assert_eq!(
            (unit(&s, id).owner, unit(&s, id).controller),
            (1 - player, player)
        );
        for exit in ["hand", "cemetery", "banishment"] {
            let mut branch = s.clone();
            match exit {
                "hand" => bounce_minion(&mut branch, id),
                "cemetery" => sacrifice_minion(&mut branch, id),
                "banishment" => banish_minion(&mut branch, id, false),
                _ => unreachable!(),
            }
            settle(&mut branch);
            assert!(branch.unit_index(id).is_none());
            for p in 0..2 {
                let cards = &branch.players[p];
                assert_eq!(
                    cards.hand.contains(&card(name)),
                    p != seat && exit == "hand"
                );
                assert_eq!(
                    cards.cemetery.contains(&card(name)),
                    p != seat && exit == "cemetery"
                );
                assert_eq!(
                    cards.banished.contains(&card(name)),
                    p != seat && exit == "banishment"
                );
            }
        }
    }
}

use sorcery_engine::engine::Activation;

fn printed(item: u16, target_unit: Option<u16>) -> Action {
    Action::activate(
        item,
        Activation::Printed {
            slot: 0,
            target_sq: None,
            target_unit,
        },
    )
}

#[track_caller]
fn rejected(s: &GameState, player: u8, action: Action) {
    let mut s = s.clone();
    s.active_player = player;
    assert!(
        !s.actions(Player::try_from(player).unwrap()).contains(&action),
        "player {player} could use {action:?}"
    );
    let before = format!("{s:?}");
    assert!(s.apply(Player::try_from(player).unwrap(), action).is_err());
    assert_eq!(format!("{s:?}"), before);
}

// The activated ability is printed on the item. Its controller pays the
// sacrifice and draws the card, but Spellcaster still goes to the bearer.
#[test]
fn the_player_sacrificing_a_mix_or_wiccan_tools_may_differ_from_the_bearer() {
    use sorcery_engine::cards::Keywords;
    for holder in [0, 1] {
        for name in ["Mix Aqua", "Four Waters of Paradise", "Wiccan Tools"] {
            let mut s = realm();
            let bearer = put(&mut s, "Bosk Troll", holder, surface(7));
            let item = pickup(&mut s, name, holder, bearer);
            let king = put(&mut s, "King Arthur", 1 - holder, surface(14));
            let activation = printed(item, None);
            for active in [false, true] {
                let player = if active { 1 - holder } else { holder };
                let mut sample = s.clone();
                sample.active_player = player;
                unit_mut(&mut sample, king).disabled = !active;
                settle(&mut sample);
                rejected(&sample, 1 - player, activation);
                act(&mut sample, player, activation);
                assert!(sample.artifacts.is_empty());
                assert_eq!(
                    sample.players[usize::from(1 - holder)].cemetery.as_slice(),
                    &[card(name)]
                );
                let tools = name == "Wiccan Tools";
                assert_eq!(
                    sample.players[usize::from(player)].hand.len(),
                    usize::from(tools)
                );
                assert!(sample.players[usize::from(1 - player)].hand.is_empty());
                assert_eq!(
                    sample
                        .unit_keywords(unit(&sample, bearer))
                        .has(Keywords::SPELLCASTER),
                    tools
                );
                pass_turn(&mut sample);
                assert!(
                    !sample
                        .unit_keywords(unit(&sample, bearer))
                        .has(Keywords::SPELLCASTER)
                );
            }
        }
    }
}

// The opposite case. Only the bearer has the ability and only the item's
// controller can sacrifice it. Under Arthur neither player can do both.
#[test]
fn a_bearer_cannot_sacrifice_another_players_relic_as_a_cost() {
    for holder in [0, 1] {
        for name in ["Love Potion", "Holy Water", "Silver Bullet"] {
            let mut s = realm();
            let bearer = put(&mut s, "Bosk Troll", holder, surface(7));
            let target = put(&mut s, "Foot Soldier", 1 - holder, surface(7));
            let item = pickup(&mut s, name, holder, bearer);
            let king = put(&mut s, "King Arthur", 1 - holder, surface(14));
            settle(&mut s);
            let action = match name {
                "Love Potion" => printed(item, Some(target)),
                "Holy Water" => Action::activate(item, Activation::Aim(CardinalDirection::East)),
                _ => printed(item, None),
            };
            rejected(&s, holder, action);
            rejected(&s, 1 - holder, action);
            unit_mut(&mut s, king).disabled = true;
            settle(&mut s);
            rejected(&s, 1 - holder, action);
            act(&mut s, holder, action);
            assert!(s.artifacts.is_empty());
            if name == "Silver Bullet" {
                act(&mut s, holder, Action::DeclineCollectionCast);
            }
            assert_eq!(
                s.players[usize::from(1 - holder)].cemetery.as_slice(),
                &[card(name)]
            );
        }
    }
}

#[test]
fn a_manuscript_still_grants_its_activated_ability_to_the_other_players_bearer() {
    for holder in [0, 1] {
        let mut s = realm();
        let bearer = put(&mut s, "Bosk Troll", holder, surface(7));
        let item = pickup(&mut s, "Pnakotic Manuscript", holder, bearer);
        put(&mut s, "King Arthur", 1 - holder, surface(14));
        s.players[usize::from(holder)].spellbook = vec![card("Firebolts")].into();
        settle(&mut s);
        let activation = printed(item, None);
        rejected(&s, 1 - holder, activation);
        act(&mut s, holder, activation);
        assert!(unit(&s, bearer).tapped);
        assert_eq!(unit(&s, bearer).damage, 2);
        assert_eq!(
            s.players[usize::from(holder)].hand.as_slice(),
            &[card("Firebolts")]
        );
    }
}

#[test]
fn only_the_carried_goblets_controller_can_fill_it_even_on_their_own_site() {
    check_goblet("Bosk Troll", 7);
}

#[test]
fn a_goblet_can_sacrifice_a_giant_sharing_one_of_its_secondary_locations() {
    check_goblet("Mountain Giant", 6);
}

fn check_goblet(name: &str, anchor: u8) {
    for holder in [0, 1] {
        for site_owner in [holder, 1 - holder] {
            let mut s = realm();
            site(&mut s, 7, site_owner, "Valley");
            let bearer = put(&mut s, "Bosk Troll", holder, surface(7));
            let item = pickup(&mut s, "Hemogoblet", holder, bearer);
            let king = put(&mut s, "King Arthur", 1 - holder, surface(14));
            for player in [holder, 1 - holder] {
                let victim = put(&mut s, name, player, surface(anchor));
                let fill = Action::activate(item, Activation::StorePower { unit_id: victim });
                for active in [false, true] {
                    let mut sample = s.clone();
                    unit_mut(&mut sample, king).disabled = !active;
                    settle(&mut sample);
                    let mut dropped = sample.clone();
                    act(
                        &mut dropped,
                        holder,
                        Action::Drop {
                            unit_id: bearer,
                            artifact_id: item,
                        },
                    );
                    rejected(&dropped, player, fill);
                    let controller = if active { 1 - holder } else { holder };
                    if controller != player {
                        rejected(&sample, player, fill);
                        continue;
                    }
                    sample.active_player = player;
                    act(&mut sample, player, fill);
                    assert!(sample.unit_index(victim).is_none());
                    assert_eq!(
                        sample.players[usize::from(player)].cemetery.as_slice(),
                        &[card(name)]
                    );
                }
            }
        }
    }
}

// King Arthur's FAQ resolves "ally" and "enemy" on the item from its
// controller's seat. The actual bearer must still be able to pay a tap cost.
#[test]
fn a_siege_crew_taps_the_bearer_and_an_ally_of_the_artifacts_controller() {
    use sorcery_engine::engine::LaunchCost;
    for holder in [0, 1] {
        let owner = 1 - holder;
        for name in ["Siege Ballista", "Corpse Catapult", "Payload Trebuchet"] {
            let mut s = realm();
            let bearer = put(&mut s, "Bosk Troll", holder, surface(7));
            let allied = put(&mut s, "Foot Soldier", owner, surface(7));
            let rival = put(&mut s, "Foot Soldier", holder, surface(7));
            let victim = put(&mut s, "Amazon Warriors", holder, surface(8));
            let item = pickup(&mut s, name, holder, bearer);
            put(&mut s, "King Arthur", owner, surface(14));
            for seat in &mut s.players {
                seat.hand = vec![card("Bosk Troll")];
                seat.cemetery.push(card("Bosk Troll"));
            }
            s.active_player = owner;
            settle(&mut s);
            let fire = |helper_id| {
                Action::activate(
                    item,
                    if name == "Siege Ballista" {
                        Activation::WithUnit {
                            unit_id: helper_id,
                            target_id: victim,
                        }
                    } else {
                        let cost = if name == "Corpse Catapult" {
                            LaunchCost::Banish { owner }
                        } else {
                            LaunchCost::Discard
                        };
                        Activation::LaunchAt {
                            helper_id,
                            sq: 8,
                            cost,
                            index: 0,
                        }
                    },
                )
            };
            rejected(&s, holder, fire(rival));
            rejected(&s, owner, fire(rival));
            let mut sick = s.clone();
            unit_mut(&mut sick, bearer).entered_turn = s.turn;
            rejected(&sick, owner, fire(allied));
            act(&mut s, owner, fire(allied));
            assert!(unit(&s, bearer).tapped);
            assert!(unit(&s, allied).tapped);
            assert!(!unit(&s, rival).tapped);
            assert_eq!(
                unit(&s, victim).damage,
                if name == "Payload Trebuchet" { 2 } else { 3 }
            );
        }
    }
}

#[test]
fn sacrificing_toolbox_never_lets_a_player_cast_with_an_uncontrolled_bearer() {
    for holder in [0, 1] {
        let owner = 1 - holder;
        let mut s = realm();
        let bearer = put(&mut s, "Bosk Troll", holder, surface(7));
        let item = pickup(&mut s, "Toolbox", holder, bearer);
        put(&mut s, "King Arthur", owner, surface(14));
        let spell = card("Bosk Troll");
        for seat in &mut s.players {
            seat.collection.push(spell);
        }
        s.active_player = owner;
        settle(&mut s);
        let activation = printed(item, None);
        rejected(&s, holder, activation);
        act(&mut s, owner, activation);
        assert!(s.artifacts.is_empty());
        assert_eq!(
            s.players[usize::from(owner)].cemetery.as_slice(),
            &[card("Toolbox")]
        );
        assert!(
            !s.actions(Player::try_from(owner).unwrap())
                .contains(&Action::DrawFromCollection { card: spell })
        );
        assert!(s.actions(Player::try_from(owner).unwrap()).contains(&Action::EndTurn));
        for seat in &s.players {
            assert_eq!(seat.collection.as_slice(), &[spell]);
        }
    }
}

// Codex, Sacrifice. A declaration removes the relic from play immediately.
// Neither a pending permission nor a suspended spell can see it in a pile.
#[test]
fn a_collection_cost_stays_out_of_both_piles_through_either_decline() {
    for holder in [0, 1] {
        let owner = usize::from(1 - holder);
        for (name, spell) in [("Silver Bullet", "Kite Archer"), ("Toolbox", "Bosk Troll")] {
            let mut s = realm();
            let bearer = put(&mut s, "Bosk Troll", holder, surface(7));
            let item = pickup(&mut s, name, holder, bearer);
            s.players[usize::from(holder)].collection.push(card(spell));
            act(&mut s, holder, printed(item, None));
            assert!(s.artifacts.is_empty());
            for chosen in [false, true] {
                let mut sample = s.clone();
                if chosen {
                    act(
                        &mut sample,
                        holder,
                        Action::DrawFromCollection { card: card(spell) },
                    );
                }
                assert!(sample.players[owner].cemetery.is_empty());
                assert!(sample.players[owner].banished.is_empty());
                act(&mut sample, holder, Action::DeclineCollectionCast);
                assert_eq!(sample.players[owner].cemetery.as_slice(), &[card(name)]);
                assert_eq!(
                    sample.players[usize::from(holder)].collection.as_slice(),
                    &[card(spell)]
                );
            }
        }
    }
}

#[test]
fn a_collection_sacrifice_follows_the_nested_draw_and_survives_a_terminal_draw() {
    let mut s = realm();
    let bearer = put(&mut s, "Foot Soldier", 0, surface(7));
    let first = put(&mut s, "Bosk Troll", 0, surface(8));
    put(&mut s, "Bosk Troll", 0, surface(12));
    artifact(&mut s, "Chains of Prometheus", 0, surface(7), None);
    let item = artifact(&mut s, "Silver Bullet", 0, surface(7), Some(bearer));
    let spell = card("Vanishment");
    s.players[0].collection.push(spell);
    act(&mut s, 0, printed(item, None));
    act(&mut s, 0, Action::DrawFromCollection { card: spell });
    let cast = s
        .actions(Player::P0)
        .into_iter()
        .find(|action| {
            matches!(
                action, Action::CastSpell { caster_id, .. } if *caster_id == bearer
            )
        })
        .unwrap();
    let mut terminal = s.clone();
    terminal.players[0].spellbook.clear();
    act(&mut s, 0, cast);
    assert!(s.players[0].cemetery.is_empty());
    act(&mut s, 0, Action::ChooseUnit { unit_id: first });
    assert!(unit(&s, first).tapped);
    act(&mut terminal, 0, cast);
    assert_eq!(terminal.phase, Phase::Over);
    for sample in [s, terminal] {
        assert_eq!(
            sample.players[0].cemetery.as_slice(),
            &[spell, card("Silver Bullet")]
        );
        assert!(sample.pending_collection_spell().is_none());
    }
}

#[test]
fn a_razed_crematory_cannot_banish_the_silver_bullet_once_its_effect_finishes() {
    use sorcery_engine::engine::CastTarget;
    let mut s = realm();
    site(&mut s, 7, 0, "Kor Crematory");
    let bearer = put(&mut s, "Bosk Troll", 0, surface(7));
    let item = pickup(&mut s, "Silver Bullet", 0, bearer);
    let spell = card("Raze");
    s.players[0].collection.push(spell);
    act(&mut s, 0, printed(item, None));
    act(&mut s, 0, Action::DrawFromCollection { card: spell });
    let mut declined = s.clone();
    act(&mut declined, 0, Action::DeclineCollectionCast);
    assert_eq!(
        declined.players[1].banished.as_slice(),
        &[card("Silver Bullet")]
    );

    let cast = s
        .actions(Player::P0)
        .into_iter()
        .find(|action| {
            matches!(
                action, Action::CastSpell {
                    caster_id, target: CastTarget::Magic { target_unit: Some(id),.. }, ..
                } if *caster_id == bearer && *id == bearer
            )
        })
        .unwrap();
    act(&mut s, 0, cast);
    assert!(s.sites[7].unwrap().is_rubble);
    assert!(s.players[0].banished.contains(&card("Kor Crematory")));
    assert!(s.players[1].banished.is_empty());
    assert_eq!(s.players[1].cemetery.as_slice(), &[card("Silver Bullet")]);
}
