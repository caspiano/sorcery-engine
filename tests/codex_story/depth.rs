use sorcery_engine::session::Player;
use super::*;
use sorcery_engine::cards::Keywords;
use sorcery_engine::effects::conjure_artifact_for;
use sorcery_engine::engine::DeckChoice;

// Codex, Waterbound. An ability from The Pallid Bust persists while
// it disables the bearer. Every occupied square contributes, even when
// neither the anchor nor the artifact itself is on suitable terrain.
#[test]
fn borrowed_waterbound_and_landbound_use_the_whole_footprint_until_the_terrain_changes() {
    use sorcery_engine::engine::{CastSource, CastTarget, CemeteryCard, check_state_based};
    for (source, keyword, invalid) in [
        ("Mester Stoor Worm", Keywords::WATERBOUND, 0),
        ("Sand Worm", Keywords::LANDBOUND, 15),
    ] {
        let mut base = realm();
        let giant = veteran(&mut base, "Mountain Giant", 0, 6);
        let caster_id = base.players[0].avatar_unit_id;
        base.players[0].cemetery.push(card(source));
        base.players[0].hand.push(card("The Pallid Bust"));
        play(
            &mut base,
            Action::CastSpell {
                source: CastSource::Hand(0),
                caster_id,
                target: CastTarget::Equip {
                    unit_id: giant,
                    at: surface(12),
                },
            },
        );
        play(
            &mut base,
            Action::ChooseCemeteryCard {
                card: Some(CemeteryCard { owner: 0, index: 0 }),
            },
        );
        assert!(base.unit_keywords(unit(&base, giant)).has(keyword));
        for mask in 0..16 {
            let mut state = base.clone();
            for (bit, sq) in [6, 7, 11, 12].into_iter().enumerate() {
                let terrain = if mask & (1 << bit) == 0 {
                    "Valley"
                } else {
                    "Stream"
                };
                site(&mut state, terrain, 0, sq);
            }
            for _ in 0..2 {
                check_state_based(&mut state);
                assert_eq!(
                    unit(&state, giant).is_disabled(),
                    mask == invalid,
                    "{source} {mask:04b}"
                );
            }
            site(
                &mut state,
                if invalid == 0 { "Stream" } else { "Valley" },
                0,
                7,
            );
            check_state_based(&mut state);
            assert!(!unit(&state, giant).is_disabled());
            assert!(state.unit_keywords(unit(&state, giant)).has(keyword));
        }
    }
}

fn raise(state: &mut GameState, source: &str, sq: u8) {
    if source == "Mudflow" {
        // Approach from outside the four-square footprint.
        let start = match sq {
            6 => 0,
            7 => 3,
            11 => 15,
            12 => 18,
            _ => unreachable!(),
        };
        site(state, "Mudflow", 0, start);
        state.active_player = 1;
        play(state, Action::EndTurn);
        play(state, Action::ChooseSquare { sq: Some(sq) });
    } else {
        cast(state, source, Some(sq), None);
    }
}

// Codex, Surface/Unburrow. All four parts occupy the subsurface.
// A site effect only moves minions and their cargo. Each of these
// spells moves everything there, including independent artifacts.
#[test]
fn every_corner_can_surface_or_unburrow_the_whole_bearer_and_its_cargo() {
    let corners = [6, 7, 11, 12];
    for (terrain, depth, spell, keyword) in [
        ("Stream", Region::Underwater, "Dredge", Keywords::SUBMERGE),
        ("Valley", Region::Underground, "Exhume", Keywords::BURROWING),
    ] {
        for source in [spell, "Mudflow"] {
            for sq in corners {
                let mut state = realm();
                for part in corners {
                    site(&mut state, terrain, 1, part);
                }
                let giant = summon_token_at(&mut state, "Mountain Giant", 1, 6, depth).unwrap();
                unit_mut(&mut state, giant).extra_keywords.0 |= keyword;
                conjure_artifact_for(&mut state, "Bull Whip", 1, 12, depth, Some(giant));
                conjure_artifact_for(&mut state, "Lance", 1, sq, depth, None);
                raise(&mut state, source, sq);
                let u = unit(&state, giant);
                assert_eq!((u.sq, u.region), (6, Region::Surface), "{source} {sq}");
                let held = &state.artifacts[0];
                assert_eq!(
                    (held.carried_by, held.sq, held.region),
                    (Some(giant), 12, Region::Surface)
                );
                assert_eq!(
                    state.artifacts[1].region,
                    if source == spell {
                        Region::Surface
                    } else {
                        depth
                    }
                );
                let summoned = state
                    .units
                    .iter()
                    .filter(|u| u.sq == sq && u.card == card("Skeleton"))
                    .count();
                assert_eq!(summoned, if source == spell { 2 } else { 0 });
            }
        }
    }
}

