//! "Whenever you cast a spell": every unit with the ability has its own trigger, whatever the spell is, and the board
//! settles after each trigger.

use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{CardId, card_by_name};
use sorcery_engine::effects::{aura_mask_2x2, summon_token_at};
use sorcery_engine::engine::{Action, DeckSpec, Placement, apply_action_with, create_game_in_format};
use sorcery_engine::grid::{Region, bit};
use sorcery_engine::state::{Aura, GameFormat, GameState, Phase, Site};

fn card(name: &str) -> CardId {
    card_by_name(name).unwrap_or_else(|| panic!("missing card {name}"))
}

fn realm(avatars: [&str; 2]) -> GameState {
    let deck = |avatar| DeckSpec {
        avatar: card(avatar), atlas: vec![card("Valley"); 15], spellbook: vec![card("Foot Soldier"); 30], collection: vec![],
    };
    let mut state = create_game_in_format(avatars.map(deck), 7, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    for sq in 0..20 {
        state.sites[usize::from(sq)] = Some(Site::played(card("Valley"), u8::from(sq >= 10), sq));
    }
    for (player, sq) in [(0, 0), (1, 19)] {
        let id = state.players[player].avatar_unit_id;
        let index = state.unit_index(id).unwrap();
        state.units[index].sq = sq;
        state.players[player].hand.clear();
        state.gain_mana(player as u8, 15);
    }
    for (sq, name) in [(1, "Spire"), (2, "Pond"), (3, "Pond"), (4, "Bonfire"), (5, "Bonfire")] {
        state.sites[sq] = Some(Site::played(card(name), 0, sq as u8));
    }
    state
}

fn aura(state: &mut GameState, name: &str, sq_mask: u32) -> u16 {
    let id = state.alloc_id();
    state.auras.push(Aura {
        id, card: card(name), owner: 0, controller: 0, sq_mask, entered_turn: 1, entered_at: 0,
        border: None, mesmerism: None, animation: None, copied_from: None,
    });
    id
}

fn offers(state: &GameState, player: u8) -> Vec<Action> {
    expand_actions_with(state, player, &StaticScriptRegistry::build())
}

fn act(state: &mut GameState, action: Action) {
    let player = state.action_player();
    let offered = offers(state, player);
    assert!(offered.contains(&action), "{action:?} is not in {offered:?}");
    apply_action_with::<false, _>(state, player, action, &StaticScriptRegistry::build(), &mut Vec::new()).unwrap();
}

/// Cast the card in player 0's hand in the first way that is offered.
fn cast(state: &mut GameState, name: &str) {
    state.players[0].hand = vec![card(name)];
    let cast = offers(state, 0).into_iter().find(|action| matches!(
        action,
        Action::CastMinion { .. } | Action::CastMagic { .. } | Action::CastAura { .. } | Action::CastArtifact { .. }
    ));
    act(state, cast.unwrap_or_else(|| panic!("{name} can't be cast")));
}

const DECLINE: Action = Action::AnimateAura { aura_id: None };
const SPELLS: [&str; 4] = ["War Horse", "Abundance", "Bull Whip", "Landmass"];

#[test]
fn whoever_has_the_ability_animates_an_aura_for_every_kind_of_spell() {
    for spell in SPELLS {
        for (avatars, vivien, silenced, triggers) in [
            (["Enchantress", "Sorcerer"], false, false, 1),
            (["Sorcerer", "Enchantress"], false, false, 0),
            (["Sorcerer", "Enchantress"], true, false, 1),
            (["Sorcerer", "Enchantress"], true, true, 0),
            (["Enchantress", "Sorcerer"], true, false, 2),
            // Vivien has the ability of each Enchantress.
            (["Enchantress", "Enchantress"], true, false, 3),
        ] {
            let case = format!("{spell}, {avatars:?}, Vivien {vivien}, silenced {silenced}");
            let mut state = realm(avatars);
            if vivien {
                let id = summon_token_at(&mut state, "Vivien the Enchantress", 0, 8, Region::Surface).unwrap();
                let index = state.unit_index(id).unwrap();
                state.units[index].silenced = silenced;
            }
            let id = aura(&mut state, "Flood", aura_mask_2x2(11, false));
            cast(&mut state, spell);
            let mut seen = 0;
            loop {
                let offered = offers(&state, 0);
                if offered.contains(&DECLINE) {
                    assert!(offered.contains(&Action::AnimateAura { aura_id: Some(id) }), "{case}");
                    seen += 1;
                    // Only the last trigger animates the aura.
                    act(&mut state, if seen == triggers { Action::AnimateAura { aura_id: Some(id) } } else { DECLINE });
                } else if let Some(&order) = offered.iter().find(|action| matches!(action, Action::OrderCastReaction { .. })) {
                    act(&mut state, order);
                } else {
                    break;
                }
            }
            assert_eq!(seen, triggers, "{case}");
            assert_eq!(state.unit_index(id).is_some(), triggers > 0, "{case}");
        }
    }
}

#[test]
fn an_aura_that_dies_as_it_comes_to_life_is_gone_before_the_spell_resolves() {
    for plays in [true, false] {
        let mut state = realm(["Enchantress", "Sorcerer"]);
        state.sites[7] = None;
        // Without Voidwalk, a minion that is partly in the void is banished.
        let silence = aura(&mut state, "Silence", aura_mask_2x2(6, false));
        let caster_id = state.players[0].avatar_unit_id;
        state.players[0].hand = vec![card("Landmass"), card("Valley")];
        act(&mut state, Action::CastMagic { hand_idx: 0, caster_id, target_sq: None, target_unit: None });
        act(&mut state, Action::AnimateAura { aura_id: Some(silence) });
        assert!(state.unit_index(silence).is_none() && state.auras.is_empty(), "it dies before Landmass fills the void");
        let hand_idx = state.players[0].hand.iter().position(|&held| held == card("Valley")).unwrap();
        let placement = plays.then_some(Placement::Hand { hand_idx, sq: 7 });
        act(&mut state, Action::ChoosePlacement { placement });
        assert_eq!(state.sites[7].is_some(), plays);
    }
}

#[test]
fn vivien_repeats_a_river_genesis_like_the_muse_that_gives_her_the_ability() {
    for (muse, repeats) in [(true, true), (false, false)] {
        let mut state = realm(["Sorcerer", "Sorcerer"]);
        let vivien = summon_token_at(&mut state, "Vivien the Enchantress", 0, 8, Region::Surface).unwrap();
        // Either minion makes Vivien a Spellcaster. Only the Muse has the River ability.
        summon_token_at(&mut state, if muse { "Fenvale Muse" } else { "Apprentice Wizard" }, 1, 17, Region::Surface).unwrap();
        state.sites[9] = Some(Site::played(card("Spring River"), 0, 9));
        let target = summon_token_at(&mut state, "Foot Soldier", 1, 7, Region::Surface).unwrap();
        state.players[0].hand = vec![card("Zap!")];
        let zap = offers(&state, 0).into_iter().find(|action| matches!(
            action, Action::CastMagic { caster_id, target_unit: Some(id), .. } if (*caster_id, *id) == (vivien, target)
        ));
        act(&mut state, zap.expect("Vivien casts Zap!"));
        assert_eq!(offers(&state, 0).contains(&Action::ChooseSquare { sq: Some(9) }), repeats, "{:?}", offers(&state, 0));
    }
}

/// Codex, Storyline: "the player who controls them chooses the order". Vivien can have several triggers of her own.
#[test]
fn vivien_resolves_her_two_cast_triggers_in_either_order() {
    let mut start = realm(["Sorcerer", "Enchantress"]);
    let vivien = summon_token_at(&mut start, "Vivien the Enchantress", 0, 8, Region::Surface).unwrap();
    summon_token_at(&mut start, "Fenvale Muse", 1, 17, Region::Surface).unwrap();
    start.sites[9] = Some(Site::played(card("Spring River"), 0, 9));
    let wall = aura(&mut start, "Silence", aura_mask_2x2(6, false));
    let target = summon_token_at(&mut start, "Foot Soldier", 1, 7, Region::Surface).unwrap();
    start.players[0].hand = vec![card("Zap!")];
    let zap = offers(&start, 0).into_iter().find(|action| matches!(
        action, Action::CastMagic { caster_id, target_unit: Some(id), .. } if (*caster_id, *id) == (vivien, target)
    ));
    act(&mut start, zap.expect("Vivien casts Zap!"));
    let order = ["Enchantress", "Fenvale Muse"].map(|name| Action::OrderGrantedCastReaction { source_id: vivien, card: card(name) });
    assert_eq!(offers(&start, 0), order);
    for (first, alive_at_the_river) in order.into_iter().zip([true, false]) {
        let mut state = start.clone();
        act(&mut state, first);
        act(&mut state, Action::AnimateAura { aura_id: Some(wall) });
        assert!(offers(&state, 0).contains(&Action::ChooseSquare { sq: Some(9) }));
        assert_eq!(state.unit_index(wall).is_some(), alive_at_the_river, "{first:?}");
        act(&mut state, Action::ChooseSquare { sq: None });
        assert!(state.unit_index(wall).is_some());
    }
}

#[test]
fn the_attack_stays_visible_while_a_spell_cast_during_it_has_a_trigger() {
    let mut state = realm(["Sorcerer", "Enchantress"]);
    for sq in [15, 16] {
        state.sites[sq] = Some(Site::played(card("Pond"), 1, sq as u8));
    }
    aura(&mut state, "Flood", bit(11));
    let attacker = summon_token_at(&mut state, "Bosk Troll", 0, 13, Region::Surface).unwrap();
    let index = state.unit_index(attacker).unwrap();
    state.units[index].entered_turn = 1;
    let target = summon_token_at(&mut state, "Foot Soldier", 1, 13, Region::Surface).unwrap();
    state.players[1].hand = vec![card("Dodge Roll")];
    act(&mut state, Action::AttackUnit { attacker_id: attacker, target_id: target });
    let attack = state.pending_attack();
    assert!(attack.is_some());
    let roll = offers(&state, 1).into_iter().find(|action| matches!(action, Action::CastResponse { .. })).expect("Dodge Roll");
    act(&mut state, roll);
    assert!(offers(&state, 1).contains(&DECLINE));
    assert_eq!(state.pending_attack(), attack);
}
