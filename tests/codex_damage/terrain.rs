use super::*;
use proptest::prelude::*;
use sorcery_engine::cards::{CardType, Elements, Keywords, Rarity, Thresholds};
use sorcery_engine::effects::conjure_artifact_for;
use sorcery_engine::state::Aura;

// The printed affinity on each site, independent of its generated CardDef.
const SITES: [(&str, [u8; 4]); 8] = [
    ("Valley", [0, 1, 0, 0]),
    ("Spire", [1, 0, 0, 0]),
    ("Stream", [0, 0, 0, 1]),
    ("Arid Desert", [0, 0, 1, 0]),
    ("Ruins", [1, 0, 1, 0]),
    ("Aqueduct", [0, 1, 0, 1]),
    ("Humble Village", [0, 1, 0, 0]),
    ("Bottomless Pit", [0; 4]),
];

fn thresholds([air, earth, fire, water]: [u8; 4]) -> Thresholds {
    Thresholds {
        air,
        earth,
        fire,
        water,
    }
}

// Codex, Element, Flooded, Land Site and Location. A flood adds a minimum
// of one water affinity. It preserves the other elements and cannot stack.
fn check_sites(map: &[(usize, u8, bool)]) {
    let mut state = realm(0);
    state.sites = [None; 20];
    let mut expected = [[0; 4]; 2];
    let mut water = 0u32;
    for (sq, &(kind, player, flood)) in map.iter().enumerate() {
        let (name, mut affinity) = SITES[kind];
        state.sites[sq] = Some(Site::played(card(name), player, sq as u8));
        if flood {
            state.flood_site(sq as u8, player);
            state.flood_site(sq as u8, 1 - player);
            affinity[3] = 1;
        }
        for (sum, part) in expected[player as usize].iter_mut().zip(affinity) {
            *sum += part;
        }
        if affinity[3] > 0 {
            water |= 1 << sq;
        }
        assert_eq!(state.site_has_air(sq as u8), affinity[0] > 0, "{name}");
    }
    for player in 0..=1 {
        assert_eq!(
            state.thresholds_of(player),
            thresholds(expected[player as usize])
        );
    }
    let terrain = state.terrain_masks();
    let sites = (1 << map.len()) - 1;
    assert_eq!(terrain.water, water);
    assert_eq!(terrain.land, sites ^ water);
    assert_eq!(terrain.void, ((1 << 20) - 1) ^ sites);
    assert_eq!(terrain.land & terrain.water, 0);
    let locations = terrain.void.count_ones() + 2 * (terrain.land | terrain.water).count_ones();
    assert_eq!(locations, 20 + map.len() as u32);
}

#[test]
fn every_land_water_and_mixed_affinity_distinguishes_void_and_stacked_floods() {
    check_sites(&[]);
    for kind in 0..SITES.len() {
        for flood in [false, true] {
            check_sites(&[(kind, 0, flood); 20]);
            check_sites(&[(kind, 1, flood)]);
        }
    }
}

proptest! {
    #[test]
    fn site_affinity_and_water_status_are_independent_of_neighbors_and_controller(
        map in prop::collection::vec((0usize..SITES.len(), 0u8..=1, any::<bool>()), 0..=20),
    ) {
        check_sites(&map);
    }

    // Codex, Mana. Spent mana survives loss and replacement of a source.
    // Only the active seat can collect gains or spend mana.
    #[test]
    fn mana_is_live_income_plus_gains_less_actual_payments(
        active in 0u8..=1,
        changes in prop::collection::vec((0u8..5, 0u8..20), 1..40),
    ) {
        let mut state = realm(active);
        let mut controls = std::array::from_fn::<_, 20, _>(|i| u8::from(i >= 10) == active);
        let mut gains = 0u16;
        let mut paid = 0u16;
        for (op, n) in changes {
            let income = || controls.iter().filter(|&&ours| ours).count() as u16;
            let available = (income() + gains).saturating_sub(paid);
            match op {
                0 => {
                    let amount = n + 1;
                    let enough = available >= u16::from(amount);
                    assert_eq!(state.pay_mana(active, amount), enough);
                    if enough { paid += u16::from(amount); }
                }
                1 => {
                    state.gain_mana(active, n);
                    gains += u16::from(n);
                }
                2 => {
                    state.gain_mana(1 - active, n);
                    assert!(!state.pay_mana(1 - active, n + 1));
                }
                _ => {
                    let sq = n as usize;
                    controls[sq] = !controls[sq];
                    state.sites[sq] = controls[sq].then(|| Site::played(card("Valley"), active, n));
                }
            }
            let live = controls.iter().filter(|&&ours| ours).count() as u16;
            assert_eq!(state.available_mana(active), (live + gains).saturating_sub(paid));
            assert_eq!(state.available_mana(1 - active), 0);
        }
    }
}

