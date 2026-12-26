//! Check the public cast offers against independent Lean paths on supplied terrain.
use sorcery_engine::StaticScriptRegistry;
use sorcery_engine::actions::expand_actions_with;
use sorcery_engine::cards::{Keywords, card_by_name};
use sorcery_engine::engine::{Action, DeckSpec, apply_action_with, create_game_in_format};
use sorcery_engine::grid::Region;
use sorcery_engine::state::{Artifact, Aura, GameFormat, GameState, Phase, Site};
use std::io::{self, BufRead};

// A borrowed artifact at a reachable square and an aura overlapping that
// square. A second artifact at the other depth must survive the cast.
fn populate(state: &mut GameState, region: Region, sq: u8) {
    let other = match region {
        Region::Surface => Some(Region::Underground),
        Region::Underground | Region::Underwater => Some(Region::Surface),
        Region::Void => None,
    };
    for depth in [Some(region), other].into_iter().flatten() {
        let id = state.alloc_id();
        state.artifacts.push(Artifact {
            id,
            card: card_by_name("Bull Whip").unwrap(),
            owner: 1,
            controller: 0,
            sq,
            region: depth,
            carried_by: None,
            tapped: false,
            facing: 0,
        });
    }
    let id = state.alloc_id();
    let anchor = (sq / 5).min(2) * 5 + (sq % 5).min(3);
    state.auras.push(Aura {
        id,
        card: card_by_name("Crusade").unwrap(),
        owner: 1,
        controller: 0,
        sq_mask: 0b1100011 << anchor,
        entered_turn: 3,
        entered_at: 1,
        animation: None,
        copied_from: None,
        mesmerism: None,
        border: None,
    });
}

fn check_resolution(before: &GameState, after: &GameState, region: Region, sq: u8, legal: bool) {
    let hit = legal && sq == before.artifacts[0].sq;
    let dispel_aura = legal
        && matches!(region, Region::Surface | Region::Void)
        && before.auras[0].sq_mask & (1 << sq) != 0;
    let spell = before.players[0].hand.as_slice();
    assert_eq!(
        after.players[0].hand.as_slice(),
        if legal { &[] } else { spell }
    );
    assert_eq!(
        after.players[0].cemetery.as_slice(),
        if legal { spell } else { &[] }
    );
    let removed = [
        hit.then_some(before.artifacts[0].card),
        dispel_aura.then_some(before.auras[0].card),
    ];
    assert!(
        after.players[1]
            .cemetery
            .iter()
            .copied()
            .eq(removed.into_iter().flatten()),
        "wrong cemetery contents for {region:?} at {sq}"
    );
    let kept = before.artifacts.iter().skip(usize::from(hit));
    assert!(after.artifacts.iter().map(|a| a.id).eq(kept.map(|a| a.id)));
    let aura = (!dispel_aura).then_some(before.auras[0].id);
    assert!(after.auras.iter().map(|a| a.id).eq(aura));
}

fn main() {
    let registry = StaticScriptRegistry::build();
    let card = |name| card_by_name(name).unwrap();
    let decks = std::array::from_fn(|_| DeckSpec {
        avatar: card("Sorcerer"),
        atlas: vec![],
        spellbook: vec![],
        collection: vec![],
    });
    let mut state = create_game_in_format(decks, 4, 0, GameFormat::Constructed);
    state.phase = Phase::Main;
    state.turn = 5;
    state.players[0].hand = vec![card("Disenchant")];
    let caster = state.players[0].avatar_unit_id;
    let index = state.unit_index(caster).unwrap();
    let opponent = state.unit_index(state.players[1].avatar_unit_id).unwrap();
    let land = card("Spire");
    let water = card("Aqueduct");
    let mut count = 0;
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut fields = line.split_whitespace();
        state.magellan_wrap = fields.next().unwrap().parse().unwrap();
        let origin = fields.next().unwrap().parse().unwrap();
        let full: u32 = fields.next().unwrap().parse().unwrap();
        let local: u32 = fields.next().unwrap().parse().unwrap();
        let expected: u32 = fields.next().unwrap().parse().unwrap();
        assert!(fields.next().is_none());
        state.units[index].sq = origin;
        for (region, ability, passable, blocked) in [
            (Region::Surface, 0, Some(land), None),
            (
                Region::Underground,
                Keywords::BURROWING,
                Some(land),
                Some(water),
            ),
            (
                Region::Underwater,
                Keywords::SUBMERGE,
                Some(water),
                Some(land),
            ),
            (Region::Void, Keywords::VOIDWALK, None, Some(land)),
        ] {
            state.units[index].region = region;
            let inside = if matches!(region, Region::Surface | Region::Underground) {
                full
            } else {
                local
            };
            state.units[index].extra_keywords = Keywords(ability);
            for (sq, slot) in state.sites.iter_mut().enumerate() {
                let terrain = if inside & (1 << sq) != 0 {
                    passable
                } else {
                    blocked
                };
                *slot = terrain.map(|id| Site::played(id, 0, sq as u8));
            }
            state.units[opponent].sq = state
                .sites
                .iter()
                .flatten()
                .find(|s| s.sq != origin)
                .unwrap()
                .sq;
            state.units[opponent].region = Region::Surface;
            let mut board = state.clone();
            let away = expected & !(1 << origin);
            let focus = if away == 0 {
                origin
            } else {
                away.trailing_zeros() as u8
            };
            populate(&mut board, region, focus);
            let mut actual = 0u32;
            for action in expand_actions_with(&board, 0, &registry) {
                if let Action::CastMagic {
                    caster_id,
                    hand_idx: 0,
                    target_sq,
                    target_unit,
                    ..
                } = action
                {
                    assert_eq!(caster_id, caster);
                    assert_eq!(target_unit, None);
                    let bit = 1 << target_sq.unwrap();
                    assert_eq!(actual & bit, 0, "duplicate target in {line}");
                    actual |= bit;
                }
            }
            assert_eq!(
                actual, expected,
                "{region:?} wrap/origin/full/local/expected {line}"
            );
            for sq in 0..20 {
                let mut branch = board.clone();
                let action = Action::CastMagic {
                    caster_id: caster,
                    hand_idx: 0,
                    target_sq: Some(sq),
                    target_unit: None,
                };
                let result = apply_action_with::<false, _>(
                    &mut branch,
                    0,
                    action,
                    &registry,
                    &mut Vec::new(),
                );
                let legal = expected & (1 << sq) != 0;
                assert_eq!(
                    result.is_ok(),
                    legal,
                    "{region:?} {line}, target {sq}, result {result:?}"
                );
                check_resolution(&board, &branch, region, sq, legal);
            }
            count += 1;
        }
    }
    assert_eq!(count, 4 * 3 * (4 * 4 + 10 * 8 + 6 * 16 + 20 * 16));
    println!("Matched {count} Disenchant target sets against Lean.");
}
