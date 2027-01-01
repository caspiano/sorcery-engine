//! Official FAQs for Amulet of Niniane.
use crate::support::*;

/// FAQ, Amulet of Niniane, Arcade of Bones, Failed Mutation and Thing in the Ice: "Magic can't target the card and
/// the card can't be damaged by Magic (even without targeting). The card can still be targeted by non-Magic effects."
#[test]
fn magic_neither_targets_nor_damages_a_card_that_other_effects_can_target() {
    for name in ["Amulet of Niniane", "Arcade of Bones", "Failed Mutation", "Thing in the Ice", "no protection"] {
        let mut state = realm();
        let caster_id = avatar(&state, 0);
        unit_mut(&mut state, caster_id).sq = 1;
        let here = at(5, Surface);
        let id = match name {
            "Thing in the Ice" => cast_minion(&mut state, name, here),
            "Failed Mutation" => put(&mut state, name, 1, here),
            "no protection" => put(&mut state, "Ten-tonne Slug", 1, here),
            _ => put(&mut state, "Ghoul", 1, here),
        };
        match name {
            "Amulet of Niniane" => { artifact(&mut state, name, 1, here, Some(id)); }
            "Arcade of Bones" => { artifact(&mut state, name, 1, at(9, Surface), None); }
            _ => {}
        }
        let open = name == "no protection";
        hold(&mut state, 0, "Zap!");
        let zap = Action::CastMagic { hand_idx: 0, caster_id, target_sq: Some(5), target_unit: Some(id) };
        assert_eq!(offers(&state, 0).contains(&zap), open, "Zap! targets {name}");
        cast_magic(&mut state, "Minor Explosion", Some(5), None);
        assert_eq!(unit(&state, id).damage, if open { 3 } else { 0 }, "Minor Explosion damages {name}");
        // "Tap: Deal 1 damage to target minion above or below an adjacent water site and pull that minion to this location."
        let harpooneers = put(&mut state, "Ormund Harpooneers", 0, at(6, Surface));
        act_on(&mut state, 0, |action| matches!(action, Action::ActivateAbility { source_id, .. } if *source_id == harpooneers));
        assert_eq!(unit(&state, id).damage, if open { 4 } else { 1 }, "the Harpooneers target {name}");
        assert_eq!(unit(&state, id).sq, 6);
    }
}
