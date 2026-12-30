use super::*;
use sorcery_engine::cards::{CardType, Thresholds};
use sorcery_engine::deck::{
    Copies, DeckEntry, DeckRules, DeckViolation, DeckZone, validate_entries,
};

// Compare the public definitions with the independent input to code generation.
// "0" is distinct from a characteristic a card does not have.
#[test]
fn all_six_types_retain_their_printed_characteristics_and_cast_type() {
    let rows: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../../cards/catalogue.json")).unwrap();
    let mut types = std::collections::BTreeSet::new();
    let mut cards = std::collections::HashSet::new();
    for row in &rows {
        let name = row["name"].as_str().unwrap();
        let id = card(name);
        let def = id.def();
        assert!(cards.insert(id), "duplicate definition {name}");
        assert_eq!(def.name, name);
        assert_eq!(row["type"], format!("{:?}", def.card_type), "{name}");
        types.insert(&row["type"].as_str().unwrap()[..]);
        if !row["rarity"].is_null() {
            assert_eq!(row["rarity"], format!("{:?}", def.rarity), "{name}");
        }
        for (field, actual) in [
            ("cost", def.cost.map(i64::from)),
            ("life", def.life.map(i64::from)),
            ("attack", def.attack.map(i64::from)),
            ("defence", def.defence.map(i64::from)),
        ] {
            assert_eq!(actual, row[field].as_i64(), "{name} {field}");
        }
        let t = def.thresholds;
        for (key, amount) in [
            ("air", t.air),
            ("earth", t.earth),
            ("fire", t.fire),
            ("water", t.water),
        ] {
            assert_eq!(row["thresholds"][key], amount, "{name} {key}");
        }
        let subtypes = row["subtypes"].as_array().unwrap();
        #[cfg(feature = "catalogue")]
        assert_eq!(
            sorcery_engine::cards::catalogue()
                .card(id)
                .unwrap()
                .subtypes,
            *subtypes,
            "{name}"
        );
        if def.card_type == CardType::Aura {
            // Revisit the rules-facing selectors when the first typed aura appears.
            assert!(subtypes.is_empty(), "{name} has an aura subtype");
        }
        if def.card_type == CardType::Artifact {
            assert_eq!(
                def.is_monument,
                subtypes.iter().any(|t| t == "Monument"),
                "{name}"
            );
            let cast = if subtypes.iter().any(|t| t == "Automaton") {
                CardType::Minion
            } else {
                CardType::Artifact
            };
            assert_eq!(def.cast_type(), cast, "{name}");
        }
    }
    assert_eq!(
        types.into_iter().collect::<Vec<_>>(),
        ["Artifact", "Aura", "Avatar", "Magic", "Minion", "Site"]
    );
    assert!(CardId::try_from(cards.len()).is_err());
}

// Atlas, Collection and Avatar. The pile minima, type constraints and combined
// rarity limits are independent. Quantities in other piles must not mask errors.
#[test]
fn registration_enforces_the_atlas_boundary_and_one_avatar_in_both_formats() {
    use DeckZone::*;
    let row = |zone, name, quantity| DeckEntry {
        zone,
        card: card(name),
        quantity,
    };
    for (format, min) in [(GameFormat::Constructed, 30), (GameFormat::Limited, 12)] {
        for count in [0, 1, 2] {
            for atlas in [min - 1, min, min + 1] {
                let mut entries = vec![row(Spellbook, "Grey Wolves", 60)];
                if count > 0 {
                    entries.push(row(Avatar, "Sorcerer", count));
                }
                for i in 0..atlas {
                    let names = [
                        "Valley",
                        "Spire",
                        "Arid Desert",
                        "Stream",
                        "Oasis",
                        "Lighthouse",
                        "Steppe",
                        "Windmill",
                        "Ruins",
                        "Aqueduct",
                    ];
                    entries.push(row(Atlas, names[i % names.len()], 1));
                }
                let errors = validate_entries(format, &entries).err().unwrap_or_default();
                assert_eq!(
                    errors.contains(&DeckViolation::AvatarCount(count)),
                    count != 1,
                    "{errors:?}"
                );
                if count == 1 {
                    assert_eq!(
                        errors.contains(&DeckViolation::TooFew(Atlas, atlas, min)),
                        atlas < min,
                        "{errors:?}"
                    );
                    assert_eq!(errors.is_empty(), atlas >= min, "{errors:?}");
                    entries.push(row(Atlas, "Bosk Troll", 1));
                    let bad = validate_entries(format, &entries).unwrap_err();
                    assert!(bad.contains(&DeckViolation::WrongZone(Atlas, card("Bosk Troll"))));
                }
            }
        }
    }
}

