//! §§195.1–2. Protection follows the source of an instruction.
//! Altering the terrain and directly moving a unit are separate instructions.
use sorcery_engine::session::Player;
use super::*;
use sorcery_engine::engine::{SiteSelection, SlotOrder};
use sorcery_engine::grid::Region::{Underground, Underwater};

fn hummocks() -> GameState {
    let mut s = realm();
    s.sites[1] = None;
    s.players[0].hand.push(card("Humming Hummocks"));
    act(&mut s, 0, Action::AvatarPlaySite { hand_idx: 0, sq: 1 });
    s
}

// §44.4. Hummocks protects the ally. Its gear is still affected, and
// drops if the two separate. The Amulet blocks targeting and damage.
#[test]
fn a_spell_targeting_the_site_sinks_unprotected_occupants_and_loose_or_carried_gear() {
    for (spell, terrain, depth) in [
        ("Cave-In", "Valley", Underground),
        ("Stormy Seas", "Pond", Underwater),
    ] {
        let mut s = hummocks();
        site(&mut s, 6, 0, terrain);
        let ally = put(&mut s, "Sewer Rats", 0, surface(6));
        let amulet = put(&mut s, "Sewer Rats", 1, surface(6));
        let key = put(&mut s, "Sewer Rats", 1, surface(6));
        artifact(&mut s, "Bull Whip", 0, surface(6), Some(ally));
        artifact(&mut s, "Amulet of Niniane", 1, surface(6), Some(amulet));
        artifact(&mut s, "Key to the City", 1, surface(6), Some(key));
        artifact(&mut s, "Bull Whip", 0, surface(6), None);
        s.players[0].hand.push(card(spell));
        let caster_id = s.players[0].avatar_unit_id;
        act(
            &mut s,
            0,
            Action::CastMagic {
                hand_idx: 0,
                caster_id,
                target_sq: Some(6),
                target_unit: None,
            },
        );
        assert_eq!(unit(&s, ally).region, Surface, "{spell}");
        for id in [amulet, key] {
            assert_eq!(unit(&s, id).region, depth);
        }
        assert_eq!(s.artifacts.len(), 4);
        for (item, bearer) in s
            .artifacts
            .iter()
            .zip([None, Some(amulet), Some(key), None])
        {
            assert_eq!((item.sq, item.region, item.carried_by), (6, depth, bearer));
        }
    }
}

// The Atlantean Fate FAQ explicitly includes Ordinary water in Genesis.
#[test]
fn atlantean_fate_changes_sites_but_spares_protected_allies_on_new_and_old_water() {
    let mut s = hummocks();
    for (sq, terrain) in [(6, "Beacon"), (7, "Pond")] {
        site(&mut s, sq, 0, terrain);
    }
    let ids = [6, 7].map(|sq| {
        let ally = put(&mut s, "Coral-Reef Kelpie", 0, surface(sq));
        let enemy = put(&mut s, "Coral-Reef Kelpie", 1, surface(sq));
        (ally, enemy)
    });
    cast_aura(&mut s, "Atlantean Fate", 6);
    assert!(s.site_is_silenced(6));
    assert!(!s.site_is_silenced(7));
    for (ally, enemy) in ids {
        assert_ne!(s.terrain_masks().water & (1 << unit(&s, ally).sq), 0);
        assert_eq!(unit(&s, enemy).region, Underwater);
        assert_eq!(unit(&s, ally).region, Surface);
    }
}

#[test]
fn wrath_of_the_sea_floods_the_land_before_checking_which_minions_can_sink() {
    let mut s = hummocks();
    site(&mut s, 6, 0, "Valley");
    site(&mut s, 7, 0, "Pond");
    // §195.13 and the Key to the City FAQ on Flooded. A protected unit
    // already below the site still needs Submerge to survive the flood.
    let below = Loc {
        sq: 6,
        region: Underground,
    };
    let dwarf = put(&mut s, "Dwarven Digging Team", 0, below);
    let rats = put(&mut s, "Sewer Rats", 0, below);
    let ally = put(&mut s, "Coral-Reef Kelpie", 0, surface(6));
    let enemy = put(&mut s, "Coral-Reef Kelpie", 1, surface(6));
    assert_eq!(s.terrain_masks().water & (1 << 6), 0);
    cast_spell(&mut s, "Wrath of the Sea");
    assert_ne!(s.terrain_masks().water & (1 << 6), 0);
    assert!(s.unit_index(dwarf).is_none());
    assert_eq!(unit(&s, rats).region, Underwater);
    assert_eq!(unit(&s, enemy).region, Underwater);
    assert_eq!(unit(&s, ally).region, Surface);
}

