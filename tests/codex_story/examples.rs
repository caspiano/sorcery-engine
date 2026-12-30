//! Named examples from Storyline and Ward with the interrupt removed for comparison.
use sorcery_engine::session::Player;
use super::*;
use sorcery_engine::effects::conjure_artifact_for;

// Current Druid FAQ. On the first turn Tawny appears at the Druid.
// Scorch the Druid's own site or a neighboring minion, a positive
// control for damage resolving while Tawny was still absent.
#[test]
fn red_desert_scorches_an_existing_minion_before_tawny_appears_at_the_druid() {
    let mut state = create_game_with_first([deck("Druid"), deck("Druid")], 17, 0);
    for seat in [0, 1] {
        state.apply(Player::try_from(seat).unwrap(), Action::KeepHand).unwrap();
    }
    let desert = state.avatar_of(0).unwrap().sq;
    let neighboring = desert + 1;
    site(&mut state, "Valley", 1, neighboring);
    let troll = veteran(&mut state, "Bosk Troll", 1, neighboring);
    state.players[0].hand[0] = card("Red Desert");
    play(
        &mut state,
        Action::AvatarPlaySite {
            hand_idx: 0,
            sq: desert,
        },
    );
    assert!(state.avatar_of(0).unwrap().tapped);
    assert_eq!(
        state.sites[usize::from(desert)].unwrap().card,
        card("Red Desert")
    );
    assert!(state.units.iter().all(|u| u.card != card("Tawny")));
    assert_eq!(unit(&state, troll).damage, 0);
    for target_sq in [neighboring, desert] {
        let mut branch = state.clone();
        play(
            &mut branch,
            Action::ChooseSiteGenesisTarget {
                source_sq: desert,
                target_sq,
            },
        );
        assert_eq!(
            unit(&branch, troll).damage,
            i16::from(target_sq == neighboring)
        );
        let mut owls = branch.units.iter().filter(|u| u.card == card("Tawny"));
        let tawny = owls.next().expect("Tawny survived Scorch");
        assert_eq!((tawny.controller, tawny.sq, tawny.damage), (0, desert, 0));
        assert!(owls.next().is_none());
        assert!(!branch.has_pending_response());
    }
}

fn cast_curse(state: &mut GameState, owner: u8) {
    if owner == 1 {
        for sq in [16, 17, 18] {
            site(state, "Pond", 1, sq);
        }
        state.gain_mana(1, 20);
    }
    state.active_player = owner;
    state.players[usize::from(owner)]
        .hand
        .push(card("Mariner's Curse"));
    play(
        state,
        Action::CastAura {
            hand_idx: 0,
            anchor_sq: 6,
        },
    );
    state.active_player = 0;
}

fn summon(state: &mut GameState, name: &str) {
    state.players[0].hand.push(card(name));
    play(
        state,
        Action::CastMinion {
            hand_idx: 0,
            sq: 6,
            region: Region::Surface,
        },
    );
}

fn apprentice_at_flooded_pit(curse_owner: Option<u8>) -> (GameState, u16) {
    let mut state = realm();
    site(&mut state, "Bottomless Pit", 0, 6);
    state.flood_site(6, 0);
    if let Some(owner) = curse_owner {
        cast_curse(&mut state, owner);
    }
    let spells = state.players[0].spellbook.len();
    summon(&mut state, "Apprentice Wizard");
    let wizard = state
        .units
        .iter()
        .find(|u| u.card == card("Apprentice Wizard"))
        .unwrap();
    let id = wizard.id;
    assert_eq!((wizard.sq, wizard.region), (6, Region::Surface));
    assert!(state.players.iter().all(|p| p.hand.is_empty()));
    assert_eq!(state.players[0].spellbook.len(), spells);
    assert_eq!(state.action_player(), 0);
    // The dropped Whip records where the Wizard died. A surface death to
    // the Pit and a death underwater to the Curse otherwise look the same.
    conjure_artifact_for(&mut state, "Bull Whip", 0, 6, Region::Surface, Some(id));
    (state, id)
}

