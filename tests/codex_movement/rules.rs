use sorcery_engine::session::Player;
use super::*;
use sorcery_engine::cards::{CardType, Rarity};
use sorcery_engine::deck::{Copies, DeckRules};
use sorcery_engine::engine::Activation;
use sorcery_engine::generated_cards::CARDS;
use sorcery_engine::grid::Region::{Underground, Underwater, Void};

/// Select one deterministic seed from each sixtieth of the random input.
/// Sixty is divisible by both the number of Lightning Bolt targets and 20.
/// This avoids probabilistic tolerances or relying on the frequency of the
/// first few outputs of a particular generator.
fn representative_rolls() -> [u32; 60] {
    let mut s = realm();
    let mut seeds = [None; 60];
    for seed in 0..10_000 {
        s.seed = seed;
        let proportion = f64::from(s.next_rand()) / (f64::from(u32::MAX) + 1.0);
        seeds[(proportion * 60.0) as usize].get_or_insert(seed);
        if seeds.iter().all(Option::is_some) {
            break;
        }
    }
    seeds.map(Option::unwrap)
}

#[test]
fn lightning_bolt_weights_three_occupants_equally() {
    let mut s = realm();
    let caster_id = s.players[0].avatar_unit_id;
    s.players[0].hand.push(card("Lightning Bolt"));
    let victims = [0, 1, 1].map(|p| put(&mut s, "Ten-tonne Slug", p, surface(7)));
    site(&mut s, 7, 0, "Valley");
    let below = put(
        &mut s,
        "Cave Trolls",
        1,
        Loc {
            sq: 7,
            region: Underground,
        },
    );
    let mut counts = [0; 3];
    for seed in representative_rolls() {
        let mut after = s.clone();
        after.seed = seed;
        act(
            &mut after,
            0,
            Action::CastMagic {
                hand_idx: 0,
                caster_id,
                target_sq: Some(7),
                target_unit: None,
            },
        );
        let damage = victims.map(|id| unit(&after, id).damage);
        assert_eq!(damage.iter().sum::<i16>(), 3);
        assert_eq!(unit(&after, below).damage, 0);
        let selected = damage.iter().position(|&amount| amount == 3).unwrap();
        counts[selected] += 1;
    }
    assert_eq!(counts, [20; 3]);
}

#[test]
fn salmon_of_knowledge_rewards_seven_of_twenty_die_faces() {
    let mut s = realm();
    let avatar = s.players[0].avatar_unit_id;
    site(&mut s, 2, 0, "Pond");
    let salmon = put(
        &mut s,
        "Salmon of Knowledge",
        0,
        Loc {
            sq: 2,
            region: Underwater,
        },
    );
    let mut catches = 0;
    for seed in representative_rolls() {
        let mut after = s.clone();
        after.seed = seed;
        act(
            &mut after,
            0,
            Action::ActivateAbility {
                source_id: avatar,
                ability: Activation::TapForRoll { grantor_id: salmon },
            },
        );
        let caught = after.unit_index(salmon).is_none();
        catches += u8::from(caught);
        assert_eq!(after.players[0].hand.len(), if caught { 3 } else { 0 });
        assert!(unit(&after, avatar).tapped);
    }
    assert_eq!(catches, 3 * 7);
}

// Codex, Rarity. Use the normal constructed format, including the two
// explicit spellbook exceptions. Split every quantity between piles.
#[test]
fn every_printed_rarity_obeys_its_copy_limit_across_registered_zones() {
    let rules = DeckRules::constructed(Some(card("Sorcerer")));
    for def in CARDS
        .iter()
        .filter(|c| !c.is_token && c.card_type != CardType::Avatar)
    {
        let card = CardId(def.id);
        let limit = match def.rarity {
            Rarity::Ordinary => 4,
            Rarity::Exceptional => 3,
            Rarity::Elite => 2,
            Rarity::Unique => 1,
        };
        let unlimited = matches!(def.name, "Grey Wolves" | "Relentless Crowd");
        for total in 0..=limit + 1 {
            for collection in 0..=total {
                let main = total - collection;
                let counts = if def.card_type == CardType::Site {
                    Copies {
                        atlas: main,
                        collection,
                        ..Copies::default()
                    }
                } else {
                    Copies {
                        spellbook: main,
                        collection,
                        ..Copies::default()
                    }
                };
                let allowed = if unlimited {
                    collection <= limit
                } else {
                    total <= limit
                };
                assert_eq!(
                    rules.within_limits(card, counts),
                    allowed,
                    "{} {counts:?}",
                    def.name
                );
            }
        }
    }
}