// Codex, Elemental Threshold and Affinity. An affinity requirement can be
// checked again for a second spell even though the mana has been spent.
#[test]
fn a_three_fire_spell_checks_each_cast_without_spending_affinity() {
    for player in 0..=1 {
        for fire in 0..=4 {
            let mut state = realm(player);
            for sq in 1..=fire {
                state.sites[sq] = Some(Site::played(card("Arid Desert"), player, sq as u8));
            }
            state.gain_mana(player, 20);
            let at = if player == 0 { 6 } else { 13 };
            state.players[player as usize].hand = vec![card("Ancient Dragon"); 2];
            let cast = Action::CastMinion {
                hand_idx: 0,
                sq: at,
                region: Region::Surface,
            };
            let before = state.thresholds_of(player);
            assert_eq!(before.fire as usize, fire);
            assert_eq!(choices(&state, player).contains(&cast), fire >= 3);
            if fire >= 3 {
                for _ in 0..2 {
                    let mana = state.available_mana(player);
                    act(&mut state, player, cast);
                    assert_eq!(state.available_mana(player), mana - 7);
                    assert_eq!(state.thresholds_of(player), before);
                }
            }
        }
    }
}

#[test]
fn a_nonempty_site_includes_either_level_artifacts_and_overlapping_auras() {
    let mut state = realm(0);
    state.sites[7] = Some(Site::played(card("Pristine Paradise"), 0, 7));
    let before = state.available_mana(0);
    let before_fire = state.thresholds_of(0).fire;
    for item in ["minion", "submerged", "artifact", "aura"] {
        let mut branch = state.clone();
        match item {
            "minion" => {
                minion(&mut branch, "Bosk Troll", 1, 7);
            }
            "submerged" => {
                summon_token_at(&mut branch, "Coral-Reef Kelpie", 1, 7, Region::Underwater)
                    .unwrap();
            }
            "artifact" => {
                conjure_artifact_for(&mut branch, "Bull Whip", 1, 7, Region::Surface, None)
            }
            _ => {
                let id = branch.alloc_id();
                branch.auras.push(Aura {
                    id,
                    card: card("Entangle Terrain"),
                    owner: 1,
                    controller: 1,
                    sq_mask: (1 << 6) | (1 << 7) | (1 << 11) | (1 << 12),
                    entered_turn: 1,
                    entered_at: 1,
                    animation: None,
                    copied_from: None,
                    mesmerism: None,
                    border: None,
                });
            }
        }
        assert_eq!(branch.available_mana(0), before - 1, "{item}");
        assert_eq!(branch.thresholds_of(0).fire, before_fire - 1, "{item}");
    }
}

#[test]
fn affinity_provider_families_distinguish_card_color_from_cast_requirement() {
    for (i, name) in [
        "Castle Servants",
        "Common Cottagers",
        "Blacksmith Family",
        "Fisherman's Family",
    ]
    .into_iter()
    .enumerate()
    {
        let mut state = realm(0);
        state.sites = [None; 20];
        state.sites[7] = Some(Site::played(card("Valley"), 1, 7));
        let id = minion(&mut state, name, 0, 7);
        let mut expected = [0; 4];
        expected[i] = 1;
        assert_eq!(card(name).def().elements.0, 1 << i);
        assert_eq!(card(name).def().thresholds, Thresholds::default());
        assert_eq!(state.thresholds_of(0), thresholds(expected));
        get_mut(&mut state, id).disabled = true;
        assert_eq!(state.thresholds_of(0), Thresholds::default());
    }
    assert_eq!(
        card("Purple Knight").def().elements.0,
        Elements::AIR | Elements::FIRE
    );
    assert_eq!(
        card("Purple Knight").def().thresholds,
        thresholds([1, 0, 1, 0])
    );
}