fn pit(unit_id: u16) -> Action {
    Action::OrderSummonSite {
        unit_id,
        sq: 6,
        granted: false,
    }
}

fn check_death(branch: &GameState, unit_id: u16, region: Region) {
    assert!(branch.unit_index(unit_id).is_none());
    assert_eq!(
        branch.players[0].cemetery.as_slice(),
        [card("Apprentice Wizard")]
    );
    assert!(branch.auras.is_empty());
    let whip = &branch.artifacts[0];
    assert_eq!((whip.sq, whip.region, whip.carried_by), (6, region, None));
    assert!(!branch.has_pending_response());
}

#[test]
fn the_opposing_curse_drowns_the_apprentice_before_either_order_of_the_pit_and_genesis() {
    for cursed in [false, true] {
        let (state, unit_id) = apprentice_at_flooded_pit(cursed.then_some(1));
        let genesis = Action::OrderGenesis { unit_id };
        assert_eq!(state.actions(Player::P0).len(), 2);
        for first in [genesis, pit(unit_id)] {
            let mut branch = state.clone();
            play(&mut branch, first);
            let drawn = usize::from(!cursed && first == genesis);
            assert_eq!(
                branch.players[0].spellbook.len(),
                state.players[0].spellbook.len() - drawn
            );
            assert_eq!(branch.players[0].hand.len(), drawn);
            if cursed {
                assert_eq!(branch.players[1].hand, [card("Mariner's Curse")]);
                check_death(&branch, unit_id, Region::Underwater);
            } else {
                assert!(branch.players[1].hand.is_empty());
                check_death(&branch, unit_id, Region::Surface);
            }
        }
    }
}

// With a single controller the same three triggers permit six orders.
// The Curse still returns if the Pit killed the Wizard first.
#[test]
fn one_player_can_order_the_curse_pit_and_genesis_independently() {
    let (state, unit_id) = apprentice_at_flooded_pit(Some(0));
    let genesis = Action::OrderGenesis { unit_id };
    let curse = Action::OrderSummonAura {
        unit_id,
        aura_id: state.auras[0].id,
    };
    let choices = [genesis, pit(unit_id), curse];
    assert_eq!(state.actions(Player::P0).len(), 3);
    for first in choices {
        let mut ordered = state.clone();
        play(&mut ordered, first);
        assert_eq!(ordered.actions(Player::P0).len(), 2);
        assert!(ordered.players[0].hand.is_empty());
        assert_eq!(unit(&ordered, unit_id).region, Region::Surface);
        for second in choices.into_iter().filter(|&action| action != first) {
            let mut branch = ordered.clone();
            play(&mut branch, second);
            let hand = &branch.players[0].hand;
            assert!(hand.contains(&card("Mariner's Curse")));
            assert_eq!(hand.contains(&card("Bosk Troll")), first == genesis);
            let drowned = first == curse || first == genesis && second == curse;
            check_death(
                &branch,
                unit_id,
                if drowned {
                    Region::Underwater
                } else {
                    Region::Surface
                },
            );
        }
    }
}

// Each aura is its own source. The second one's trigger survives the
// entrant's death regardless of which player cast the earlier aura.
fn overlapping_curses(enter: impl Fn(&mut GameState)) {
    for owners in [[0, 1], [1, 0]] {
        let mut state = realm();
        site(&mut state, "Pond", 0, 6);
        for owner in owners {
            cast_curse(&mut state, owner);
        }
        assert_eq!(state.auras.len(), 2);
        enter(&mut state);
        assert!(state.units.iter().all(|u| u.card != card("Bosk Troll")));
        assert!(state.auras.is_empty(), "curse owners {owners:?}");
        for player in &state.players {
            assert_eq!(player.hand, [card("Mariner's Curse")]);
        }
        assert!(!state.has_pending_response());
    }
}

#[test]
fn both_curses_return_when_the_first_drowns_a_summoned_minion() {
    overlapping_curses(|state| summon(state, "Bosk Troll"));
}

#[test]
fn both_curses_return_when_the_first_drowns_a_walking_minion() {
    overlapping_curses(|state| {
        let id = veteran(state, "Bosk Troll", 0, 5);
        play(state, step(id, 6));
    });
}

