//! Official FAQs for Magellan Globe.
use crate::support::*;
use sorcery_engine::ecs::geometry::occupied_squares;
use sorcery_engine::grid::{CardinalDirection, bit};

/// The realm with the Globe in play, or without it.
fn round(globe: bool) -> GameState {
    let mut state = realm();
    if globe { artifact(&mut state, "Magellan Globe", 0, at(12, Surface), None); }
    state
}

/// Slugs with 7 life on these squares, to measure damage.
fn slugs<const N: usize>(state: &mut GameState, squares: [u8; N]) -> [u16; N] {
    squares.map(|sq| put(state, "Ten-tonne Slug", 1, at(sq, Surface)))
}

/// FAQ, Magellan Globe: can "an aura or an oversized unit be cast on the edge of the realm, spanning the realm?" "Yes."
#[test]
fn an_aura_or_an_oversized_minion_can_be_cast_across_the_edge() {
    // Square 4 is the east end of the southern row. The next squares east are 0 and 5.
    let span = bit(4) | bit(0) | bit(9) | bit(5);
    for globe in [false, true] {
        let mut state = round(globe);
        hold(&mut state, 0, "Silence");
        assert_eq!(offers(&state, 0).contains(&Action::CastAura { hand_idx: 0, anchor_sq: 4 }), globe);
        hold(&mut state, 0, "Mountain Giant");
        let giant = Action::CastMinion { hand_idx: 0, sq: 4, region: Surface };
        assert_eq!(offers(&state, 0).contains(&giant), globe);
        if !globe { continue; }
        act(&mut state, 0, giant);
        let giant = named(&state, "Mountain Giant");
        assert_eq!(occupied_squares(unit(&state, giant)), span);
        let west = put(&mut state, "Cloud Spirit", 1, at(5, Surface));
        cast_aura(&mut state, "Silence", 4);
        assert_eq!(state.auras[0].sq_mask, span);
        assert!(unit(&state, west).silenced);
    }
}

/// FAQ, Magellan Globe: "The grid can span edges of the realm as needed, since they are connected."
#[test]
fn a_damage_grid_spans_the_edges() {
    for globe in [false, true] {
        let wrapped = |damage: i16| if globe { damage } else { 0 };
        // Major Explosion deals 7 in the center, 5 beside it and 3 at the corners.
        let mut state = round(globe);
        let hit = slugs(&mut state, [3, 9, 8, 0, 5, 19, 18, 15]);
        cast_magic(&mut state, "Major Explosion", Some(4), None);
        let dealt = hit.map(|id| unit(&state, id).damage);
        assert_eq!(dealt, [5, 5, 3, wrapped(5), wrapped(3), wrapped(5), wrapped(3), wrapped(3)], "Major Explosion, Globe {globe}");
    }
}

/// FAQ, Magellan Globe: "The grid can span edges of the realm as needed, since they are connected."
#[test]
fn a_damage_grid_aimed_at_the_edge_comes_in_on_the_other_side() {
    for globe in [false, true] {
        // Cone of Flame deals 5 one step ahead and 3 two steps ahead. South of square 2 is the northern row.
        let mut state = round(globe);
        let hit = slugs(&mut state, [16, 18, 11, 12, 13]);
        let foe = avatar(&state, 1);
        cast_magic(&mut state, "Cone of Flame", None, None);
        act(&mut state, 0, Action::ChooseDirection { direction: CardinalDirection::South });
        let dealt = hit.map(|id| unit(&state, id).damage);
        assert_eq!(dealt, if globe { [0, 0, 3, 3, 3] } else { [0; 5] }, "Globe {globe}");
        assert_eq!(unit(&state, foe).life, if globe { 15 } else { 20 }, "Globe {globe}");
    }
}

