//! Official FAQs for Key to the City.
use crate::support::*;
use sorcery_engine::engine::SiteTarget;

/// FAQ, Key to the City, on Flooded sites: "Even a bearer of Key to the City will see the water threshold and treat it as a
/// water site. e.g. It will die in the subsurface if it doesn't have Submerge, it can't be forcefully Burrowed, etc."
#[test]
fn its_bearer_still_treats_a_flooded_site_as_water() {
    // Flood is an aura. Floodplain floods with an ability of a site, which the bearer ignores.
    for source in [None, Some("Flood"), Some("Floodplain")] {
        let flooded = source.is_some();
        for (name, region) in [("Dwarven Digging Team", Underground), ("Sewer Rats", Underground), ("Sewer Rats", Surface)] {
            let mut state = realm();
            site(&mut state, 7, 0, "Valley");
            site(&mut state, 6, 0, "Floodplain");
            let bearer = put(&mut state, name, 0, at(7, region));
            artifact(&mut state, "Key to the City", 0, at(7, region), Some(bearer));
            settle(&mut state);
            match source {
                Some("Flood") => cast_aura(&mut state, "Flood", 7),
                Some(_) => act(&mut state, 0, Action::ActivateSite { sq: 6, target: SiteTarget::Site(7) }),
                None => {}
            }
            assert_eq!(state.terrain_masks().water & 1 << 7 != 0, flooded);
            if region == Surface { cast_magic(&mut state, "Bury", None, Some(bearer)); }
            let now = state.unit_index(bearer).map(|slot| state.units[slot].region);
            assert_eq!(now, match (name, region) {
                ("Dwarven Digging Team", _) if flooded => None,
                (_, Underground) => Some(if flooded { Underwater } else { Underground }),
                _ => Some(if flooded { Surface } else { Underground }),
            }, "{source:?}: {name} from {region:?}");
        }
    }
}