// Ward, Craterize. The entire printed grid depends on the chosen site,
// including victims below it and on the far side of the board.
#[test]
fn ward_at_craterizes_target_cancels_every_damage_ring_above_and_below_ground() {
    const GRID: [[i16; 5]; 5] = [
        [1, 2, 4, 2, 1],
        [2, 4, 7, 4, 2],
        [4, 7, 10, 7, 4],
        [2, 4, 7, 4, 2],
        [1, 2, 4, 2, 1],
    ];
    // These two centers together exercise all twenty-five cells.
    for center in [7u8, 12] {
        for (name, region, defense) in [
            ("Ten-tonne Slug", Region::Surface, 7),
            ("Cave Trolls", Region::Underground, 3),
        ] {
            let mut state = realm();
            let mut victims = vec![];
            for sq in 0..20 {
                site(&mut state, "Valley", u8::from(sq == center), sq);
                let id = summon_token_at(&mut state, name, sq % 2, sq, region).unwrap();
                let row = usize::from(sq / 5 + 2 - center / 5);
                victims.push((id, sq, GRID[row][usize::from(sq % 5)]));
            }
            state.players[0].hand.push(card("Valley"));
            for ward in [false, true] {
                let mut branch = state.clone();
                branch.sites[usize::from(center)].as_mut().unwrap().ward = ward;
                cast(&mut branch, "Craterize", Some(center), None);
                let target = branch.sites[usize::from(center)].unwrap();
                assert!(!target.ward);
                assert_eq!(target.is_rubble, !ward);
                assert!(branch.players[0].hand.is_empty());
                for card_name in ["Craterize", "Valley"] {
                    assert!(branch.players[0].cemetery.contains(&card(card_name)));
                }
                for &(id, sq, printed) in &victims {
                    let damage = if ward { 0 } else { printed };
                    let actual = branch
                        .unit_index(id)
                        .map(|index| branch.units[index].damage);
                    assert_eq!(
                        actual,
                        (damage < defense).then_some(damage),
                        "center {center}, square {sq}, {region:?}, ward {ward}"
                    );
                }
                assert!(!branch.has_pending_response());
            }
        }
    }
}

fn protect(state: &mut GameState, id: u16, protection: &str) {
    match protection {
        "Key to the City" => {
            conjure_artifact_for(state, protection, 0, 5, Region::Surface, Some(id))
        }
        "Highgate Guide" => {
            veteran(state, protection, 0, 1);
        }
        _ => {
            state.sites[1] = None;
            state.players[0].hand.push(card(protection));
            play(state, Action::AvatarPlaySite { hand_idx: 0, sq: 1 });
        }
    }
}

#[test]
fn a_site_protected_peace_offering_can_still_give_itself_to_the_host() {
    for protection in ["Key to the City", "Highgate Guide", "Humming Hummocks"] {
        let mut state = realm();
        site(&mut state, "Briar Patch", 1, 6);
        let id = veteran(&mut state, "Peace Offering", 0, 5);
        protect(&mut state, id, protection);
        play(&mut state, step(id, 6));
        assert_eq!(unit(&state, id).damage, 0);
        for entity_id in [None, Some(id)] {
            let mut branch = state.clone();
            play(&mut branch, Action::ChooseEntity { entity_id });
            assert_eq!(unit(&branch, id).controller, u8::from(entity_id.is_some()));
        }
    }
}

#[test]
fn a_spirit_ignores_sites_but_needs_aura_protection_to_escape_rest_in_peace() {
    for protection in ["Key to the City", "Highgate Guide", "Humming Hummocks"] {
        let mut state = realm();
        site(&mut state, "Valley", 0, 6);
        state.players[0].hand.push(card("Rest in Peace"));
        play(
            &mut state,
            Action::CastAura {
                hand_idx: 0,
                anchor_sq: 6,
            },
        );
        let id = veteran(&mut state, "Cloud Spirit", 0, 5);
        protect(&mut state, id, protection);
        play(&mut state, step(id, 6));
        assert_eq!(
            state.unit_index(id).is_some(),
            protection == "Humming Hummocks",
            "{protection}"
        );
    }
}

