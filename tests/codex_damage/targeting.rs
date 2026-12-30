//! Targeting uses the source of the effect, including its rarity. Effects
//! which simply choose a unit do not target it or spend its Ward.
use super::*;
use sorcery_engine::effects::conjure_artifact_for;
use sorcery_engine::engine::{CastTarget, DisplaceTarget, SwapTarget};

fn spell_board(name: &str, water: bool) -> GameState {
    let mut s = realm(0);
    for (sq, site) in ["Spire", "Spire", "Wasteland", "Wasteland", "Pond", "Pond"]
        .into_iter()
        .enumerate()
    {
        s.sites[sq] = Some(Site::played(card(site), 0, sq as u8));
    }
    if water {
        s.sites[7] = Some(Site::played(card("Pond"), 0, 7));
    }
    let caster = s.players[0].avatar_unit_id;
    get_mut(&mut s, caster).sq = 6;
    s.players[0].hand.push(card(name));
    s.gain_mana(0, 10);
    s
}

fn target(s: &GameState, victim: u16) -> Option<Action> {
    let caster = s.players[0].avatar_unit_id;
    choices(s, 0).into_iter().find(|a| match *a {
        Action::CastMagic {
            caster_id,
            target_unit: Some(id),
            ..
        } => caster_id == caster && id == victim,
        Action::CastSpell {
            caster_id,
            target: CastTarget::Displace(DisplaceTarget::Minion { unit_id, .. }),
            ..
        } => caster_id == caster && unit_id == victim,
        Action::CastSpell {
            caster_id,
            target: CastTarget::Swap { first, second },
            ..
        } => caster_id == caster
            && [first, second].iter().any(
                |other| matches!(other, SwapTarget::Minion { unit_id, .. } if *unit_id == victim),
            ),
        _ => false,
    })
}

#[test]
fn ordinary_magic_cannot_target_the_earl_or_a_bearer_protected_from_magic() {
    let mut missing = vec![];
    for name in [
        "Arc Lightning",
        "Buried Alive",
        "Bury",
        "Displace",
        "Drown",
        "Duel",
        "Fire Harpoons!",
        "Freeze",
        "Grievous Insult",
        "Lash",
        "Sleep",
        "Smite",
        "Trial by Fire",
        "Trial by Water",
        "Zap!",
    ] {
        let water = matches!(name, "Drown" | "Fire Harpoons!" | "Trial by Water");
        let mut s = spell_board(name, water);
        let earl = minion(&mut s, "Earl of the Ivory Towers", 1, 7);
        get_mut(&mut s, earl).silenced = true;
        get_mut(&mut s, earl).ward = true;
        let cast = target(&s, earl).unwrap_or_else(|| panic!("{name} needs a legal control"));
        for amulet in [false, true] {
            let mut branch = s.clone();
            if amulet {
                conjure_artifact_for(
                    &mut branch,
                    "Amulet of Niniane",
                    1,
                    7,
                    Region::Surface,
                    Some(earl),
                );
            } else {
                get_mut(&mut branch, earl).silenced = false;
            }
            let mana = branch.available_mana(0);
            let offered = target(&branch, earl).is_some();
            let accepted =
                apply_action_with::<false, _>(&mut branch, 0, cast, &*CARDS, &mut vec![]).is_ok();
            if offered || accepted {
                missing.push((name, amulet, offered, accepted));
                continue;
            }
            assert_eq!(branch.available_mana(0), mana);
            assert_eq!(branch.players[0].hand, [card(name)]);
            assert!(get(&branch, earl).ward);
        }
    }
    assert!(
        missing.is_empty(),
        "spell, Amulet, offered, accepted = {missing:?}"
    );
}

#[test]
fn degradation_chooses_a_mortal_while_pollimorph_targets_it() {
    for protected in [false, true] {
        for name in ["Degradation", "Pollimorph"] {
            let mut s = spell_board(name, false);
            let victim = minion(&mut s, "Field Laborers", 1, 7);
            get_mut(&mut s, victim).ward = true;
            if protected {
                conjure_artifact_for(
                    &mut s,
                    "Amulet of Niniane",
                    1,
                    7,
                    Region::Surface,
                    Some(victim),
                );
            }
            let action = target(&s, victim);
            if name == "Pollimorph" && protected {
                assert!(action.is_none());
                continue;
            }
            act(&mut s, 0, action.expect(name));
            let after = get(&s, victim);
            if name == "Degradation" {
                assert_eq!(after.card, card("Foot Soldier"));
                assert!(after.ward, "a non-targeting transformation leaves the mark");
            } else {
                assert_eq!(after.card, card("Field Laborers"));
                assert!(!after.ward);
            }
        }
    }
}

