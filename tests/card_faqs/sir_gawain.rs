//! Official FAQs for Sir Gawain.
use crate::support::*;

fn draws(state: &GameState) -> bool {
    offers(state, 1).contains(&Action::DeclareDrawSplit { sites: 0 })
}

/// FAQ, Sir Gawain, on a Poison Nova that kills him directly and with redirected damage: "Yes, as long as some damage was
/// redirected and he dies immediately as that damage is applied."
#[test]
fn he_draws_if_some_of_the_damage_that_kills_him_was_redirected() {
    for with_ally in [true, false] {
        let mut state = realm();
        let gawain = put(&mut state, "Sir Gawain", 1, at(7, Surface));
        let ally = with_ally.then(|| put(&mut state, "Foot Soldier", 1, at(8, Surface)));
        cast_magic(&mut state, "Poison Nova", None, None);
        assert_eq!(draws(&state), with_ally, "his ally was hit too: {with_ally}");
        if let Some(ally) = ally {
            act(&mut state, 1, Action::DeclareDrawSplit { sites: 0 });
            act(&mut state, 1, Action::DrawChoice { deck: DeckChoice::Spellbook });
            assert!(alive(&state, ally), "Gawain took its damage");
        }
        assert!(!alive(&state, gawain));
        assert_eq!(state.players[1].hand.len(), usize::from(with_ally));
    }
}

/// FAQ, Sir Gawain: "Damage from earlier in the turn isn't sufficient; it must be redirected damage at the moment of his death."
#[test]
fn redirected_damage_from_earlier_in_the_turn_does_not_draw() {
    let mut state = realm();
    let gawain = put(&mut state, "Sir Gawain", 1, at(7, Surface));
    let ally = put(&mut state, "Foot Soldier", 1, at(12, Surface));
    cast_magic(&mut state, "Zap!", Some(12), Some(ally));
    assert_eq!((alive(&state, ally), unit(&state, gawain).damage), (true, 1));
    cast_magic(&mut state, "Arc Lightning", Some(7), Some(gawain));
    assert!(!alive(&state, gawain) && !draws(&state));
    assert_eq!(state.players[1].hand.len(), 0);
}