// Protected. A site and an aura at the same site remain distinct sources.
// Even when the bearer cannot be submerged, the aura returns to its owner.
#[test]
fn only_protection_from_the_aura_stops_submersion_and_the_curse_still_returns() {
    for owner in [0, 1] {
        for protection in ["Key to the City", "Highgate Guide", "Humming Hummocks"] {
            let mut state = realm();
            site(&mut state, "Pond", 0, 6);
            cast_curse(&mut state, owner);
            let id = veteran(&mut state, "Bosk Troll", 0, 5);
            protect(&mut state, id, protection);
            play(&mut state, step(id, 6));
            assert_eq!(
                state.unit_index(id).is_some(),
                protection == "Humming Hummocks",
                "{protection}"
            );
            assert_eq!(
                state.players[usize::from(owner)].hand,
                [card("Mariner's Curse")],
                "{protection}"
            );
            assert!(state.auras.is_empty());
        }
    }
}

// New events interrupt the storyline. If the Shark moves first, its own
// entry triggers the still-present Curse. It dives before it can fight.
// The original Curse trigger then has no source and cannot drown the Troll.
fn hunting_shark(owner: u8, curse_owner: u8) -> (GameState, u16, u16) {
    let mut state = realm();
    site(&mut state, "Pond", 0, 6);
    site(&mut state, "Pond", 1, 1);
    let shark = veteran(&mut state, "Giant Shark", owner, 1);
    cast_curse(&mut state, curse_owner);
    let aura = state.auras[0].id;
    (state, shark, aura)
}

fn check_hunt(state: &GameState, shark: u16, curse_owner: u8, shark_first: bool) {
    assert!(state.auras.is_empty());
    assert_eq!(
        state.players[usize::from(curse_owner)].hand,
        [card("Mariner's Curse")]
    );
    let hunter = unit(state, shark);
    let troll = state.units.iter().find(|u| u.card == card("Bosk Troll"));
    assert_eq!(hunter.damage, 0);
    if shark_first {
        assert_eq!((hunter.sq, hunter.region), (6, Region::Underwater));
        let victim = troll.expect("the submerged hunter cannot fight the surface entrant");
        assert_eq!(
            (victim.sq, victim.region, victim.damage),
            (6, Region::Surface, 0)
        );
    } else {
        assert_eq!((hunter.sq, hunter.region), (1, Region::Surface));
        assert!(troll.is_none());
    }
}

#[test]
fn the_nonactive_players_hunt_or_curse_resolves_first_on_summon_and_on_a_step() {
    for curse_owner in [0, 1] {
        for walking in [false, true] {
            let (mut state, shark, _) = hunting_shark(1 - curse_owner, curse_owner);
            if walking {
                let id = veteran(&mut state, "Bosk Troll", 0, 5);
                play(&mut state, step(id, 6));
            } else {
                summon(&mut state, "Bosk Troll");
            }
            check_hunt(&state, shark, curse_owner, curse_owner == 0);
        }
    }
}

#[test]
fn a_single_controller_can_order_the_shark_and_curse_on_a_step() {
    let (mut state, shark, aura_id) = hunting_shark(1, 1);
    let unit_id = veteran(&mut state, "Bosk Troll", 0, 5);
    play(&mut state, step(unit_id, 6));
    assert_eq!(state.action_player(), 1);
    assert_eq!(state.actions(Player::P1).len(), 2);
    let hunt = Action::OrderPursuit {
        source_id: shark,
        target_id: unit_id,
    };
    for first in [hunt, Action::OrderSummonAura { unit_id, aura_id }] {
        let mut branch = state.clone();
        play(&mut branch, first);
        check_hunt(&branch, shark, 1, first == hunt);
    }
}