// A site prohibiting surfacing takes precedence over a forced surface,
// but its restriction on minions cannot stop a loose artifact.
#[test]
fn iceberg_prevents_minions_from_surfacing_by_a_spell_or_site() {
    for source in ["Dredge", "Mudflow"] {
        for ice in [false, true] {
            let mut state = realm();
            site(&mut state, "Stream", 1, 7);
            if ice {
                site(&mut state, "Iceberg", 1, 8);
            }
            let swimmer =
                summon_token_at(&mut state, "Sewer Rats", 1, 7, Region::Underwater).unwrap();
            conjure_artifact_for(&mut state, "Bull Whip", 1, 7, Region::Underwater, None);
            raise(&mut state, source, 7);
            assert_eq!(
                unit(&state, swimmer).region,
                if ice {
                    Region::Underwater
                } else {
                    Region::Surface
                },
                "{source}"
            );
            assert_eq!(
                state.artifacts[0].region,
                if source == "Dredge" {
                    Region::Surface
                } else {
                    Region::Underwater
                }
            );
        }
    }
}

// Codex, Storyline and Unburrow. Khamaseen Mummy's controller chooses
// even when another player causes the move, then the caller resumes.
#[test]
fn a_forced_unburrow_interrupts_the_spell_site_or_engine_with_the_mummys_choice() {
    for source in ["Exhume", "Mudflow", "Undertaker Engine"] {
        let mut state = realm();
        site(&mut state, "Valley", 0, 7);
        site(&mut state, "Red Desert", 0, 8);
        let mummy =
            summon_token_at(&mut state, "Khamaseen Mummy", 1, 7, Region::Underground).unwrap();
        if source == "Undertaker Engine" {
            let engine = veteran(&mut state, "Foot Soldier", 0, 7);
            unit_mut(&mut state, engine).card = card(source);
            play(&mut state, Action::EndTurn);
            play(
                &mut state,
                Action::ChooseEntity {
                    entity_id: Some(mummy),
                },
            );
        } else {
            raise(&mut state, source, 7);
        }
        assert_eq!(unit(&state, mummy).region, Region::Surface);
        let order = Action::ChooseGenesisTarget {
            id: None,
            at: Some(surface(8)),
        };
        assert!(state.actions(Player::P1).contains(&order), "{source}");
        assert!(state.actions(Player::P0).is_empty());
        assert!(state.players[0].cemetery.is_empty());
        play(
            &mut state,
            Action::ChooseGenesisTarget { id: None, at: None },
        );
        match source {
            "Exhume" => {
                assert_eq!(state.players[0].cemetery.as_slice(), [card(source)]);
                assert_eq!(
                    state
                        .units
                        .iter()
                        .filter(|u| u.sq == 7 && u.card == card("Skeleton"))
                        .count(),
                    2
                );
                assert!(!state.has_pending_response());
            }
            "Mudflow" => play(
                &mut state,
                Action::DrawChoice {
                    deck: DeckChoice::Spellbook,
                },
            ),
            _ => {
                play(&mut state, Action::ChooseEntity { entity_id: None });
                assert_eq!(state.active_player, 1);
            }
        }
    }
}