#[test]
fn constructed_counts_collection_copies_and_limited_allows_the_entire_pool() {
    let constructed = DeckRules::constructed(Some(card("Sorcerer")));
    let limited = DeckRules::limited();
    assert_eq!(constructed.collection_max(), Some(10));
    assert_eq!(limited.collection_max(), None);
    for id in (0usize..).map_while(|i| CardId::try_from(i).ok()) {
        use sorcery_engine::cards::Rarity::*;
        let def = id.def();
        if def.is_token || def.card_type != CardType::Site {
            continue;
        }
        let max = match def.rarity {
            Ordinary => 4,
            Exceptional => 3,
            Elite => 2,
            Unique => 1,
        };
        for atlas in 0..=max + 1 {
            for collection in 0..=max + 1 {
                let copies = Copies {
                    atlas,
                    collection,
                    spellbook: 0,
                };
                assert_eq!(
                    constructed.within_limits(id, copies),
                    atlas + collection <= max,
                    "{}",
                    def.name
                );
                assert!(limited.within_limits(id, copies), "{}", def.name);
            }
        }
    }
}

// A dual site supplies both affinities and a single mana. A water site has
// an underwater location instead of an underground one, regardless of owner.
#[test]
fn every_basic_and_dual_site_gives_its_controller_all_affinities() {
    for controller in [0, 1] {
        let mut state = realm(controller);
        state.sites.fill(None);
        for (name, [air, earth, fire, water]) in [
            ("Spire", [1, 0, 0, 0]),
            ("Valley", [0, 1, 0, 0]),
            ("Arid Desert", [0, 0, 1, 0]),
            ("Stream", [0, 0, 0, 1]),
            ("Aqueduct", [0, 1, 0, 1]),
            ("Lighthouse", [1, 0, 0, 1]),
            ("Oasis", [0, 0, 1, 1]),
            ("Ruins", [1, 0, 1, 0]),
            ("Steppe", [0, 1, 1, 0]),
            ("Windmill", [1, 1, 0, 0]),
        ] {
            state.sites[6] = Some(Site::played(card(name), controller, 6));
            assert_eq!(
                state.thresholds_of(controller),
                Thresholds {
                    air,
                    earth,
                    fire,
                    water
                },
                "{name}"
            );
            assert_eq!(state.source_mana(controller), 1);
            assert_eq!(state.source_mana(1 - controller), 0);
            assert_eq!(state.thresholds_of(1 - controller), Thresholds::default());
            assert_eq!(state.site_has_air(6), air > 0, "{name}");
            let terrain = state.terrain_masks();
            assert_eq!(terrain.water, if water > 0 { 1 << 6 } else { 0 });
            assert_eq!(terrain.land, if water == 0 { 1 << 6 } else { 0 });
            assert_eq!(terrain.void, ((1 << 20) - 1) ^ (1 << 6));
        }
    }
}

// Test the subtype selectors used by the rules over the full input, including
// entries with no subtypes and cards in more than one tribe.
#[test]
fn printed_tribes_agree_with_the_catalogue_for_every_minion() {
    use sorcery_engine::{ongoing::units, tribes::*};
    let rows: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../../cards/catalogue.json")).unwrap();
    for row in rows {
        let id = card(row["name"].as_str().unwrap());
        if id.def().cast_type() != CardType::Minion {
            continue;
        }
        let subtypes = row["subtypes"].as_array().unwrap();
        for (name, tribe) in [
            ("Angel", Angel),
            ("Beast", Beast),
            ("Demon", Demon),
            ("Dragon", Dragon),
            ("Faerie", Faerie),
            ("Giant", Giant),
            ("Monster", Monster),
            ("Mortal", Mortal),
            ("Spirit", Spirit),
            ("Undead", Undead),
        ] {
            // The Caravan's list is supplied by a removable ability.
            // The two token definitions omit their Codex subtypes in the feed.
            let expected = match id.def().name {
                "Azuridge Caravan" => false,
                "Frog" => name == "Beast",
                "Skeleton" => name == "Undead",
                _ => subtypes.iter().any(|s| s == name),
            };
            assert_eq!(
                units().matching(tribe).accepts_printed(id),
                expected,
                "{} {name}",
                id.def().name
            );
        }
    }
    let mut state = realm(0);
    let caravan = put(&mut state, "Azuridge Caravan", 0, 6);
    let all = unit(&state, caravan).minion_types();
    assert!(all.count_ones() >= 17);
    unit_mut(&mut state, caravan).silenced = true;
    assert_eq!(unit(&state, caravan).minion_types(), 0);
}

#[test]
fn bruin_is_a_unique_earth_beast_with_four_power() {
    use sorcery_engine::{
        cards::{Elements, Rarity},
        ongoing::units,
        tribes,
    };
    let mut state = realm(0);
    let id = put(&mut state, "Bruin", 0, 6);
    let bear = unit(&state, id);
    assert_eq!(state.unit_attack(bear), 4);
    assert_eq!(bear.card.def().defence, Some(4));
    assert_eq!(bear.card.def().rarity, Rarity::Unique);
    assert_eq!(bear.card.def().elements.0, Elements::EARTH);
    assert!(bear.card.def().is_token && units().matching(tribes::Beast).accepts_printed(bear.card));
}

