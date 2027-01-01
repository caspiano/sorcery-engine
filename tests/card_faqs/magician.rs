//! Official FAQs for Magician.
use crate::support::*;
use sorcery_engine::ecs::observation::observe;

/// A Magician in seat `seat` against a Sorcerer, with this hand.
fn magician(seat: u8, hand: &[&str]) -> GameState {
    let mut state = if seat == 0 { realm_for("Magician", "Sorcerer") } else { realm_for("Sorcerer", "Magician") };
    let player = &mut state.players[usize::from(seat)];
    player.atlas.clear();
    player.hand = hand.iter().map(|name| card(name)).collect();
    state
}

fn hand(state: &GameState, player: u8) -> Vec<&'static str> {
    state.players[usize::from(player)].hand.iter().map(|card| card.def().name).collect()
}

/// FAQ, Magician: "All cards in your spellbook are considered spells while in your spellbook, so you can draw it normally."
#[test]
fn an_effect_that_draws_a_spell_can_draw_a_site() {
    let mut state = magician(0, &["Vanishment"]);
    state.players[0].spellbook.push(card("Valley"));
    let caster_id = avatar(&state, 0);
    act(&mut state, 0, Action::CastMagic { hand_idx: 0, caster_id, target_sq: None, target_unit: None });
    assert_eq!(hand(&state, 0), ["Valley"]);
    // It is a site again in the hand.
    void(&mut state, &[3]);
    act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 3 });
    assert_eq!(state.sites[3].unwrap().card, card("Valley"));
}

/// FAQ, Magician: "If resolve Stone Rain, you must honestly state how many sites you have in your hand at that moment."
#[test]
fn stone_rain_counts_the_sites_in_hand() {
    for (rest, damage) in [(["Zap!", "Zap!"], 1), (["Valley", "Zap!"], 2), (["Valley", "Pond"], 3)] {
        let mut state = magician(0, &["Stone Rain", rest[0], rest[1]]);
        let slug = put(&mut state, "Ten-tonne Slug", 1, at(7, Surface));
        let caster_id = avatar(&state, 0);
        act(&mut state, 0, Action::CastMagic { hand_idx: 0, caster_id, target_sq: Some(7), target_unit: None });
        assert_eq!(unit(&state, slug).damage, damage, "{rest:?}");
    }
}

/// FAQ, Magician: "If your opponent plays Pith Imp, you must honestly specify your spells in hand, and randomly select from only those."
#[test]
fn pith_imp_steals_only_a_spell() {
    for (held, left) in [(["Valley", "Zap!", "Pond"], &["Valley", "Pond"][..]), (["Valley", "Pond", "Spire"], &["Valley", "Pond", "Spire"])] {
        let mut state = magician(1, &held);
        cast_minion(&mut state, "Pith Imp", at(7, Surface));
        assert_eq!(hand(&state, 1), left);
    }
}

/// FAQ, Magician: with no spells in hand, a first attack on "your Wizard's Den" discards nothing.
#[test]
fn wizards_den_discards_only_a_spell() {
    for (held, left, discarded) in [(["Valley", "Zap!"], &["Valley"][..], &["Zap!"][..]), (["Valley", "Pond"], &["Valley", "Pond"], &[])] {
        let mut state = magician(1, &held);
        site(&mut state, 8, 1, "Wizard's Den");
        let attacker_id = put(&mut state, "Bosk Troll", 0, at(8, Surface));
        act(&mut state, 0, Action::AttackSite { attacker_id, sq: 8 });
        assert!(state.sites[8].unwrap().successfully_attacked);
        assert_eq!(hand(&state, 1), left);
        assert_eq!(state.players[1].cemetery.iter().map(|card| card.def().name).collect::<Vec<_>>(), discarded);
    }
}

/// FAQ, Magician: "If you play Sisters of Avalon and have no spells in hand", you discard nothing.
#[test]
fn sisters_of_avalon_discard_only_a_spell() {
    for (held, left) in [(["Sisters of Avalon", "Valley", "Zap!"], &["Valley", "Pond"][..]), (["Sisters of Avalon", "Valley", "Spire"], &["Valley", "Spire", "Pond"])] {
        let mut state = magician(0, &held);
        state.players[0].spellbook.push(card("Pond"));
        act(&mut state, 0, Action::CastMinion { hand_idx: 0, sq: 7, region: Surface });
        assert_eq!(hand(&state, 0), left);
        assert_eq!(state.players[0].cemetery.contains(&card("Zap!")), held.contains(&"Zap!"));
    }
}

/// FAQ, Magician: "your opponent doesn't know which cards are spells and which are sites."
/// A Magician's sites and spells have the same sleeves. Only an effect that asks makes the count known.
#[test]
fn the_opponent_cannot_tell_sites_from_spells_in_hand() {
    for (name, hidden) in [("Magician", true), ("Sorcerer", false)] {
        let view = |held: [&str; 2]| {
            let mut state = realm_for(name, "Sorcerer");
            state.players[0].hand = held.map(card).to_vec();
            observe(&state, 1.try_into().unwrap(), &StaticScriptRegistry::build())
        };
        assert_eq!(view(["Zap!", "Valley"]) == view(["Zap!", "Zap!"]), hidden, "{name}");
    }
}

/// The same FAQ, for a card that is drawn face down from the collection. Erik's Curiosa: "Draw a card from your collection."
#[test]
fn the_opponent_cannot_tell_what_kind_of_card_came_from_the_collection() {
    for (name, hidden) in [("Magician", true), ("Sorcerer", false)] {
        let view = |drawn: &str| {
            let mut state = realm_for(name, "Sorcerer");
            state.players[0].collection = vec![card("Pond"), card("Blink")];
            let bearer = avatar(&state, 0);
            let source_id = artifact(&mut state, "Erik's Curiosa", 0, at(2, Surface), Some(bearer));
            act(&mut state, 0, Action::ActivateAbility { source_id, ability: Activation::Printed { slot: 0, target_sq: None, target_unit: None } });
            act(&mut state, 0, Action::DrawFromCollection { card: card(drawn) });
            assert_eq!(hand(&state, 0), [drawn]);
            let seen = observe(&state, 1.try_into().unwrap(), &StaticScriptRegistry::build());
            assert!(!format!("{:?}", seen.players[0].revealed_hand).contains(&format!("{:?}", card(drawn))), "face down");
            seen
        };
        assert_eq!(view("Pond") == view("Blink"), hidden, "{name}");
    }
}