#[test]
fn the_flood_keeps_protection_separate_from_the_casters_choice_of_one_beast() {
    let mut s = hummocks();
    let ally = put(&mut s, "Coral-Reef Kelpie", 0, surface(6));
    let spared = put(&mut s, "Coral-Reef Kelpie", 1, surface(6));
    let submerged = put(&mut s, "Coral-Reef Kelpie", 1, surface(6));
    cast_spell(&mut s, "The Flood");
    act(&mut s, 0, Action::ChooseUnit { unit_id: spared });
    assert_ne!(s.terrain_masks().water & (1 << 6), 0);
    assert_eq!(unit(&s, submerged).region, Underwater);
    assert_eq!(unit(&s, spared).region, Surface);
    assert_eq!(unit(&s, ally).region, Surface);
}

// §216.10. A site carries its occupants to the new square. The
// subsequent instruction to burrow checks the new position.
#[test]
fn earthquake_carries_everyone_with_the_site_then_checks_protection_at_the_destination() {
    for (permutation, target, depth) in
        [([2, 1, 0, 3], 11, Underground), ([1, 0, 2, 3], 7, Surface)]
    {
        let mut s = hummocks();
        for sq in [7, 11, 12] {
            site(&mut s, sq, 0, "Valley");
        }
        site(&mut s, 6, 0, "Wasteland");
        let ally = put(&mut s, "Sewer Rats", 0, surface(6));
        let enemy = put(&mut s, "Sewer Rats", 1, surface(6));
        cast_spell(&mut s, "Earthquake");
        let order = SlotOrder::new(&permutation).unwrap();
        act(
            &mut s,
            0,
            Action::ChooseSites {
                sites: SiteSelection::Permutation { anchor: 6, order },
            },
        );
        assert_eq!(s.sites[target as usize].unwrap().card, card("Wasteland"));
        assert_eq!(
            (unit(&s, enemy).sq, unit(&s, enemy).region),
            (target, Underground)
        );
        assert_eq!((unit(&s, ally).sq, unit(&s, ally).region), (target, depth));
    }
}

// §45.4 and Thin Ice FAQ. Count protected power first. Then only the
// mount sinks. The site may not carry the protected rider down with it.
#[test]
fn thin_ice_counts_the_protected_passenger_but_cannot_submerge_it_with_its_mount() {
    let mut s = realm();
    site(&mut s, 6, 0, "Thin Ice");
    let mount = put(&mut s, "War Horse", 0, surface(6));
    let rider = put(&mut s, "Coral-Reef Kelpie", 0, surface(6));
    artifact(&mut s, "Key to the City", 0, surface(6), Some(rider));
    let units = 1 << s.unit_index(rider).unwrap();
    act(
        &mut s,
        0,
        Action::PickUpCargo {
            unit_id: mount,
            units,
            artifacts: 0,
        },
    );
    act(&mut s, 0, Action::EndTurn);
    assert!(s.unit_index(mount).is_none());
    assert_eq!(unit(&s, rider).region, Surface);
    assert_eq!(unit(&s, rider).carried_by, None);
    assert_eq!(s.artifacts[0].carried_by, Some(rider));
    assert_eq!(s.artifacts[0].region, Surface);
}

#[test]
fn a_unit_can_submerge_allies_inside_hummocks_protection() {
    let mut s = hummocks();
    site(&mut s, 6, 0, "Pond");
    let dragon = put(&mut s, "Vatn Draconis", 0, surface(6));
    let ally = put(&mut s, "Coral-Reef Kelpie", 0, surface(6));
    act(&mut s, 0, Action::EndTurn);
    let accept = s
        .actions(Player::P0)
        .into_iter()
        .find(|a| matches!(a, Action::ChooseOptional { accept: true, .. }))
        .unwrap();
    act(&mut s, 0, accept);
    for id in [dragon, ally] {
        assert_eq!(unit(&s, id).region, Underwater);
    }
}
