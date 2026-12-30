//! Codex, Replace, Replacement Effect, Rubble and Sacrifice.
use sorcery_engine::session::Player;
use super::*;
use sorcery_engine::cards::{CardType, Rarity};
use sorcery_engine::effects::{deal_damage_to_unit_id, grant_ward, kill_minion, sacrifice_minion};
use sorcery_engine::engine::SiteTarget;

#[test]
fn terraform_replaces_only_the_sites_with_an_available_replacement() {
    for available in 0..=4 {
        let mut s = realm();
        for sq in 0..20 {
            site(&mut s, sq, 0, "Valley");
        }
        s.players[0].atlas.clear();
        for _ in 0..available {
            s.players[0].atlas.push(card("Spire"));
        }
        let residents = [2, 7, 12, 17].map(|sq| (sq, put(&mut s, "Foot Soldier", 0, surface(sq))));
        cast_spell(&mut s, "Terraform");
        assert!(s.players[0].atlas.is_empty());
        assert_eq!(
            s.players[0].banished.as_slice(),
            vec![card("Valley"); available]
        );
        for (i, (sq, id)) in residents.into_iter().enumerate() {
            let expected = if i < available { "Spire" } else { "Valley" };
            assert_eq!(s.sites[usize::from(sq)].unwrap().card, card(expected));
            let soldier = unit(&s, id);
            assert_eq!(
                (soldier.sq, soldier.region),
                (sq, Surface),
                "no intermediate void"
            );
        }
    }
}

#[test]
fn aegis_replaces_death_before_deathrite_but_cannot_replace_sacrifice() {
    for sacrificed in [false, true] {
        let mut s = realm();
        let tom = put(&mut s, "Sir Tom Thumb", 0, surface(7));
        artifact(&mut s, "Gilded Aegis", 0, surface(7), Some(tom));
        if sacrificed {
            sacrifice_minion(&mut s, tom);
        } else {
            deal_damage_to_unit_id(&mut s, tom, 1);
        }
        settle(&mut s);
        assert!(!s.has_pending_response());
        assert_eq!(
            s.players[0].hand.contains(&card("Sir Tom Thumb")),
            sacrificed,
            "Deathrite"
        );
        assert_eq!(
            s.players[0].banished.contains(&card("Gilded Aegis")),
            !sacrificed
        );
        if sacrificed {
            assert!(s.unit_index(tom).is_none());
            assert_eq!(s.artifacts[0].carried_by, None);
        } else {
            assert_eq!(unit(&s, tom).damage, 0);
            assert!(s.artifacts.is_empty());
        }
    }
}

#[test]
fn sacrifice_bypasses_the_doom_of_dilmuns_indestructibility() {
    let mut s = realm();
    let doom = put(&mut s, "The Doom of Dilmun", 0, surface(7));
    kill_minion(&mut s, doom);
    settle(&mut s);
    assert!(s.unit_index(doom).is_some());
    sacrifice_minion(&mut s, doom);
    settle(&mut s);
    assert!(s.unit_index(doom).is_none());
    assert!(s.players[0].cemetery.contains(&card("The Doom of Dilmun")));
}

#[test]
fn moon_clan_werewolf_sacrifices_the_wizard_despite_iseult_and_ward() {
    for warded in [false, true] {
        let mut s = realm();
        put(&mut s, "Lady Iseult", 0, surface(6));
        let wizard = put(&mut s, "Apprentice Wizard", 0, surface(7));
        if warded {
            grant_ward(&mut s, wizard);
        }
        s.players[0].hand.push(card("Moon Clan Werewolf"));
        let sacrifice = s
            .actions(Player::P0)
            .into_iter()
            .find(|a| {
                matches!(a,
            Action::ActivateAbility {source_id,..} if *source_id==wizard)
            })
            .expect("sacrifice option");
        act(&mut s, 0, sacrifice);
        assert!(s.players[0].hand.is_empty());
        assert!(s.unit_index(wizard).is_none());
        assert_eq!(
            s.players[0].cemetery.as_slice(),
            [card("Apprentice Wizard")]
        );
        assert!(s.units.iter().any(|u| u.card == card("Moon Clan Werewolf")
            && u.controller == 0
            && u.sq == 7
            && u.region == Surface));
    }
}

fn sinkhole() -> GameState {
    let mut s = realm();
    site(&mut s, 6, 0, "Sinkhole");
    site(&mut s, 7, 1, "Valley");
    act(
        &mut s,
        0,
        Action::ActivateSite {
            sq: 6,
            target: SiteTarget::Site(7),
        },
    );
    s
}

