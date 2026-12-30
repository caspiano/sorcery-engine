//! Named examples from Storyline and Ward with the interrupt removed for comparison.
use super::*;
use sorcery_engine::effects::conjure_artifact_for;

// Current Druid FAQ. On the first turn Tawny appears at the Druid.
// Scorch the Druid's own site or a neighboring minion, a positive
// control for damage resolving while Tawny was still absent.
#[test]
fn red_desert_scorches_an_existing_minion_before_tawny_appears_at_the_druid() {
    let mut state = create_game_with_first([deck("Druid"), deck("Druid")], 17, 0);
    for seat in [0, 1] {
        state.apply(seat, Action::KeepHand).unwrap();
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
        assert_eq!(state.actions(0).len(), 2);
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
    assert_eq!(state.actions(0).len(), 3);
    for first in choices {
        let mut ordered = state.clone();
        play(&mut ordered, first);
        assert_eq!(ordered.actions(0).len(), 2);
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
            match protection {
                "Key to the City" => {
                    conjure_artifact_for(&mut state, protection, 0, 5, Region::Surface, Some(id))
                }
                "Highgate Guide" => {
                    veteran(&mut state, protection, 0, 1);
                }
                _ => {
                    state.sites[1] = None;
                    state.players[0].hand.push(card(protection));
                    play(&mut state, Action::AvatarPlaySite { hand_idx: 0, sq: 1 });
                }
            }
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
    assert_eq!(state.actions(1).len(), 2);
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
    assert_eq!(state.actions(0).len(), 2);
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
