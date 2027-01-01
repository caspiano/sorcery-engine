//! Official FAQs for Death Dealer.
use crate::support::*;

/// FAQ, Death Dealer: it kills minions everywhere in the realm, "even in the void or underground or underwater".
#[test]
fn it_kills_minions_in_every_region() {
    let mut state = realm();
    void(&mut state, &[9]);
    site(&mut state, 18, 1, "Pond");
    let victims: Vec<_> = [
        ("Brown Bears", at(19, Surface)), ("Hounds of Ondaros", at(9, Void)),
        ("Cave Trolls", at(16, Underground)), ("Sea Serpent", at(18, Underwater)),
    ].into_iter().flat_map(|(name, place)| [0, 1].map(|player| put(&mut state, name, player, place))).collect();
    settle(&mut state);
    assert!(victims.iter().all(|&id| alive(&state, id)));
    let dealer = cast_minion(&mut state, "Death Dealer", at(7, Surface));
    assert!(victims.iter().all(|&id| !alive(&state, id)));
    assert!([dealer, avatar(&state, 0), avatar(&state, 1)].iter().all(|&id| alive(&state, id)));
}