#[test]
fn a_single_controller_can_order_the_pit_and_curse_on_a_step() {
    let mut state = realm();
    site(&mut state, "Bottomless Pit", 0, 6);
    state.flood_site(6, 0);
    cast_curse(&mut state, 0);
    let aura_id = state.auras[0].id;
    let unit_id = veteran(&mut state, "Bosk Troll", 0, 5);
    conjure_artifact_for(
        &mut state,
        "Bull Whip",
        0,
        5,
        Region::Surface,
        Some(unit_id),
    );
    play(&mut state, step(unit_id, 6));
    assert_eq!(state.actions(Player::P0).len(), 2);
    let curse = Action::OrderSummonAura { unit_id, aura_id };
    for first in [pit(unit_id), curse] {
        let mut branch = state.clone();
        play(&mut branch, first);
        assert!(branch.unit_index(unit_id).is_none());
        assert_eq!(branch.players[0].hand, [card("Mariner's Curse")]);
        assert_eq!(
            branch.artifacts[0].region,
            if first == curse {
                Region::Underwater
            } else {
                Region::Surface
            }
        );
        assert!(!branch.has_pending_response());
    }
}

// The hunter enters the same pair of Curses. The resulting triggers
// interrupt the hunt itself, including its final fight.
#[test]
fn two_overlapping_curses_resolve_at_the_sharks_step_before_its_fight() {
    for walking in [false, true] {
        let (mut state, shark, _) = hunting_shark(1, 0);
        cast_curse(&mut state, 1);
        let target_id = if walking {
            let id = veteran(&mut state, "Bosk Troll", 0, 5);
            play(&mut state, step(id, 6));
            id
        } else {
            summon(&mut state, "Bosk Troll");
            state
                .units
                .iter()
                .find(|u| u.card == card("Bosk Troll"))
                .unwrap()
                .id
        };
        assert_eq!(state.action_player(), 1);
        play(
            &mut state,
            Action::OrderPursuit {
                source_id: shark,
                target_id,
            },
        );
        check_hunt(&state, shark, 1, true);
        assert_eq!(state.players[0].hand, [card("Mariner's Curse")]);
    }
}

// The same aura can see two entrants. The controller decides which
// trigger resolves while that source is still in the realm.
#[test]
fn the_curse_controller_can_choose_the_moving_mount_or_its_rider() {
    let mut state = realm();
    site(&mut state, "Pond", 0, 6);
    cast_curse(&mut state, 1);
    let aura_id = state.auras[0].id;
    let mount = veteran(&mut state, "War Horse", 0, 5);
    let rider = veteran(&mut state, "Bosk Troll", 0, 5);
    let units = 1u64 << state.unit_index(rider).unwrap();
    play(
        &mut state,
        Action::PickUpCargo {
            unit_id: mount,
            units,
            artifacts: 0,
        },
    );
    play(&mut state, step(mount, 6));
    assert_eq!(state.action_player(), 1);
    assert_eq!(state.actions(Player::P1).len(), 2);
    for unit_id in [rider, mount] {
        let mut branch = state.clone();
        let choice = Action::OrderSummonAura { unit_id, aura_id };
        assert!(branch.apply(Player::P0, choice).is_err());
        assert!(
            branch
                .apply(
                    Player::P1,
                    Action::OrderSummonAura {
                        unit_id,
                        aura_id: 0
                    }
                )
                .is_err()
        );
        assert_eq!(branch.actions(Player::P1), state.actions(Player::P1));
        play(&mut branch, choice);
        assert!(branch.auras.is_empty());
        assert_eq!(branch.players[1].hand, [card("Mariner's Curse")]);
        assert!(branch.unit_index(unit_id).is_none());
        if unit_id == rider {
            assert_eq!(unit(&branch, mount).region, Region::Surface);
        }
    }
}

