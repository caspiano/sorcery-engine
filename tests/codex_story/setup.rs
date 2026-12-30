use sorcery_engine::session::Player;
use super::*;
use sorcery_engine::cards::{CardType, Elements, Keywords, Rarity};
use sorcery_engine::deck::{DeckRules, DeckViolation, DeckZone};
use sorcery_engine::engine::{check_state_based, create_game};
use sorcery_engine::generated_cards::CARDS;
use sorcery_engine::state::GameFormat;
use std::collections::BTreeSet;

// Codex, Setup. The deal conserves the multiset of cards in each pile. Variation
// over seeds must affect both decks and the first player, independently of seat.
#[test]
fn standard_setup_places_the_avatars_and_deals_both_piles_for_each_player() {
    let atlas = ["Pond", "Valley", "Stream", "Spire", "Wasteland"].map(card);
    let spells = ["Bosk Troll", "Brown Bears", "Blink", "Displace", "Zap!"].map(card);
    let pack = DeckSpec {
        avatar: card("Sorcerer"),
        atlas: atlas.to_vec(),
        spellbook: spells.to_vec(),
        collection: vec![],
    };
    let mut first = BTreeSet::new();
    let mut deals = [BTreeSet::new(), BTreeSet::new()];
    for seed in 0..32 {
        let state = create_game([pack.clone(), pack.clone()], seed);
        assert_eq!(state.phase, Phase::Mulligan);
        first.insert(state.active_player);
        for player in [0u8, 1] {
            let avatar = state.avatar_of(player).unwrap();
            assert_eq!(avatar.sq, if player == 0 { 2 } else { 17 });
            assert_eq!(avatar.controller, player);
            let seat = &state.players[usize::from(player)];
            assert_eq!(seat.hand.len(), 6);
            for (original, rest) in [
                (atlas, seat.atlas.as_slice()),
                (spells, seat.spellbook.as_slice()),
            ] {
                assert_eq!(rest.len(), 2);
                for id in original {
                    assert_eq!(
                        rest.iter()
                            .chain(seat.hand.iter())
                            .filter(|&&c| c == id)
                            .count(),
                        1
                    );
                }
            }
            deals[0].insert((player, seat.atlas[0].0));
            deals[1].insert((player, seat.spellbook[0].0));
        }
    }
    assert_eq!(first, BTreeSet::from([0, 1]));
    for variation in deals {
        for seat in 0..2 {
            assert!(variation.iter().filter(|(p, _)| *p == seat).count() > 1);
        }
    }
}

// Codex, Spell and Spellbook. Check every printing in the standard profiles,
// leaving Avatar-specific exceptions to the deck construction suite.
#[test]
fn spellbook_membership_is_exactly_the_four_spell_types_except_tokens() {
    for rules in [
        DeckRules::constructed(Some(card("Sorcerer"))),
        DeckRules::limited(),
    ] {
        for def in CARDS {
            let allowed = matches!(
                def.card_type,
                CardType::Magic | CardType::Minion | CardType::Artifact | CardType::Aura
            ) && !def.is_token;
            assert_eq!(rules.allows_spell(CardId(def.id)), allowed, "{}", def.name);
        }
    }
}

#[test]
fn spellbook_minimum_is_independent_of_copy_restrictions() {
    for (format, minimum) in [(GameFormat::Constructed, 60), (GameFormat::Limited, 24)] {
        for count in [minimum - 1, minimum, minimum + 1] {
            let mut pack = deck("Sorcerer");
            pack.atlas = vec![card("Valley"); 30];
            pack.spellbook = vec![card("Grey Wolves"); count];
            let errors = pack.validate(format).err().unwrap_or_default();
            let short = DeckViolation::TooFew(DeckZone::Spellbook, count, minimum);
            assert_eq!(errors.contains(&short), count < minimum);
            pack.spellbook = vec![card("Bosk Troll"); count];
            let errors = pack.validate(format).err().unwrap_or_default();
            let capped = errors.iter().any(
                |e| matches!(e, DeckViolation::Copies(id, _, _, _) if *id == card("Bosk Troll")),
            );
            assert_eq!(capped, format == GameFormat::Constructed);
        }
    }
}