// Codex, Foot Soldier Token and Frog Token. Use independent examples of
// Mortal and Beast instead of depending on the compiler's type bit positions.
#[test]
fn ordinary_soldier_and_frog_tokens_retain_their_printed_characteristics() {
    let mut state = realm(0);
    for (name, kind, power, element, swims) in [
        (
            "Foot Soldier",
            "Common Cottagers",
            1,
            Elements::EARTH,
            false,
        ),
        ("Frog", "Giant Shark", 0, Elements::WATER, true),
    ] {
        let printed = card(name).def();
        assert_eq!(printed.card_type, CardType::Minion);
        assert!(printed.is_token);
        assert_eq!(printed.rarity, Rarity::Ordinary);
        assert_eq!(printed.elements.0, element);
        assert_eq!(
            (printed.attack, printed.defence),
            (Some(power), Some(power))
        );
        let id = minion(&mut state, name, 0, 7);
        let example = minion(&mut state, kind, 1, 8);
        let token = get(&state, id);
        assert_eq!(token.minion_types(), get(&state, example).minion_types());
        assert_eq!(state.unit_keywords(token).has(Keywords::SUBMERGE), swims);
    }
}

#[test]
fn evil_follows_undead_demon_and_monster_types_even_when_silenced() {
    for (name, evil) in [
        ("Skeleton", true),
        ("Abaddon Succubus", true),
        ("Barging Barghest", true),
        ("Bosk Troll", false),
        ("Foot Soldier", false),
        ("Frog", false),
    ] {
        let mut state = realm(0);
        let id = minion(&mut state, name, 0, 7);
        for silenced in [false, true] {
            get_mut(&mut state, id).silenced = silenced;
            for player in 0..=1 {
                assert_eq!(
                    state.treats_as_evil(get(&state, id), player),
                    evil,
                    "{name}"
                );
            }
        }
    }
}

// Codex, Mana. The spell is paid for before its targets change control.
#[test]
fn swapping_a_core_into_play_updates_income_after_the_three_mana_payment() {
    use sorcery_engine::engine::{CastSource, CastTarget, SwapTarget};
    for player in 0..=1 {
        let mut state = realm(player);
        for sq in 0..20 {
            state.sites[sq] = Some(Site::played(
                card("Stream"),
                if sq < 4 { player } else { 1 - player },
                sq as u8,
            ));
        }
        let first = minion(&mut state, "Foot Soldier", player, 7);
        let second = minion(&mut state, "Foot Soldier", 1 - player, 7);
        conjure_artifact_for(
            &mut state,
            "Bull Whip",
            player,
            7,
            Region::Surface,
            Some(first),
        );
        conjure_artifact_for(
            &mut state,
            "Amethyst Core",
            1 - player,
            7,
            Region::Surface,
            Some(second),
        );
        state.players[player as usize].hand.push(card("Swap"));
        let cast = Action::CastSpell {
            source: CastSource::Hand(0),
            caster_id: state.players[player as usize].avatar_unit_id,
            target: CastTarget::Swap {
                first: SwapTarget::Artifact(state.artifacts[0].id),
                second: SwapTarget::Artifact(state.artifacts[1].id),
            },
        };
        assert_eq!(state.available_mana(player), 4);
        act(&mut state, player, cast);
        assert_eq!(state.artifacts[1].carried_by, Some(first));
        assert_eq!(state.available_mana(player), 2);
        assert!(state.pay_mana(player, 2));
        assert!(!state.pay_mana(player, 1));
    }
}