#[test]
fn cemeteries_are_public_but_only_the_collection_size_is_public() {
    use sorcery_engine::ecs::observation::observe_for_policy;
    for viewer in [0u8, 1] {
        let mut state = realm(viewer);
        for (p, deck) in state.players.iter_mut().enumerate() {
            deck.collection = vec![card(if p == 0 { "Firebolts" } else { "Stream" })];
            deck.cemetery
                .extend([card("Bosk Troll"), card("Valley"), deck.collection[0]]);
        }
        let view = |s: &GameState| observe_for_policy(s, viewer.try_into().unwrap(), &*REGISTRY);
        let before = view(&state);
        assert_eq!(
            before.collection,
            state.players[usize::from(viewer)].collection
        );
        for (n, observed) in before.players.iter().enumerate() {
            assert_eq!(observed.cemetery, state.players[n].cemetery.as_slice());
            assert_eq!(observed.collection_count, 1);
        }
        let other = &mut state.players[usize::from(1 - viewer)];
        other.collection[0] = card("Sorcerer");
        assert_eq!(before, view(&state));
        state.players[usize::from(1 - viewer)]
            .collection
            .push(card("Valley"));
        assert_eq!(
            view(&state).players[usize::from(1 - viewer)].collection_count,
            2
        );
    }
}

// Collection (Casual). The host supplies the player's actual inventory. Even a
// complete catalogue and spare copies fit outside the main piles. Named cards
// must come from that inventory unless the Limited exception applies.
#[test]
fn a_casual_collection_accepts_all_owned_copies_but_never_invents_a_missing_card() {
    use sorcery_engine::generated_cards::CARDS;
    let hounds = card("Hellhounds");
    let pool: Vec<_> = CARDS
        .iter()
        .filter(|d| !d.is_token && CardId(d.id) != hounds)
        .map(|d| match d.name {
            "Treasure Map" => card("Treasure Map [X=A1]"),
            _ => CardId(d.id),
        })
        .collect();
    for seat in [0, 1] {
        for copies in [0, 1, 2, 11, 257] {
            let mut outside = pool.clone();
            outside.extend(std::iter::repeat_n(hounds, copies));
            let deck = DeckSpec {
                avatar: card("Magician"),
                atlas: vec![],
                spellbook: vec![card("Grey Wolves"); 60],
                collection: outside.clone(),
            };
            deck.validate(GameFormat::Casual).unwrap();
            assert!(deck.validate(GameFormat::Constructed).is_err());
            for format in [GameFormat::Casual, GameFormat::Limited] {
                let mut state = realm(seat);
                state.format = format;
                let p = usize::from(seat);
                state.players[p].collection = outside.clone();
                state.players[p].hand.push(card("Release the Hounds"));
                state.players[1 - p].collection = vec![hounds; 2];
                let caster_id = state.players[p].avatar_unit_id;
                play(
                    &mut state,
                    Action::CastMagic {
                        hand_idx: 0,
                        caster_id,
                        target_sq: None,
                        target_unit: None,
                    },
                );
                let limited = format == GameFormat::Limited;
                let supplied = if limited { 2 } else { copies.min(2) };
                assert_eq!(
                    state
                        .units
                        .iter()
                        .filter(|u| u.card == hounds && u.controller == seat)
                        .count(),
                    supplied
                );
                let consumed = if limited { 0 } else { supplied };
                assert_eq!(
                    state.players[p].collection,
                    outside[..outside.len() - consumed]
                );
                assert_eq!(state.players[1 - p].collection, [hounds; 2]);
            }
        }
    }
}

// Codex, Cost. A discarded X spell is off the storyline. The Trebuchet
// reads the card's mana cost directly, regardless of available mana or life.
#[test]
fn a_discarded_x_spell_counts_as_zero_for_payload_trebuchet() {
    use sorcery_engine::effects::conjure_artifact_for;
    use sorcery_engine::engine::LaunchCost;
    for (name, damage) in [
        ("Arc Lightning", 4),
        ("Assorted Animals", 0),
        ("Twist of Fate", 0),
    ] {
        let mut state = realm(0);
        let enemy = state.players[1].avatar_unit_id;
        unit_mut(&mut state, enemy).life = 12;
        let bearer = put(&mut state, "Foot Soldier", 0, 2);
        let helper_id = put(&mut state, "Foot Soldier", 0, 2);
        let victim = put(&mut state, "Sir Perceval", 1, 5);
        conjure_artifact_for(
            &mut state,
            "Payload Trebuchet",
            0,
            2,
            Region::Surface,
            Some(bearer),
        );
        let source_id = state.artifacts.last().unwrap().id;
        state.players[0].hand.push(card(name));
        play(
            &mut state,
            Action::ActivateAbility {
                source_id,
                ability: Activation::LaunchAt {
                    helper_id,
                    sq: 5,
                    cost: LaunchCost::Discard,
                    index: 0,
                },
            },
        );
        assert_eq!(state.players[0].cemetery.as_slice(), [card(name)]);
        assert_eq!(unit(&state, victim).damage, damage, "{name}");
    }
}