/// FAQ, Magellan Globe: "Will effects that check "adjacent" or "nearby" (e.g. Poison Nova) span edges of the realm?" "Yes."
#[test]
fn adjacent_and_nearby_span_the_edges() {
    for globe in [false, true] {
        let mut state = round(globe);
        let caster = avatar(&state, 0);
        unit_mut(&mut state, caster).sq = 0;
        // Squares 4 and 15 are across one edge, 19 is across the corner, and 3 is 2 steps away.
        let across = slugs(&mut state, [4, 15, 19]);
        let far = put(&mut state, "Ten-tonne Slug", 1, at(3, Surface));
        cast_magic(&mut state, "Poison Nova", None, None);
        assert_eq!(across.map(|id| alive(&state, id)), [!globe; 3]);
        assert!(alive(&state, far));

        // Angry Mob kills an adjacent Unique or Elite minion. Square 19 isn't adjacent to square 0.
        let mut state = round(globe);
        let [beside, corner] = [4, 19].map(|sq| put(&mut state, "The Green Knight", 1, at(sq, Surface)));
        cast_minion(&mut state, "Angry Mob", at(0, Surface));
        let can_kill = |state: &GameState, id| offers(state, 0).iter().any(|action| matches!(action, Action::ChooseGenesisTarget { id: Some(target), .. } if *target == id));
        assert_eq!(can_kill(&state, beside), globe);
        assert!(!can_kill(&state, corner));
    }
}

/// FAQ, Magellan Globe: "Can Airborne units in one corner of the realm fly directly to the opposite corner?" "Yes."
#[test]
fn an_airborne_unit_flies_from_corner_to_corner() {
    for globe in [false, true] {
        let mut state = round(globe);
        let [imp, walker] = ["Pith Imp", "Bosk Troll"].map(|name| put(&mut state, name, 0, at(0, Surface)));
        let fly = |unit_id| Action::MoveUnit { unit_id, dest: at(19, Surface) };
        assert_eq!(offers(&state, 0).contains(&fly(imp)), globe);
        assert!(!offers(&state, 0).contains(&fly(walker)), "only Airborne units move diagonally");
        if globe {
            act(&mut state, 0, fly(imp));
            assert_eq!(unit(&state, imp).sq, 19);
        }
    }
}

/// FAQ, Magellan Globe: "The grid can span edges of the realm as needed, since they are connected." So a grid has the same
/// shape wherever it is. One that is wider than the realm meets itself, and still covers each square once.
#[test]
fn a_damage_grid_has_the_same_shape_everywhere() {
    for name in ["Major Explosion", "Craterize"] {
        let dealt = |centre: u8| {
            let mut state = round(true);
            let hit: [u16; 20] = slugs(&mut state, std::array::from_fn(|sq| sq as u8));
            for id in hit { unit_mut(&mut state, id).power_mod = 30; }
            let caster_id = avatar(&state, 0);
            unit_mut(&mut state, caster_id).sq = centre;
            state.players[0].hand = vec![card(name), card("Valley")];
            act(&mut state, 0, Action::CastMagic { hand_idx: 0, caster_id, target_sq: Some(centre), target_unit: None });
            while state.has_pending_response() {
                let next = offers(&state, 0)[0];
                act(&mut state, 0, next);
            }
            // Read the damage by how far east and north of the centre each square is.
            let from_centre: [i16; 20] = std::array::from_fn(|step| {
                let (x, y) = ((usize::from(centre) % 5 + step % 5) % 5, (usize::from(centre) / 5 + step / 5) % 4);
                unit(&state, hit[y * 5 + x]).damage
            });
            from_centre
        };
        let middle = dealt(12);
        assert!(middle[0] > 0 && middle[1] > 0, "{name}: {middle:?}");
        for centre in [0, 4, 9, 15, 19] { assert_eq!(dealt(centre), middle, "{name} on {centre}"); }
    }
}

/// The same FAQ, for a cross that must be placed wholly in the realm.
#[test]
fn a_day_of_judgment_can_be_placed_across_the_edges() {
    for globe in [false, true] {
        let mut state = round(globe);
        // Bears, since a Slug is a Monster and so is Evil.
        let hit = [3, 9, 0, 1, 19, 14].map(|sq| put(&mut state, "Brown Bears", 1, at(sq, Surface)));
        cast_magic(&mut state, "Day of Judgment", None, None);
        let corner = Action::ChooseSquare { sq: Some(4) };
        assert_eq!(offers(&state, 0).contains(&corner), globe);
        if !globe { continue; }
        act(&mut state, 0, corner);
        act(&mut state, 0, Action::ChooseDirection { direction: CardinalDirection::West });
        assert_eq!(hit.map(|id| unit(&state, id).damage), [3, 3, 3, 3, 3, 0], "the long arm comes in at squares 0 and 1");
    }
}