// Codex, Forward. A change of control reverses the Phalanx's direction,
// while ownership remains unchanged.
#[test]
fn forward_follows_the_phalanxs_current_controller() {
    for player in 0..=1 {
        let mut state = realm(player);
        for sq in 0..20 {
            state.sites[sq] = Some(Site::played(card("Arid Desert"), player, sq as u8));
        }
        let previous = 1 - player;
        let phalanx = minion(&mut state, "Dalcean Phalanx", previous, 7);
        state.players[player as usize].hand.push(card("Betrayal"));
        let cast = choices(&state, player)
            .into_iter()
            .find(|a| {
                matches!(a,
                    Action::CastMagic { target_unit: Some(target), .. } if *target == phalanx
                )
            })
            .unwrap();
        act(&mut state, player, cast);
        let mover = get(&state, phalanx);
        assert_eq!((mover.owner, mover.controller), (previous, player));
        let offered: Vec<_> = choices(&state, player)
            .into_iter()
            .filter_map(|a| match a {
                Action::MoveUnit { unit_id, dest } if unit_id == phalanx && dest.sq != 7 => {
                    Some(dest)
                }
                _ => None,
            })
            .collect();
        assert_eq!(offered, [surface(if player == 0 { 12 } else { 2 })]);
        act(&mut state, player, Action::EndTurn);
        assert_eq!(get(&state, phalanx).controller, previous);
    }
}

// East and West. Walk out from the center in each row and compare the sets
// of Treasure Map marks and legal Forsaken casts to the map coordinates.
#[test]
fn the_first_players_east_and_west_are_disjoint_and_end_on_the_outer_columns() {
    use sorcery_engine::grid::CardinalDirection::{East, West};
    let mut outer = vec![];
    for row in 0..4 {
        let center = row * 5 + 2;
        assert!(card_by_name(&format!("Treasure Map [X=C{}]", row + 1)).is_none());
        for (direction, labels) in [(West, ['B', 'A']), (East, ['D', 'E'])] {
            let mut sq = center;
            for col in labels {
                sq = direction.adjacent(sq, false).unwrap();
                let map = card(&format!("Treasure Map [X={col}{}]", row + 1));
                assert_eq!(map.marked_square(), Some(sq));
            }
            assert!(direction.adjacent(sq, false).is_none());
            outer.push(sq);
        }
    }
    assert_eq!(outer, [0, 4, 5, 9, 10, 14, 15, 19]);
    for player in 0..=1 {
        let mut state = realm(player);
        state.first_player = 0;
        for sq in 0..20u8 {
            state.sites[sq as usize] = Some(Site::played(card("Spire"), player, sq));
        }
        state.players[player as usize].hand.push(card("Forsaken"));
        let legal = choices(&state, player);
        for sq in 0..20 {
            let cast = Action::CastMinion {
                hand_idx: 0,
                sq,
                region: Region::Surface,
            };
            assert_eq!(legal.contains(&cast), outer.contains(&sq), "{player} {sq}");
        }
    }
}

// Disabled removes all abilities and affinity. Silenced removes the printed
// Flooded ability but keeps external grants as specified in Silenced 4.
#[test]
fn only_disability_removes_both_external_floods_and_printed_water_affinity() {
    for (name, printed, granted_by_text) in [
        ("Valley", false, false),
        ("Mismanaged Mortuary", false, true),
        ("Aqueduct", true, false),
    ] {
        for flooded in [false, true] {
            for silenced in [false, true] {
                for disabled in [false, true] {
                    let mut state = realm(0);
                    state.sites[7] = Some(Site::played(card(name), 0, 7));
                    if flooded {
                        state.flood_site(7, 1);
                    }
                    state.sites[7].as_mut().unwrap().silenced = silenced;
                    if disabled {
                        conjure_artifact_for(
                            &mut state,
                            "Blightstone",
                            1,
                            7,
                            Region::Surface,
                            None,
                        );
                    }
                    let water = !disabled && (printed || flooded || (granted_by_text && !silenced));
                    let case = (name, flooded, silenced, disabled);
                    assert_eq!(state.thresholds_of(0).water, u8::from(water), "{case:?}");
                    let masks = state.terrain_masks();
                    assert_eq!(masks.water & (1 << 7) != 0, water, "{case:?}");
                    assert_eq!(masks.land & (1 << 7) != 0, !water, "{case:?}");
                }
            }
        }
    }
}

