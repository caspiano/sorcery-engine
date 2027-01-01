//! Official FAQs for Quagmire.
use crate::support::*;

/// FAQ, Quagmire, on Smokestacks of Gnaak played nearby after its Genesis: "Yes. The genesis ability creates an effect
/// that lasts until the start of your next turn."
#[test]
fn smokestacks_played_later_do_not_free_the_units() {
    for smokestacks_first in [false, true] {
        let mut state = realm();
        void(&mut state, &[3, 8]);
        site(&mut state, 13, 1, "Pond");
        let mine = put(&mut state, "Bosk Troll", 0, at(4, Surface));
        let theirs = put(&mut state, "Bosk Troll", 1, at(4, Surface));
        let moves = |state: &GameState, player, unit_id| offers(state, player).contains(&Action::MoveUnit { unit_id, dest: at(9, Surface) });
        if smokestacks_first { site(&mut state, 8, 1, "Smokestacks of Gnaak"); }
        hold(&mut state, 0, "Quagmire");
        act(&mut state, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 3 });
        assert_eq!(moves(&state, 0, mine), smokestacks_first, "a silenced Quagmire has no Genesis");
        pass_turn(&mut state);
        if !smokestacks_first {
            hold(&mut state, 1, "Smokestacks of Gnaak");
            act(&mut state, 1, Action::AvatarPlaySite { hand_idx: 0, sq: 8 });
        }
        assert!(state.site_is_silenced(3));
        assert_eq!(moves(&state, 1, theirs), smokestacks_first, "the effect outlasts the ability");
        pass_turn(&mut state);
        assert!(moves(&state, 0, mine), "it ends at the start of the next turn");
    }
}