// Codex, Target. A mandatory target must be in the caster's region.
#[test]
fn distant_targets_still_need_a_shared_region_and_cannot_be_omitted() {
    for name in [
        "Satanic Panic",
        "Fatality",
        "Chaos Twister",
        "Cast into Exile",
    ] {
        let mut s = spell_board(name, false);
        s.sites[16] = Some(Site::played(card("Pond"), 0, 16));
        let id = minion(&mut s, "Tide Naiads", 1, 16);
        get_mut(&mut s, id).damage = 1;
        let control = target(&s, id).expect(name);
        get_mut(&mut s, id).region = Region::Underwater;
        let missing = Action::CastMagic {
            caster_id: s.players[0].avatar_unit_id,
            hand_idx: 0,
            target_sq: None,
            target_unit: None,
        };
        for action in [control, missing] {
            assert!(!choices(&s, 0).contains(&action), "{name} {action:?}");
            assert!(
                apply_action_with::<false, _>(&mut s, 0, action, &*CARDS, &mut vec![]).is_err()
            );
            assert_eq!(s.players[0].hand, [card(name)]);
        }
    }
}

#[test]
fn enemy_targeting_restrictions_on_a_beast_do_not_hide_its_equipment() {
    for name in ["Swap", "Displace", "Zap!"] {
        let mut s = spell_board(name, false);
        let beast = minion(&mut s, "Brown Bears", 1, 7);
        minion(&mut s, "Foot Soldier", 0, 8);
        let cast = target(&s, beast).expect(name);
        s.sites[7] = Some(Site::played(card("Varmint Warrens"), 1, 7));
        assert!(target(&s, beast).is_none(), "{name}");
        assert!(apply_action_with::<false, _>(&mut s, 0, cast, &*CARDS, &mut vec![]).is_err());
    }
    for name in ["Displace", "Shatter", "Bury"] {
        let mut s = spell_board(name, false);
        s.sites[7] = Some(Site::played(card("Varmint Warrens"), 1, 7));
        let beast = minion(&mut s, "Brown Bears", 1, 7);
        conjure_artifact_for(
            &mut s,
            "Sword and Shield",
            1,
            7,
            Region::Surface,
            Some(beast),
        );
        let item = s.artifacts[0].id;
        let available = |s: &GameState| {
            choices(s, 0).iter().any(|a| matches!(a,
            Action::CastMagic { target_unit: Some(id), .. }
            | Action::CastSpell { target: CastTarget::Displace(DisplaceTarget::Artifact(id)), .. }
                if *id == item
        ))
        };
        assert!(available(&s), "{name}");
        get_mut(&mut s, beast).stealth = true;
        assert!(!available(&s), "{name}");
    }
}

#[test]
fn a_hidden_enemy_can_be_chosen_for_bless() {
    let mut s = spell_board("Bless", false);
    let id = minion(&mut s, "Brown Bears", 1, 7);
    get_mut(&mut s, id).stealth = true;
    let cast = target(&s, id).expect("Bless simply wards a nearby minion");
    act(&mut s, 0, cast);
    assert!(get(&s, id).ward && get(&s, id).stealth);
}

#[test]
fn satanic_panic_checks_full_protection_for_the_tribe_and_ward_for_the_target() {
    let mut s = spell_board("Satanic Panic", false);
    let protected = minion(&mut s, "Pith Imp", 0, 7);
    s.sites[1] = None;
    s.players[0].hand.push(card("Humming Hummocks"));
    act(&mut s, 0, Action::AvatarPlaySite { hand_idx: 1, sq: 1 });
    let ordinary = minion(&mut s, "Pith Imp", 1, 7);
    conjure_artifact_for(
        &mut s,
        "Amulet of Niniane",
        1,
        7,
        Region::Surface,
        Some(ordinary),
    );
    let other = minion(&mut s, "Bosk Troll", 1, 8);
    get_mut(&mut s, other).ward = true;
    let cast = target(&s, other).expect("target the non-Demon");
    act(&mut s, 0, cast);
    assert!(
        s.unit_index(protected).is_some(),
        "Hummocks blocks destruction"
    );
    assert!(
        s.unit_index(ordinary).is_none(),
        "Amulet only prevents targeting or damage"
    );
    assert!(!get(&s, other).ward);
}
