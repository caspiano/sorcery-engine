//! Official FAQs for Pact with the Devil.
use crate::support::*;

/// FAQ, Pact with the Devil: "Round up the life loss. For example, if you had 3 life, you'd lose 2, ending up at 1."
#[test]
fn the_life_loss_is_rounded_up() {
    for (life, left) in [(3, 1), (20, 10), (15, 7), (1, 0)] {
        let mut state = realm();
        let me = avatar(&state, 0);
        unit_mut(&mut state, me).life = life;
        cast_magic(&mut state, "Pact with the Devil", None, None);
        act(&mut state, 0, Action::ChooseSacrifice { sacrifice: false });
        assert_eq!(unit(&state, me).life, left, "from {life}");
        act(&mut state, 0, Action::DeclareDrawSplit { sites: 0 });
        for _ in 0..3 { act(&mut state, 0, Action::DrawChoice { deck: DeckChoice::Spellbook }); }
        assert_eq!(state.players[0].hand.len(), 3);
    }
}
