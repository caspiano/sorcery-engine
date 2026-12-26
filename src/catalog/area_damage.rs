//! Lower one area plan into simultaneous hits, preserving oversized-unit occupancy.
use crate::ecs::geometry;
use crate::effects::{AreaHits, EffectCtx, consume_ward};
use crate::generated_rule_permissions::AreaDamage;
use crate::grid::{Loc, Region, adjacent_mask, bit, nearby_mask};
use crate::state::GameState;

pub(crate) fn hits(state: &mut GameState, ctx: &EffectCtx) -> AreaHits {
    let mut hits = AreaHits::new();
    let Some(plan) = ctx.source_card.area_damage() else {
        return hits;
    };
    let from = Loc {
        sq: ctx.sq,
        region: ctx.region,
    };
    match plan {
        AreaDamage::OtherNearbyMinionsLethal { damage } => {
            let area = nearby_mask(from.sq, state.edges_connected());
            for unit in &state.units {
                if !unit.is_avatar
                    && Some(unit.id) != ctx.source_unit
                    && geometry::overlaps_area(state, unit, from, area)
                {
                    hits.push((unit.id, damage));
                }
            }
        }
        AreaDamage::EnemiesFromCasterOrWard {
            centre,
            side,
            corner,
        } => {
            let center = caster_or_ward(state, ctx, from);
            let wrap = state.edges_connected();
            let area = nearby_mask(center.sq, wrap);
            let adjacent = adjacent_mask(center.sq, wrap);
            let regions = geometry::regions_at(state, center);
            for unit in state
                .units
                .iter()
                .filter(|unit| unit.controller != ctx.controller)
            {
                for loc in geometry::locations(state, unit) {
                    if area & bit(loc.sq) == 0 || regions & geometry::regions_at(state, loc) == 0 {
                        continue;
                    }
                    let amount = if loc.sq == center.sq {
                        centre
                    } else if adjacent & bit(loc.sq) != 0 {
                        side
                    } else {
                        corner
                    };
                    hits.push((unit.id, amount));
                }
            }
        }
        AreaDamage::LocationWithinTwoSteps { damage } => {
            let Some(sq) = ctx.target_sq else { return hits };
            if super::targeted_magic::site_ward_blocks(state, ctx.controller, sq) {
                return hits;
            }
            let center = Loc {
                sq,
                region: from.region,
            };
            for unit in &state.units {
                if geometry::occupies(state, unit, center) {
                    hits.push((unit.id, damage));
                }
            }
        }
    }
    hits
}

fn caster_or_ward(state: &mut GameState, ctx: &EffectCtx, from: Loc) -> Loc {
    if let Some(index) = ctx.target_unit.and_then(|id| state.unit_index(id)) {
        let anchor = &mut state.units[index];
        if anchor.controller == ctx.controller && consume_ward(anchor) {
            return Loc {
                sq: anchor.sq,
                region: anchor.region,
            };
        }
    } else if let Some(site) = ctx
        .target_sq
        .and_then(|sq| state.sites.get_mut(sq as usize))
        .and_then(Option::as_mut)
        .filter(|site| site.controller == ctx.controller && site.ward)
    {
        site.ward = false;
        return Loc {
            sq: site.sq,
            region: Region::Surface,
        };
    }
    from
}
