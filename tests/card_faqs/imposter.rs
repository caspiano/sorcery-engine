//! Official FAQs for Imposter.
use crate::support::*;
use sorcery_engine::catalog::borrowed_abilities::set_aside_dragon;
use sorcery_engine::engine::{CastTarget, MinionCost};

/// Player 0's Imposter pays (3) to wear the mask of this Avatar.
fn masked(name: &str) -> GameState {
    let mut state = realm_for("Imposter", "Sorcerer");
    state.players[0].collection = vec![card(name)];
    let mana = state.available_mana(0);
    let wear = Action::activate(avatar(&state, 0), Activation::BanishForAbilities { index: 0 });
    act(&mut state, 0, wear);
    assert_eq!(state.available_mana(0), mana - 3);
    assert_eq!((state.players[0].banished.last(), state.has_pending_response()), (Some(&card(name)), false));
    state
}

/// FAQ, Imposter: "You can use Pathfinder's ability even though your atlas has duplicate sites."
#[test]
fn a_pathfinder_mask_works_with_duplicates_in_the_atlas() {
    let mut state = masked("Pathfinder");
    void(&mut state, &[7]);
    let atlas = state.players[0].atlas.len();
    assert!(atlas > 1 && state.players[0].atlas.iter().all(|&site| site == card("Valley")), "all duplicates");
    act(&mut state, 0, Action::AvatarPlayAtlasSite { sq: 7 });
    let imposter = unit(&state, avatar(&state, 0));
    assert_eq!((state.sites[7].unwrap().card, state.players[0].atlas.len()), (card("Valley"), atlas - 1));
    assert_eq!((imposter.sq, imposter.tapped), (7, true), "and moves there");
}

/// FAQ, Imposter: "You don't get to pick a Unique Dragon as Dragonlord."
#[test]
fn a_dragonlord_mask_has_no_dragon() {
    let borrows = |state: &GameState| offers(state, 0).contains(&Action::activate(avatar(state, 0), Activation::BorrowSetAside));
    let state = masked("Dragonlord");
    assert!(!borrows(&state));
    let mut dragonlord = realm_for("Dragonlord", "Sorcerer");
    assert!(set_aside_dragon(&mut dragonlord, 0, card("Ignis Rex")));
    assert!(borrows(&dragonlord), "the real Dragonlord picked one before setup");
}

/// FAQ, Imposter: "You don't roll for summoning portals as Harbinger."
#[test]
fn a_harbinger_mask_has_no_portals() {
    let portals = |mut state: GameState| {
        hold(&mut state, 0, "Bosk Troll");
        offers(&state, 0).into_iter().filter(|action| {
            matches!(action, Action::CastSpell { target: CastTarget::Minion { cost: MinionCost { use_mark: true, .. }, .. }, .. })
        }).count()
    };
    assert_eq!(portals(masked("Harbinger")), 0);
    assert!(portals(realm_for("Harbinger", "Sorcerer")) > 0, "the real Harbinger rolled for three squares during setup");
}

/// FAQ, Imposter: "Your decks and card sleeves remain as-is for Magician."
#[test]
fn a_magician_mask_leaves_the_decks_as_they_are() {
    let before = realm_for("Imposter", "Sorcerer");
    let state = masked("Magician");
    assert_eq!(state.players[0].atlas, before.players[0].atlas);
    assert_eq!(state.players[0].spellbook, before.players[0].spellbook);
    assert!(state.players[0].hand.is_empty() && offers(&state, 0).contains(&Action::AvatarDrawSite), "the atlas is still there to draw from");
}

/// FAQ, Imposter: "Your decks and card sleeves remain as-is for Magician." So the opponent still tells sites from spells.
#[test]
fn a_magician_mask_does_not_hide_which_cards_are_sites() {
    use sorcery_engine::ecs::observation::observe;
    let view = |held: [&str; 2]| {
        let mut state = masked("Magician");
        state.players[0].hand = held.map(card).to_vec();
        observe(&state, 1.try_into().unwrap(), &StaticScriptRegistry::build())
    };
    assert!(view(["Zap!", "Valley"]) != view(["Zap!", "Zap!"]));
}