// §130 quantifies over all occupied locations. A granted instance is
// tested to exercise a multi-square unit alongside a printed Sand Worm.
#[test]
fn landbound_uses_the_last_occupied_land_and_persists_through_disable() {
    for mask in 0..=15 {
        let mut s = realm(0);
        let giant = minion(&mut s, "Mountain Giant", 0, 6);
        let worm = minion(&mut s, "Sand Worm", 1, 6);
        get_mut(&mut s, giant).extra_keywords.0 |= Keywords::LANDBOUND;
        for (index, sq) in [6, 7, 11, 12].into_iter().enumerate() {
            if mask & (1 << index) == 0 {
                s.flood_site(sq, 0);
            }
        }
        for _ in 0..3 {
            settle(&mut s);
            assert_eq!(get(&s, giant).is_disabled(), mask == 0, "mask {mask}");
            assert_eq!(get(&s, worm).is_disabled(), mask & 1 == 0, "mask {mask}");
        }
        s.sites[6].as_mut().unwrap().flooded_at = None;
        settle(&mut s);
        assert!(!get(&s, giant).is_disabled());
        assert!(!get(&s, worm).is_disabled());
    }
}

// §§123–124. After the ally crosses a region boundary, "its location"
// is its current level and "its site" spans both levels.
#[test]
fn its_location_and_its_site_follow_the_ally_after_a_burrowing_step() {
    for below in [false, true] {
        let mut s = realm(0);
        for (i, name) in ["Wasteland", "Wasteland", "Spire", "Spire"]
            .iter()
            .enumerate()
        {
            s.sites[i] = Some(Site::played(card(name), 0, i as u8));
        }
        let (from, to) = if below {
            (Region::Surface, Region::Underground)
        } else {
            (Region::Underground, Region::Surface)
        };
        let ally = summon_token_at(&mut s, "Cave Trolls", 0, 7, from).unwrap();
        get_mut(&mut s, ally).entered_turn = 1;
        // Let the ally cast either spell itself, even while underground.
        get_mut(&mut s, ally).extra_keywords.0 |= Keywords::SPELLCASTER;
        let old = summon_token_at(&mut s, "Cave Trolls", 1, 7, from).unwrap();
        let new = summon_token_at(&mut s, "Cave Trolls", 1, 7, to).unwrap();
        let other = minion(&mut s, "Bosk Troll", 1, 8);
        for id in [old, new, other] {
            get_mut(&mut s, id).power_mod = 12;
            get_mut(&mut s, id).tapped = true;
        }
        act(
            &mut s,
            0,
            Action::MoveUnit {
                unit_id: ally,
                dest: Loc { sq: 7, region: to },
            },
        );
        act(
            &mut s,
            0,
            Action::ChooseMoveAttack {
                attacker_id: ally,
                target: None,
            },
        );
        for spell in ["Spin Attack", "Raze"] {
            let mut branch = s.clone();
            for (sq, region) in [(7, from), (7, to), (8, from), (8, to)] {
                conjure_artifact_for(&mut branch, "Amethyst Core", 0, sq, region, None);
            }
            branch.players[0].hand.push(card(spell));
            branch.gain_mana(0, 6);
            let cast = Action::CastMagic {
                caster_id: ally,
                hand_idx: 0,
                target_sq: Some(7),
                target_unit: Some(ally),
            };
            act(&mut branch, 0, cast);
            if spell == "Spin Attack" {
                assert_eq!(
                    get(&branch, new).damage,
                    branch.unit_attack(get(&branch, ally))
                );
                assert!(get(&branch, new).damage > 0);
                assert_eq!(get(&branch, old).damage, 0);
                assert_eq!(get(&branch, other).damage, 0);
            } else {
                // Raze FAQ explicitly destroys artifacts both above and below.
                assert!(branch.sites[7].unwrap().is_rubble);
                assert!(!branch.sites[8].unwrap().is_rubble);
                assert_eq!(branch.artifacts.iter().filter(|a| a.sq == 7).count(), 0);
                assert_eq!(branch.artifacts.iter().filter(|a| a.sq == 8).count(), 2);
            }
        }
    }
}