#[test]
fn both_destroyed_sites_leave_uncontrolled_ordinary_land_tokens_with_no_income() {
    let s = sinkhole();
    let mut empty = s.clone();
    for sq in [6, 7] {
        let site = s.sites[sq].unwrap();
        assert!(site.is_rubble && site.card.def().is_token);
        assert_eq!(site.card, card("Rubble"));
        assert_eq!(site.card.def().card_type, CardType::Site);
        assert!(site.has_rarity(Rarity::Ordinary));
        assert_eq!(site.card.def().elements.0, 0);
        assert_ne!(s.terrain_masks().land & (1 << sq), 0);
        empty.sites[sq] = None;
    }
    for p in 0..=1 {
        assert_eq!(s.site_owner_mask(p), empty.site_owner_mask(p));
        assert_eq!(s.source_mana(p), empty.source_mana(p));
        assert_eq!(s.thresholds_of(p), empty.thresholds_of(p));
    }
}

fn place(sq: u8) -> Action {
    Action::AvatarPlaySite { hand_idx: 0, sq }
}

#[test]
fn ordinary_placement_treats_rubble_like_void_with_or_without_adjacency() {
    for adjacent in [false, true] {
        let mut s = sinkhole();
        if !adjacent {
            for sq in 0..20 {
                if ![6, 7].contains(&sq) {
                    site(&mut s, sq, 1, "Valley");
                }
            }
            let avatar = s.players[0].avatar_unit_id;
            unit_mut(&mut s, avatar).sq = 19;
            site(&mut s, 19, 0, "Valley");
        }
        s.players[0].hand.push(card("Valley"));
        let mut empty = s.clone();
        for sq in [6, 7] {
            empty.sites[sq] = None;
        }
        for sq in [6, 7] {
            assert_eq!(empty.actions(Player::P0).contains(&place(sq)), adjacent);
            assert_eq!(s.actions(Player::P0).contains(&place(sq)), adjacent);
            if adjacent {
                let mut branch = s.clone();
                act(&mut branch, 0, place(sq));
                assert_eq!(branch.sites[usize::from(sq)].unwrap().card, card("Valley"));
                assert_ne!(branch.site_owner_mask(0) & (1 << sq), 0);
            }
        }
    }
}

// Consecrate and Desecrate FAQs. A transformed Rubble still has no
// controller, but it is no longer a Rubble token that can be built over.
#[test]
fn consecrate_and_desecrate_preserve_the_absence_of_a_rubble_controller() {
    for (spell, target, form) in [
        ("Consecrate", "Foot Soldier", "Consecrated Ground"),
        ("Desecrate", "Skeleton", "Desecrated Ground"),
    ] {
        for sq in [6, 7] {
            let mut s = sinkhole();
            let occupant = put(&mut s, target, 0, surface(sq));
            s.players[0].collection.push(card(form));
            let before = s
                .players
                .each_ref()
                .map(|p| unit(&s, p.avatar_unit_id).life);
            cast_on(&mut s, spell, occupant);
            act(
                &mut s,
                0,
                Action::ChooseCard {
                    card: Some(card(form)),
                },
            );
            let transformed = s.sites[usize::from(sq)].unwrap();
            assert_eq!(transformed.card, card(form));
            assert_eq!(transformed.ward, spell == "Consecrate");
            for p in 0..=1 {
                assert_eq!(s.site_owner_mask(p) & (1 << sq), 0);
                assert!(!s.players[usize::from(p)].banished.contains(&card("Rubble")));
            }
            assert_eq!(
                before,
                s.players
                    .each_ref()
                    .map(|p| unit(&s, p.avatar_unit_id).life)
            );
            s.players[0].hand = vec![card("Valley")];
            assert!(!s.actions(Player::P0).contains(&place(sq)));
        }
    }
}

// Sacrifice still awards kill credit under the Magic spell priority. Equip
// the Crown after resolution so Powerwish's own power bonus is in the base.
#[test]
fn powerwish_awards_kill_credit_for_a_sacrifice_to_its_caster() {
    for controller in 0..=1 {
        let mut s = realm();
        let caster = s.players[0].avatar_unit_id;
        let id = put(&mut s, "Foot Soldier", controller, surface(7));
        grant_ward(&mut s, id);
        cast_spell(&mut s, "Powerwish");
        assert!(s.unit_index(id).is_none());
        let before = s.unit_attack(unit(&s, caster));
        artifact(&mut s, "Crown of the Victor", 0, surface(2), Some(caster));
        assert_eq!(
            s.unit_attack(unit(&s, caster)),
            before + 3,
            "sacrificed player {controller}'s minion"
        );
    }
}
