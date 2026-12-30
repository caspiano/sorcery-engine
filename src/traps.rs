pub(crate) mod damage;
pub(crate) mod flight;
pub(crate) mod reactivation;

use crate::cards::CardId;
use crate::state::GameState;

/// Turn a face-down trap face up without paying for or resolving its
/// ability. Springing a trap uses the same transition after paying.
pub fn disarm_trap(state: &mut GameState, sq: u8) -> Option<CardId> {
    let site = state.sites.get_mut(usize::from(sq))?.as_mut()?;
    let card = site.face_down.take()?;
    site.card = card;
    site.trap_revealed = false;
    state.refresh_ongoing_effects();
    Some(card)
}

/// Return a face-up trap to its draft-site disguise. It stays in play and
/// both players know its identity because it was already face up.
pub fn reset_trap(state: &mut GameState, sq: u8) -> bool {
    let Some(site) = state.sites.get_mut(usize::from(sq)).and_then(Option::as_mut) else {
        return false;
    };
    let Some(disguise) = crate::generated_cards::trap_disguise(site.card) else {
        return false;
    };
    site.face_down = Some(site.card);
    site.card = disguise;
    site.trap_revealed = true;
    state.refresh_ongoing_effects();
    true
}