// Every portion of an oversized entrant arrives at once. Rotate both
// boards so a previously opposite corner becomes the anchor.
#[test]
fn a_giant_on_any_corner_of_a_shrike_orchard_triggers_its_own_controllers_site() {
    for owner in [0, 1] {
        for sq in [6, 7, 11, 12] {
            for allied in [true, false] {
                let mut state = realm();
                let host = if allied { owner } else { 1 - owner };
                site(&mut state, "Shrike Orchard", host, sq);
                let beast = veteran(&mut state, "Sirocco Scorpions", 1 - host, sq);
                let giant = sorcery_engine::effects::summon_token(
                    &mut state,
                    card("Mountain Giant"),
                    owner,
                    6,
                    Region::Surface,
                )
                .unwrap();
                sorcery_engine::engine::check_state_based_with::<false, _>(
                    &mut state,
                    &sorcery_engine::StaticScriptRegistry::build(),
                    &mut vec![],
                );
                assert_eq!(
                    state.has_pending_response(),
                    allied,
                    "orchard at {sq}, owner {owner}"
                );
                if allied {
                    let choice = Action::ChooseEntity {
                        entity_id: Some(beast),
                    };
                    assert_eq!(state.action_player(), host);
                    assert_eq!(state.actions(Player::try_from(host).unwrap()), [choice]);
                    play(&mut state, choice);
                }
                assert_eq!(state.unit_index(beast).is_none(), allied);
                assert_eq!(unit(&state, giant).sq, 6);
                assert!(!state.has_pending_response());
            }
        }
    }
}

// Two triggers controlled by the same player. The Hotwheel and the
// Giant can be inserted in either storage order without changing them.
#[test]
fn dark_alley_on_either_corner_competes_with_hotwheels_genesis() {
    use sorcery_engine::effects::summon_token;
    for (player, anchor, wheel_sq, end) in [(0, 7, 8, 18), (1, 6, 11, 1)] {
        for sq in [anchor, anchor + 6] {
            for wheel_first in [false, true] {
                let mut state = realm();
                state.active_player = player;
                site(&mut state, "Dark Alley", player, sq);
                let mut place = |name: &str, at| {
                    summon_token(&mut state, card(name), player, at, Region::Surface).unwrap()
                };
                let (giant, wheel) = if wheel_first {
                    let wheel = place("Hotwheel", wheel_sq);
                    (place("Mountain Giant", anchor), wheel)
                } else {
                    (place("Mountain Giant", anchor), place("Hotwheel", wheel_sq))
                };
                sorcery_engine::engine::check_state_based_with::<false, _>(
                    &mut state,
                    &sorcery_engine::StaticScriptRegistry::build(),
                    &mut vec![],
                );
                assert_eq!(state.actions(Player::try_from(player).unwrap()).len(), 2, "alley at {sq}");
                for choice in [
                    Action::OrderGenesis { unit_id: wheel },
                    Action::OrderSummonSite {
                        unit_id: giant,
                        sq,
                        granted: false,
                    },
                ] {
                    let mut branch = state.clone();
                    play(&mut branch, choice);
                    assert_eq!(unit(&branch, wheel).sq, end);
                    assert_eq!(unit(&branch, giant).damage, 2);
                    assert!(unit(&branch, giant).stealth);
                    assert!(branch.sites[usize::from(sq)].unwrap().first_entry_spent);
                    assert!(!branch.has_pending_response());
                }
            }
        }
    }
}

#[test]
fn a_spent_alley_cannot_offer_a_second_trigger_to_the_next_entrant() {
    use sorcery_engine::effects::summon_token;
    let mut state = realm();
    site(&mut state, "Dark Alley", 0, 7);
    let first = veteran(&mut state, "Bosk Troll", 0, 6);
    play(&mut state, step(first, 7));
    assert!(unit(&state, first).stealth);
    let giant = summon_token(&mut state, card("Mountain Giant"), 0, 6, Region::Surface).unwrap();
    let wheel = summon_token(&mut state, card("Hotwheel"), 0, 8, Region::Surface).unwrap();
    sorcery_engine::engine::check_state_based_with::<false, _>(
        &mut state,
        &sorcery_engine::StaticScriptRegistry::build(),
        &mut vec![],
    );
    assert!(!state.has_pending_response());
    assert_eq!(unit(&state, wheel).sq, 18);
    assert!(!unit(&state, giant).stealth);
}