#[test]
fn an_avatar_does_not_count_as_unique_for_kings_council() {
    for avatar_name in ["Sorcerer", "Witch", "Dragonlord", "Magician", "Pathfinder"] {
        let mut s = realm();
        let avatar = s.players[0].avatar_unit_id;
        unit_mut(&mut s, avatar).card = card(avatar_name);
        put(&mut s, "Caelestis", 0, surface(6));
        cast_spell(&mut s, "King's Council");
        let choices: Vec<_> = s
            .actions(Player::P0)
            .iter()
            .filter_map(|action| match action {
                Action::DeclareDrawSplit { sites } => Some(*sites),
                _ => None,
            })
            .collect();
        // Magician has no atlas. Every avatar still gets exactly one spell.
        let splits: &[u8] = if avatar_name == "Magician" { &[0] } else { &[0, 1] };
        assert_eq!(choices, splits, "only Caelestis is Unique, avatar {avatar_name}");
        act(&mut s, 0, Action::DeclareDrawSplit { sites: 0 });
        act(&mut s, 0, Action::DrawChoice { deck: sorcery_engine::engine::DeckChoice::Spellbook });
        assert_eq!(s.players[0].hand.len(), 1);
        assert!(!s.has_pending_response());
    }
}

// Codex, Royalty. Check the spelling from the name rather than the generated
// classification. Include near misses such as Kingswood Poachers and Vikings.
#[test]
fn the_bailiff_recognizes_royalty_by_whole_words_in_a_minions_name() {
    for def in CARDS.iter().filter(|c| c.card_type == CardType::Minion) {
        let name = def.name.to_lowercase();
        if !["king", "queen", "prince"]
            .iter()
            .any(|token| name.contains(token))
        {
            continue;
        }
        let royal = name
            .split(|c: char| !c.is_alphabetic())
            .any(|word| matches!(word, "king" | "queen" | "queene" | "prince" | "princess"));
        let mut s = realm();
        let bailiff = put(&mut s, "Overbearing Bailiff", 0, surface(1));
        let candidate = put(&mut s, def.name, 0, surface(7));
        unit_mut(&mut s, candidate).silenced = true; // isolate the name from any power grant
        assert_eq!(
            s.unit_power(unit(&s, bailiff)),
            if royal { 0 } else { 7 },
            "{}",
            def.name
        );
    }
}

#[test]
fn disconnected_locations_still_share_one_of_the_four_regions() {
    use sorcery_engine::ecs::geometry::shares_region;
    let mut s = realm();
    // Columns 1 and 3 form two separate void strips. Column 2 separates
    // their voids and the two occupied columns cannot reach each other.
    for sq in 0..20 {
        if matches!(sq % 5, 1 | 3) {
            s.sites[usize::from(sq)] = None;
        } else {
            site(&mut s, sq, 0, if sq / 5 == 2 { "Pond" } else { "Valley" });
        }
    }
    let sides = |offset: u8| {
        [
            (surface(5 + offset), "Bosk Troll"),
            (
                Loc {
                    sq: 5 + offset,
                    region: Underground,
                },
                "Cave Trolls",
            ),
            (
                Loc {
                    sq: 10 + offset,
                    region: Underwater,
                },
                "Salmon of Knowledge",
            ),
            (
                Loc {
                    sq: if offset == 0 { 6 } else { 8 },
                    region: Void,
                },
                "Hounds of Ondaros",
            ),
        ]
    };
    for (at, name) in sides(4) {
        let target = put(&mut s, name, 1, at);
        for (from, _) in sides(0) {
            assert_eq!(
                shares_region(&s, from, unit(&s, target)),
                from.region == at.region,
                "{from:?} to {at:?}"
            );
        }
    }
}

#[test]
fn every_row_and_column_is_the_corresponding_cardinal_line() {
    use sorcery_engine::grid::{CardinalDirection::*, GRID_H, GRID_W, NUM_SQUARES};
    assert_eq!((GRID_W, GRID_H, NUM_SQUARES), (5, 4, 20));
    for at in 0u8..20 {
        for (start, direction, expected) in [
            (
                at / 5 * 5,
                East,
                (0u8..20).filter(|sq| sq / 5 == at / 5).collect::<Vec<_>>(),
            ),
            (
                at % 5,
                North,
                (0u8..20).filter(|sq| sq % 5 == at % 5).collect::<Vec<_>>(),
            ),
        ] {
            let forward: Vec<_> =
                std::iter::successors(Some(start), |&sq| direction.adjacent(sq, false))
                    .take(21)
                    .collect();
            assert_eq!(forward, expected);
            let reverse = if direction == East { West } else { South };
            let backward: Vec<_> =
                std::iter::successors(forward.last().copied(), |&sq| reverse.adjacent(sq, false))
                    .take(21)
                    .collect();
            assert!(backward.into_iter().eq(expected.into_iter().rev()));
        }
    }
}
