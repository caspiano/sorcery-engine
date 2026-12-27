//! Unofficial deterministic rules engine for Sorcery.
//!
//! Start with [session] to host a match. It owns the authoritative game,
//! projects each decision for one viewer and rejects expired responses.
//! Use [session::GameConfig::deal] for trusted local play and [simulation]
//! for policy experiments with full information.
//!
//! [cards] resolves names. [engine] and [actions] provide low-level execution
//! and enumeration. Pair their registry arguments consistently. The short
//! free function aliases omit hooks. [state::GameState::actions] and
//! [state::GameState::apply] share the built-in registry.
//!
//! [ecs] exposes privileged storage, queries and replay machinery.
//! Generated tables and numeric card IDs depend on the exact build.
//! The `ecs-replay` feature adds serialization and private session recovery.
//! The `copy-profile` feature instruments state copying.

pub mod abilities_layer;
pub mod actions;
mod archive;
mod artifact_activation;
mod artifact_life;
mod aura_expiry;
pub mod cards;
mod casting;
mod catalog;
mod cemetery;
mod collection;
mod combat;
mod courts;
mod damage;
pub mod deck;
pub mod ecs;
pub mod effects;
pub mod engine;
#[path = "generated/artifact_subtypes.rs"]
mod generated_artifact_subtypes;
#[path = "generated/cards.rs"]
pub mod generated_cards;
#[path = "generated/effects.rs"]
pub mod generated_effects;
#[path = "generated/rule_permissions.rs"]
mod generated_rule_permissions;
pub mod grid;
mod hooks;
pub mod movement;
pub mod ongoing;
mod random;
mod replication;
mod resolution;
mod resting;
mod revelation;
mod search;
pub mod session;
pub mod simulation;
mod sites;
pub mod stackvec;
pub mod state;
mod summon;
mod traps;
mod turn;
mod unit_magic;

pub use hooks::StaticScriptRegistry;

pub use ongoing::tribes;

/// Typed declarations for a single revealed spell. These compile to the
/// same values returned by the catalogue's start and end trigger queries.
///
/// ```
/// use sorcery_engine::{cards::card_by_name, reveal::*};
/// let lilith = card_by_name("Lilith").unwrap();
/// let rule = reveal_top(Opponent).minions(SummonHere).rest(Bottom);
/// assert_eq!(lilith.end_reveal(), Some(rule));
/// let mother = card_by_name("Mother Nature").unwrap();
/// assert_eq!(mother.start_reveal(), Some(reveal_top(Controller).minions(MaySummonHere)));
/// ```
pub mod reveal {
    pub use crate::summon::reveal::{
        FromDeck, FromDeck::*, OnMinion, OnMinion::*, Position, Position::*, RevealTop,
        TopSpell, reveal_top,
    };
}

// Public aliases retained for clients using the original catalogue paths.
pub use catalog::borrowed_abilities as catalog_borrowed_abilities;
pub use catalog::minion_conditions as catalog_minion_conditions;
pub use catalog::minion_genesis as catalog_minion_genesis;
pub use catalog::minion_turn_choices as catalog_minion_turn_choices;

#[cfg(feature = "analysis")]
pub mod analysis;

static RULES: std::sync::LazyLock<StaticScriptRegistry> =
    std::sync::LazyLock::new(StaticScriptRegistry::build);

impl state::GameState {
    /// Enumerate actions with all built-in card hooks. Seats are 0 and 1.
    pub fn actions(&self, player: state::PlayerId) -> Vec<engine::Action> {
        actions::expand_actions_with(self, player, &*RULES)
    }

    /// Submit a decision with the same built-in hooks as [Self::actions].
    /// For hook traces or a custom registry, use [engine::apply_action_with].
    pub fn apply(&mut self, player: state::PlayerId, action: engine::Action) -> Result<(), &'static str> {
        engine::apply_action_with::<false, _>(self, player, action, &*RULES, &mut Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::cards::{Keywords, card_by_name};
    use super::engine::{Action, DeckSpec, apply_action, create_game};
    use super::grid::{Loc, Region, TerrainMasks, bit, reachable_masks, sq_of};
    use std::time::Instant;

    #[test]
    fn card_db_loaded_with_baldassare_and_tokens() {
        const { assert!(super::generated_cards::CARD_COUNT >= 1140) };
        assert!(card_by_name("The Doom of Dilmun").is_some());
        assert!(card_by_name("Krampus Crew").is_some());
        assert!(card_by_name("Treasure").is_some());
        assert!(card_by_name("Seeker").is_some());
    }

    #[test]
    fn bitboard_bfs_supports_regions_and_magellan_wrap() {
        let mut terrain = TerrainMasks::default();
        terrain.land = bit(sq_of(0, 0)) | bit(sq_of(1, 0));
        terrain.water = bit(sq_of(4, 0));
        terrain.void = super::grid::ALL_SQUARES_MASK & !(terrain.land | terrain.water);
        terrain.wrap = true;

        // Airborne + Voidwalk diagonal wrap from (0,0) -> (4,3) void in 1 step
        let kw_air_void = Keywords(Keywords::AIRBORNE | Keywords::VOIDWALK);
        let m = reachable_masks(terrain, Loc { sq: sq_of(0, 0), region: Region::Surface }, kw_air_void, false, 1);
        assert_ne!(m[Region::Void as usize] & bit(sq_of(4, 3)), 0);

        // Burrowing + Submerge underground -> underwater across wrapped edge (0,0) -> (4,0)
        let kw_bur_sub = Keywords(Keywords::BURROWING | Keywords::SUBMERGE);
        let m2 = reachable_masks(terrain, Loc { sq: sq_of(0, 0), region: Region::Underground }, kw_bur_sub, false, 1);
        assert_ne!(m2[Region::Underwater as usize] & bit(sq_of(4, 0)), 0);
    }

    #[test]
    fn core_game_loop_and_clone_throughput() {
        let av = card_by_name("Ironclad").unwrap();
        let site = card_by_name("Steppe").unwrap();
        let minion = card_by_name("Sand Worm").unwrap();
        let deck = DeckSpec {
            collection: Vec::new(),
            avatar: av,
            atlas: vec![site; 30],
            spellbook: vec![minion; 60],
        };
        let mut g = create_game([deck.clone(), deck], 42);
        apply_action(&mut g, 0, Action::KeepHand).unwrap();
        apply_action(&mut g, 1, Action::KeepHand).unwrap();

        let p = g.active_player;
        let site_idx = g.players[p as usize].hand.iter().position(|c| *c == site).unwrap() as u8;
        let sq = g.avatar_of(p).unwrap().sq;
        apply_action(&mut g, p, Action::AvatarPlaySite { hand_idx: site_idx, sq }).unwrap();
        assert_eq!(g.available_mana(p), 1);

        let legal = super::actions::expand_actions(&g, p);
        assert!(legal.contains(&Action::EndTurn));

        // Micro-benchmark: 10,000 GameState clones + terrain bitboard + BFS
        let t0 = Instant::now();
        let mut acc = 0u32;
        for _ in 0..10_000 {
            let c = g.clone();
            let tm = c.terrain_masks();
            let r = reachable_masks(tm, Loc { sq, region: Region::Surface }, Keywords(Keywords::BURROWING | Keywords::AIRBORNE), false, 2);
            acc ^= r[0] ^ r[1];
        }
        let dt = t0.elapsed();
        eprintln!("[sorcery-engine] 10,000 clone+terrain+BFS in {:?} (acc={})", dt, acc);
    }
}

// Keep every Rust block in the integrator guide executable.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
mod readme {}