// Two different portions cross into the Alley and the affected water
// site during the same step. Neither retained square is a new entry.
#[test]
fn a_giants_step_orders_the_curse_and_alley_at_opposite_ends_of_its_leading_edge() {
    for (alley, water) in [(7, 12), (12, 7)] {
        let mut state = realm();
        for sq in [6, 11, alley] {
            site(&mut state, "Dark Alley", 0, sq);
        }
        site(&mut state, "Pond", 0, water);
        cast_curse(&mut state, 0);
        let aura_id = state.auras[0].id;
        let unit_id = veteran(&mut state, "Mountain Giant", 0, 5);
        play(&mut state, step(unit_id, 6));
        assert_eq!(state.actions(Player::P0).len(), 2);
        let curse = Action::OrderSummonAura { unit_id, aura_id };
        let hide = Action::OrderSummonSite {
            unit_id,
            sq: alley,
            granted: false,
        };
        for first in [hide, curse] {
            let mut branch = state.clone();
            play(&mut branch, first);
            assert!(unit(&branch, unit_id).stealth);
            assert_eq!(unit(&branch, unit_id).region, Region::Surface);
            assert_eq!(branch.players[0].hand, [card("Mariner's Curse")]);
            assert!(branch.sites[usize::from(alley)].unwrap().first_entry_spent);
            assert!(!branch.sites[6].unwrap().first_entry_spent);
            assert!(!branch.sites[11].unwrap().first_entry_spent);
            assert!(!branch.has_pending_response());
        }
    }
}

#[test]
fn a_step_can_trigger_both_the_printed_thorns_and_druids_granted_damage() {
    let mut state = realm_with_avatar("Druid");
    let druid = state.avatar_of(0).unwrap().id;
    unit_mut(&mut state, druid).flipped = true;
    site(&mut state, "Briar Patch", 0, 6);
    let unit_id = veteran(&mut state, "Bosk Troll", 1, 5);
    state.active_player = 1;
    let decline = Action::ChooseMoveAttack {
        attacker_id: unit_id,
        target: None,
    };
    // The Druid FAQ assigns both abilities to the site itself.
    let mut protected = state.clone();
    conjure_artifact_for(
        &mut protected,
        "Key to the City",
        1,
        5,
        Region::Surface,
        Some(unit_id),
    );
    play(&mut protected, step(unit_id, 6));
    assert_eq!(unit(&protected, unit_id).damage, 0);
    play(&mut protected, decline);
    assert!(!protected.has_pending_response());

    play(&mut state, step(unit_id, 6));
    assert_eq!(state.action_player(), 0);
    assert_eq!(state.actions(Player::P0).len(), 2);
    assert_eq!(unit(&state, unit_id).damage, 0);
    for granted in [false, true] {
        let mut branch = state.clone();
        play(
            &mut branch,
            Action::OrderSummonSite {
                unit_id,
                sq: 6,
                granted,
            },
        );
        assert_eq!(unit(&branch, unit_id).damage, 2);
        play(&mut branch, decline);
        assert!(!branch.has_pending_response());
    }
}

// An opponent's enabled City is the sole permission to cast anywhere
// in this footprint. Both the permission and the Stealth use all corners.
#[test]
fn a_city_of_traitors_can_receive_a_cast_giant_at_any_corner() {
    for host in [0, 1] {
        for city in [6, 7, 11, 12] {
            let mut state = realm();
            for sq in [6, 7, 11, 12] {
                site(&mut state, "Valley", host, sq);
            }
            site(&mut state, "Active Volcano", host, 9);
            state.players[0].hand.push(card("Mountain Giant"));
            let cast = Action::CastMinion {
                hand_idx: 0,
                sq: 6,
                region: Region::Surface,
            };
            assert_eq!(state.actions(Player::P0).contains(&cast), host == 0);
            site(&mut state, "City of Traitors", host, city);
            play(&mut state, cast);
            let giant = state
                .units
                .iter()
                .find(|u| u.card == card("Mountain Giant"))
                .unwrap();
            assert_eq!(giant.sq, 6);
            assert_eq!(
                giant.stealth,
                host == 1,
                "City at {city}, controller {host}"
            );
            assert!(!state.has_pending_response());
        }
    }
}
