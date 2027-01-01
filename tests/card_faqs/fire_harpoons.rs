//! Official FAQs for Fire Harpoons!
use crate::support::*;

/// A Wizard on square 6 in this region, with the Harpoons in hand.
fn caster_in(region: Region) -> (GameState, u16) {
    let mut state = realm();
    match region {
        Void => void(&mut state, &[6]),
        Underwater => site(&mut state, 6, 0, "Pond"),
        _ => site(&mut state, 6, 0, "Valley"),
    }
    site(&mut state, 7, 0, "Pond");
    site(&mut state, 11, 0, "Valley");
    let caster = put(&mut state, "Apprentice Wizard", 0, at(6, Surface));
    let keyword = match region {
        Void => Keywords::VOIDWALK,
        Underwater => Keywords::SUBMERGE,
        _ => Keywords::BURROWING,
    };
    let wizard = unit_mut(&mut state, caster);
    wizard.extra_keywords = Keywords(wizard.extra_keywords.0 | keyword);
    wizard.region = region;
    hold(&mut state, 0, "Fire Harpoons!");
    (state, caster)
}

fn cast(caster_id: u16, target_unit: Option<u16>) -> Action {
    Action::CastMagic { hand_idx: 0, caster_id, target_sq: None, target_unit }
}

/// FAQ, Fire Harpoons!: "Because the Water site is not targeted, and because the card text uses 'site' instead of 'location',
/// the site does not need to be in the same region as the caster."
#[test]
fn a_caster_in_any_region_can_use_an_adjacent_water_site() {
    for region in [Surface, Underground, Underwater, Void] {
        for from in [Surface, Underwater] {
            let (mut state, caster) = caster_in(region);
            let target = put(&mut state, "Nommo Monitor", 1, at(7, from));
            // The Monitor has Submerge and Voidwalk already.
            unit_mut(&mut state, target).extra_keywords = Keywords(Keywords::BURROWING);
            let ashore = put(&mut state, "Bosk Troll", 1, at(11, Surface));
            assert!(!offers(&state, 0).contains(&cast(caster, Some(ashore))), "square 11 is land");
            act(&mut state, 0, cast(caster, Some(target)));
            let monitor = unit(&state, target);
            assert_eq!((monitor.damage, monitor.sq, monitor.region), (1, 6, region), "{region:?} from {from:?}");
        }
    }
}

/// FAQ, Fire Harpoons!: "Can I cast this spell without a target just to draw a card?" "No. To cast a spell, you must specify all targets."
#[test]
fn it_cannot_be_cast_without_a_target() {
    let (mut state, caster) = caster_in(Surface);
    let casts = |state: &GameState| offers(state, 0).into_iter().filter(|action| matches!(action, Action::CastMagic { .. })).collect::<Vec<_>>();
    put(&mut state, "Bosk Troll", 1, at(11, Surface));
    assert_eq!(casts(&state), [], "no minion at an adjacent water site");
    let mut refused = state.clone();
    assert!(apply_action_with::<false, _>(&mut refused, 0, cast(caster, None), &StaticScriptRegistry::build(), &mut vec![]).is_err());
    assert_eq!(refused.players[0].hand, [card("Fire Harpoons!")]);

    let target = put(&mut state, "Bosk Troll", 1, at(7, Surface));
    let found = casts(&state);
    assert!(found.contains(&cast(caster, Some(target))));
    assert!(found.iter().all(|action| matches!(action, Action::CastMagic { target_unit: Some(id), .. } if *id == target)), "{found:?}");
}
