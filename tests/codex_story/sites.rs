use super::*;
use sorcery_engine::cards::{CardType, Rarity};
use sorcery_engine::engine::Activation;

// Codex, Site. Mirror Realm is already a copy on entry (Mirror Realm FAQ).
// The effective site gives mana to its controller, while the physical site
// belongs to the player who played it and returns to that player's cemetery.
#[test]
fn a_copied_postern_gate_enters_under_the_opponents_control_and_dies_as_mirror_realm() {
    for owner in [0, 1] {
        for physical in ["Postern Gate", "Mirror Realm"] {
            let mut state = realm();
            state.active_player = owner;
            site(&mut state, "Valley", owner, 12);
            site(&mut state, "Postern Gate", owner, 6);
            state.sites[7] = None;
            let opponent = 1 - owner;
            let before = [owner, opponent].map(|p| state.source_mana(p));
            state.players[usize::from(owner)].hand.push(card(physical));
            let action = if physical == "Mirror Realm" {
                Action::PlaySiteCopy {
                    hand_idx: Some(0),
                    sq: 7,
                    source_sq: 6,
                }
            } else {
                Action::AvatarPlaySite { hand_idx: 0, sq: 7 }
            };
            play(&mut state, action);
            let entered = state.sites[7].unwrap();
            assert_eq!(entered.name(), "Postern Gate");
            assert!(entered.has_rarity(Rarity::Elite));
            assert_eq!(entered.card.def().card_type, CardType::Site);
            assert_eq!(entered.card.def().cost.unwrap_or_default(), 0);
            assert_eq!(entered.physical_card(), card(physical));
            assert_eq!(
                (entered.owner, entered.controller),
                (owner, opponent),
                "{physical}"
            );
            assert_eq!(state.source_mana(owner), before[0]);
            assert_eq!(state.source_mana(opponent), before[1] + 1);
            let source_id = veteran(&mut state, "Asmodeus", owner, 7);
            play(
                &mut state,
                Action::ActivateAbility {
                    source_id,
                    ability: Activation::BreakStealth,
                },
            );
            assert_eq!(
                state.players[usize::from(owner)].cemetery.as_slice(),
                [card(physical)]
            );
            assert!(state.players[usize::from(opponent)].cemetery.is_empty());
            assert!(state.sites[7].unwrap().is_rubble);
            assert_eq!(state.sites[7].unwrap().card, card("Rubble"));
            assert_eq!([owner, opponent].map(|p| state.source_mana(p)), before);
        }
    }
}
