use crate::cards::{Keywords, Thresholds};
use crate::ecs::geometry;
use crate::effects::{
    EffectCtx, EffectOp, HookKind, OpTarget, TrapAbility, TrapEffect,
};
use crate::generated_rule_permissions::TrapRule;
use crate::grid::{Region, adjacent_area, bit};
use crate::hooks::CardHooks;
use crate::state::{GameState, Site};

fn adjacent_site_mask(state: &GameState, sq: u8) -> u32 {
    adjacent_area(sq, state.edges_connected())
}

fn subsurface(state: &GameState, sq: u8) -> Region {
    if state.terrain_masks().water & bit(sq) != 0 {
        Region::Underwater
    } else {
        Region::Underground
    }
}

fn icicle_targets(state: &GameState, site: &Site, add: &mut dyn FnMut(Option<u8>, Option<u16>)) {
    let adjacent = adjacent_site_mask(state, site.sq);
    let Some(TrapRule::DestroyAdjacentMinion {
        disabled, immobile, ..
    }) = site.face_down.unwrap_or(site.card).trap_rule()
    else {
        return;
    };
    let below = subsurface(state, site.sq);
    for unit in &state.units {
        if !unit.is_avatar
            && (!unit.stealth || unit.controller == site.controller)
            && ((disabled && unit.is_disabled())
                || (immobile && state.unit_keywords(unit).has(Keywords::IMMOBILE)))
            && geometry::locations(state, unit).any(|at| {
                (at.region == Region::Surface || at.region == below) && adjacent & bit(at.sq) != 0
            })
        {
            add(None, Some(unit.id));
        }
    }
}

fn icicle_dome(state: &mut GameState, ctx: &EffectCtx) {
    crate::ecs::execute_hook::<false>(
        state,
        ctx,
        &[EffectOp::KillUnit {
            target: OpTarget::ChosenUnit,
        }],
        HookKind::Activate,
        &mut Vec::new(),
    );
}

fn snow_sites(state: &GameState, site: &Site, add: &mut dyn FnMut(Option<u8>, Option<u16>)) {
    let adjacent = adjacent_site_mask(state, site.sq);
    for other in state.sites.iter().flatten() {
        if adjacent & bit(other.sq) != 0 {
            add(Some(other.sq), None);
        }
    }
}

fn deep_snow(state: &mut GameState, ctx: &EffectCtx) {
    let Some(TrapRule::TapMinionsAtAdjacentSite { skip_untap, .. }) = ctx.source_card.trap_rule()
    else {
        return;
    };
    let Some(square) = ctx.target_sq else { return };
    for index in 0..state.units.len() {
        let unit = &state.units[index];
        if !unit.is_avatar
            && geometry::locations(state, unit)
                .any(|at| at.sq == square && at.region != Region::Void)
        {
            let unit = &mut state.units[index];
            unit.tapped = true;
            unit.skip_untap |= skip_untap;
        }
    }
}

pub(crate) fn register(table: &mut [CardHooks]) {
    for (id, hooks) in table.iter_mut().enumerate() {
        let (mana, effect) = match crate::cards::CardId(id as u16).trap_rule() {
            Some(TrapRule::DestroyAdjacentMinion { mana, .. }) => (
                mana,
                TrapEffect::Choices {
                    choices: icicle_targets,
                    resolve: icicle_dome,
                },
            ),
            Some(TrapRule::TapMinionsAtAdjacentSite { mana, .. }) => (
                mana,
                TrapEffect::Choices {
                    choices: snow_sites,
                    resolve: deep_snow,
                },
            ),
            _ => continue,
        };
        hooks.trap = Some(TrapAbility {
            mana,
            thresholds: Thresholds::default(),
            effect,
        });
    }
}