// Codex, Skeleton Token, Tawny, Token and Subtypes. Observe subtype through
// actual type-sensitive cards, without depending on internal bit assignments.
#[test]
fn codex_tokens_have_their_printed_characteristics() {
    for (name, kind) in [
        ("Foot Soldier", CardType::Minion),
        ("Skeleton", CardType::Minion),
        ("Frog", CardType::Minion),
        ("Tawny", CardType::Minion),
        ("Bruin", CardType::Minion),
        ("Rubble", CardType::Site),
        ("Lance", CardType::Artifact),
    ] {
        let def = card(name).def();
        assert_eq!(def.card_type, kind, "{name}");
        assert!(def.is_token, "{name}");
        assert_eq!(def.cost.unwrap_or_default(), 0, "{name}");
        assert!(!DeckRules::default().allows_spell(card(name)));
    }
    let mut state = realm();
    let bone = veteran(&mut state, "Skeleton", 1, 6);
    let owl = veteran(&mut state, "Tawny", 1, 6);
    for (id, rarity) in [(bone, Rarity::Ordinary), (owl, Rarity::Unique)] {
        let token = unit(&state, id);
        assert_eq!((token.owner, token.controller), (1, 1));
        assert_eq!(token.card.def().rarity, rarity);
        assert_eq!(token.card.def().elements.0, Elements::AIR);
        assert_eq!(state.unit_power(token), 1);
    }
    for ability in [
        Keywords::AIRBORNE,
        Keywords::SPELLCASTER,
        Keywords::CANNOT_DEFEND,
    ] {
        assert!(state.unit_keywords(unit(&state, owl)).has(ability));
    }
    let bears = veteran(&mut state, "Brown Bears", 1, 8);
    assert_ne!(
        unit(&state, owl).minion_types() & unit(&state, bears).minion_types(),
        0
    );
    veteran(&mut state, "Returned King", 0, 7);
    check_state_based(&mut state);
    assert_eq!(unit(&state, bone).controller, 0);
    assert_eq!(unit(&state, owl).controller, 1);
}

#[test]
fn a_token_copy_has_the_originals_cost_and_abilities_without_its_marks() {
    let mut state = realm();
    let original = veteran(&mut state, "Locusts of Illyria", 0, 7);
    unit_mut(&mut state, original).stealth = true;
    play(&mut state, Action::EndTurn);
    play(&mut state, Action::ChooseDestination { dest: surface(12) });
    let original = unit(&state, original);
    let copy = state
        .units
        .iter()
        .find(|u| u.sq == 12 && !u.is_avatar)
        .unwrap();
    assert_eq!(copy.owner, 0);
    assert_eq!(copy.card.def().cost, Some(6));
    assert_eq!(copy.card.def().rarity, original.card.def().rarity);
    assert_eq!(state.unit_power(copy), 2);
    assert!(state.unit_keywords(copy).has(Keywords::AIRBORNE));
    assert!(original.stealth);
    assert!(!copy.stealth);
}

#[test]
fn subtypes_survive_silence_and_control_applies_only_to_mortals() {
    let mut state = realm();
    let monster = veteran(&mut state, "Roaming Monster", 1, 6);
    let same_type = veteran(&mut state, "Barging Barghest", 1, 7);
    let mortal = veteran(&mut state, "Apprentice Wizard", 1, 8);
    let monster_type = unit(&state, monster).minion_types();
    assert_ne!(monster_type & unit(&state, same_type).minion_types(), 0);
    assert_eq!(monster_type & unit(&state, mortal).minion_types(), 0);
    for id in [monster, mortal] {
        unit_mut(&mut state, id).silenced = true;
    }
    veteran(&mut state, "King of the Realm", 0, 7);
    check_state_based(&mut state);
    assert_eq!(unit(&state, monster).minion_types(), monster_type);
    assert_eq!(unit(&state, monster).controller, 1);
    assert_eq!(unit(&state, mortal).controller, 0);
}

// Codex, Search. With three distinct nonmatching spells left in a searched
// window, each of the six bottom orders must be reachable. Follow the real
// choices so the property is independent of how a card encodes a selection.
fn bottom_orders(name: &str) {
    fn collect(state: &GameState, depth: usize, orders: &mut BTreeSet<Vec<u16>>) {
        if !state.has_pending_response() {
            orders.insert(state.players[0].spellbook.iter().map(|c| c.0).collect());
            return;
        }
        assert!(depth < 4);
        assert_eq!(state.action_player(), 0);
        assert!(state.actions(Player::P1).is_empty());
        for action in state.actions(Player::P0) {
            let mut next = state.clone();
            next.apply(Player::P0, action).unwrap();
            collect(&next, depth + 1, orders);
        }
    }
    let mut state = realm();
    let spells = ["Blink", "Zap!", "Displace"].map(card);
    state.players[0].spellbook = spells.to_vec().into();
    match name {
        "Forgotten Tomb" => {
            state.sites[7] = None;
            state.players[0].hand.push(card(name));
            play(&mut state, Action::AvatarPlaySite { hand_idx: 0, sq: 7 });
            play(&mut state, Action::ChooseFoundCard { card: None });
        }
        "Rat King" => {
            state.players[0].hand.push(card(name));
            play(
                &mut state,
                Action::CastMinion {
                    hand_idx: 0,
                    sq: 2,
                    region: Region::Surface,
                },
            );
        }
        _ => cast(&mut state, name, None, None),
    }
    let mut orders = BTreeSet::new();
    collect(&state, 0, &mut orders);
    for order in &orders {
        assert_eq!(order.len(), 3);
        assert!(spells.iter().all(|spell| order.contains(&spell.0)));
    }
    assert_eq!(orders.len(), 6, "{name}");
}

#[test]
fn black_mass_and_rat_king_allow_every_order_of_searched_spells() {
    for name in ["Black Mass", "Rat King"] {
        bottom_orders(name);
    }
}

#[test]
fn forgotten_tomb_allows_every_order_of_searched_spells() {
    bottom_orders("Forgotten Tomb");
}
