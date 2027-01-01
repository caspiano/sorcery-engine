//! Official FAQs for Waveshaper.
use crate::support::*;

/// A Waveshaper on the only Pond, at 2, in a realm of Valleys.
fn shore() -> GameState {
    let mut state = realm_for("Waveshaper", "Sorcerer");
    for sq in 0..20 { site(&mut state, sq, u8::from(sq >= 15), if sq == 2 { "Pond" } else { "Valley" }); }
    state
}

fn flood(state: &GameState, sq: u8) -> Action {
    Action::ActivateAbility { source_id: avatar(state, 0), ability: Activation::Printed { slot: 0, target_sq: Some(sq), target_unit: None } }
}

fn flooded(state: &GameState) -> Vec<u8> {
    (0..20).filter(|sq| *sq != 2 && state.terrain_masks().water & (1 << sq) != 0).collect()
}

fn untap(state: &mut GameState) {
    let me = avatar(state, 0);
    unit_mut(state, me).tapped = false;
}

/// FAQ, Waveshaper: "The newly flooded site becomes flooded at the same moment the previously flooded site stops being
/// flooded. If you choose the same site, there is no moment when the site isn't flood."
#[test]
fn the_flood_moves_in_one_moment() {
    for (next, alive_after) in [(7, true), (8, false)] {
        let mut state = shore();
        let wave = flood(&state, 7);
        act(&mut state, 0, wave);
        assert_eq!(flooded(&state), [7]);
        // It would die if 7 were land even for a moment.
        let swimmer = put(&mut state, "Coral-Reef Kelpie", 1, at(7, Underwater));
        untap(&mut state);
        let wave = flood(&state, next);
        act(&mut state, 0, wave);
        assert_eq!(flooded(&state), [next]);
        assert_eq!(alive(&state, swimmer), alive_after, "then {next}");
        if alive_after { assert_eq!(unit(&state, swimmer).region, Underwater); }
    }
}

/// FAQ, Waveshaper: "Can I choose the same site over and over?" "Yes, as long as it's nearby your body of water."
#[test]
fn the_same_site_may_be_chosen_while_it_is_near_your_water() {
    let mut state = shore();
    for sq in [7, 7, 7, 13] {
        untap(&mut state);
        let wave = flood(&state, sq);
        act(&mut state, 0, wave);
        assert_eq!(flooded(&state), [sq]);
    }
    // 13 was near the flood on 7. With that gone, it isn't near the Pond on 2.
    untap(&mut state);
    let offered = offers(&state, 0);
    assert!(offered.contains(&flood(&state, 7)) && !offered.contains(&flood(&state, 13)));
}

/// FAQ, Waveshaper: "If the site doesn't get flooded (e.g. Bedrock), do the minions without submerge still tap?" "Yes!"
#[test]
fn minions_at_bedrock_tap_though_it_is_not_flooded() {
    for (name, floods) in [("Bedrock", false), ("Valley", true)] {
        let mut state = shore();
        site(&mut state, 7, 1, name);
        let [walks, swims] = ["Ogre Goons", "Coral-Reef Kelpie"].map(|minion| put(&mut state, minion, 1, at(7, Surface)));
        let wave = flood(&state, 7);
        act(&mut state, 0, wave);
        assert_eq!(flooded(&state) == [7], floods, "{name}");
        assert_eq!([walks, swims].map(|id| (unit(&state, id).tapped, unit(&state, id).skip_untap)), [(true, true), (false, false)], "{name}");
    }
}
