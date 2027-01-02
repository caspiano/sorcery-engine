//! Where a minion can be cast. A printed rule names places ("any site", "a corner"), and the minion's abilities decide
//! separately whether it can be there on the surface, underground, underwater or in the void.
use sorcery_engine::actions::expand_actions_without_hooks;
use sorcery_engine::cards::{Keywords, card_by_name};
use sorcery_engine::effects::summon_token_at;
use sorcery_engine::engine::{Action, CastTarget, DeckSpec, apply_action_with, create_game_with_first};
use sorcery_engine::grid::{Loc, Region};
use sorcery_engine::state::{GameState, Phase, Site};
use sorcery_engine::StaticScriptRegistry;

use Region::{Surface, Underground, Underwater, Void};

/// Player 0 has squares 0 to 9 and the Kingdom of Agartha, which lets every minion burrow. Player 1 has the others.
/// Squares 10 and 15 are void. Stream is water, and Glastonbury Tor is Unique.
const SITES: [&str; 20] = [
    "Valley", "Valley", "Kingdom of Agartha", "Stream", "Spire",
    "Spire", "Bonfire", "Stream", "Bonfire", "Spire",
    "", "Valley", "Stream", "Valley", "Valley",
    "", "Valley", "Valley", "Glastonbury Tor", "Stream",
];
/// The last one is the Avatar.
const ENEMIES: [u8; 5] = [6, 7, 12, 13, 17];

fn realm(avatar: &str, card: &str) -> GameState {
    let deck = |avatar| DeckSpec {
        collection: Vec::new(), avatar: card_by_name(avatar).unwrap(), spellbook: Vec::new(), atlas: Vec::new(),
    };
    let mut state = create_game_with_first([deck(avatar), deck("Sorcerer")], 17, 0);
    state.phase = Phase::Main;
    state.turn = 3;
    state.players[0].hand.push(card_by_name(card).unwrap());
    for (sq, name) in SITES.iter().enumerate() {
        state.sites[sq] = card_by_name(name).map(|card| Site::played(card, u8::from(sq > 9), sq as u8));
    }
    for sq in &ENEMIES[..4] {
        summon_token_at(&mut state, "Foot Soldier", 1, *sq, Surface).unwrap();
    }
    state.gain_mana(0, 10);
    state
}

/// What a card's rule adds to the usual places, and what it excludes.
struct Rule {
    card: &'static str,
    may: fn(&GameState, Loc) -> bool,
    must: fn(&GameState, Loc) -> bool,
}

fn water(sq: u8) -> bool { SITES[usize::from(sq)] == "Stream" }
fn enemy(sq: u8) -> bool { ENEMIES.contains(&sq) }
fn corner(sq: u8) -> bool { [0, 4, 15, 19].contains(&sq) }

const RULES: [Rule; 12] = [
    Rule { card: "Castle Servants", may: |_, _| false, must: |_, _| true },
    Rule { card: "Fey Changeling", may: |_, _| true, must: |_, _| true },
    Rule { card: "Roaming Monster", may: |_, _| true, must: |_, _| true },
    Rule { card: "Saracen Scout", may: |_, at| !enemy(at.sq), must: |_, _| true },
    Rule { card: "Saracen Raiders", may: |_, at| !enemy(at.sq), must: |_, _| true },
    Rule { card: "Castle Haunt", may: |_, at| at.sq == 18, must: |_, _| true },
    Rule { card: "Sewer Rats", may: |_, at| at.region != Surface, must: |_, _| true },
    Rule { card: "Lugbog Cat", may: |_, _| true, must: |_, at| water(at.sq) },
    Rule { card: "Weathered Trunks", may: |_, _| false, must: |_, at| at.sq <= 9 && enemy(at.sq) },
    Rule { card: "The Ninth Legion", may: |_, _| false, must: |_, at| corner(at.sq) },
    Rule { card: "Forsaken", may: |_, _| false, must: |_, at| at.sq % 5 == 0 || at.sq % 5 == 4 },
    Rule { card: "Dormant Monstrosity", may: |_, _| false, must: |_, at| corner(at.sq) && at.region == Void },
];

/// The levels at which this minion can be in the square, whatever its rule says.
fn can_be_at(card: &str, at: Loc) -> bool {
    let keywords = card_by_name(card).unwrap().def().keywords;
    let site = !SITES[usize::from(at.sq)].is_empty();
    match at.region {
        Surface => site,
        Underground => site && !water(at.sq),
        Underwater => water(at.sq) && keywords.has(Keywords::SUBMERGE),
        Void => !site && keywords.has(Keywords::VOIDWALK),
    }
}

fn everywhere() -> impl Iterator<Item = Loc> {
    (0..20).flat_map(|sq| [Surface, Underground, Underwater, Void].map(|region| Loc { sq, region }))
}

fn cast(state: &mut GameState, action: Action) -> Result<(), &'static str> {
    apply_action_with::<false, _>(state, 0, action, &StaticScriptRegistry::build(), &mut Vec::new())
}

#[test]
fn a_rule_about_places_applies_at_every_level_the_minion_can_be() {
    for Rule { card, may, must } in RULES {
        let mut state = realm("Avatar of Earth", card);
        summon_token_at(&mut state, "Foot Soldier", 0, 0, Underground).unwrap();
        let offers = expand_actions_without_hooks(&state, 0);
        let mut count = [0; 4];
        for at in everywhere() {
            let usual = at.sq <= 9 || at.region == Void;
            let expected = can_be_at(card, at) && (usual || may(&state, at)) && must(&state, at);
            let action = Action::CastMinion { hand_idx: 0, sq: at.sq, region: at.region };
            assert_eq!(offers.contains(&action), expected, "{card} {at:?}");
            assert_eq!(cast(&mut state.clone(), action).is_ok(), expected, "{card} {at:?}");
            count[at.region as usize] += u8::from(expected);
        }
        assert!(count.iter().any(|&places| places > 0), "{card} can be cast somewhere");
    }
}

/// Harbinger's mark adds a place like any other rule that says "may". It doesn't make the site there allied, and the
/// minion still has to follow its own restrictions.
#[test]
fn a_harbinger_mark_adds_a_place_without_lifting_a_restriction() {
    for marked in [4, 6, 12, 15, 18, 19] {
        for Rule { card, must, .. } in RULES {
            let mut state = realm("Harbinger", card);
            state.harbinger_squares[0] = 1 << marked;
            let offers = expand_actions_without_hooks(&state, 0);
            for at in everywhere() {
                let expected = at.sq == marked && can_be_at(card, at) && must(&state, at);
                let offered = offers.iter().any(|action| matches!(action,
                    Action::CastSpell { target: CastTarget::Minion { dest, cost }, .. } if *dest == at && cost.use_mark));
                assert_eq!(offered, expected, "{card} {at:?} with {marked} marked");
            }
        }
    }
}
