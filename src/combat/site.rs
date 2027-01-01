//! Sites strike without ever acquiring a unit row or a unit ID.
use super::*;
use crate::state::{PerUnit, Site};

fn available(s: &GameState, p: PlayerId, sq: u8, defending: bool) -> Option<Site> {
    let site = (*s.sites.get(sq as usize)?)?;
    let crate::generated_rule_permissions::SiteEngagement::FightHere {attack,defend,once} = site.card.site_engagement()? else {return None};
    (site.controller == p
        && !site.is_rubble
        && (if defending { defend } else { attack })
        && (!once || site.combat_turn != Some(s.turn))
        && !s.site_is_silenced(sq))
    .then_some(site)
}
fn visible(s: &GameState, p: PlayerId, u: &Unit, at: Loc) -> bool {
    u.controller != p
        && u.is_alive()
        && !u.stealth
        && geometry::occupies(s, u, at)
        && !(at.region == Region::Surface && s.unit_keywords(u).has(Keywords::AIRBORNE))
        && !crate::catalog::site_modifiers::varmint_warrens_protects(s, u, p)
        && !crate::turn::aura::blocks_combat(s, at)
}
fn protected(s: &GameState, site: &Site, u: &Unit) -> bool {
    u.protected_from_card(s, site.card) || s.unit_ignores_site_abilities(u)
}
pub(super) fn legal(s: &GameState, p: PlayerId, u: &Unit, at: Loc) -> bool {
    visible(s, p, u, at)
        && s.sites[at.sq as usize].is_some_and(|site| !protected(s, &site, u))
        && !crate::catalog::identity_control::truce_blocks(s, p, u.controller)
        && !crate::catalog::sites_auras::dome_protects_unit(s, u)
        && !crate::catalog::minion_restrictions::white_hart_protects_unit(s, u)
}
pub(crate) fn offer(s: &GameState, p: PlayerId, out: &mut Vec<Action>) {
    for site in s
        .sites
        .iter()
        .flatten()
        .filter(|site| available(s, p, site.sq, false).is_some())
    {
        for u in &s.units {
            for at in geometry::locations(s, u).filter(|at| at.sq == site.sq && legal(s, p, u, *at))
            {
                out.push(Action::SiteAttack {
                    at,
                    target_id: u.id,
                });
            }
        }
    }
}
pub(crate) fn attack<const TRACE: bool, R: ScriptRegistry>(
    s: &mut GameState,
    p: PlayerId,
    at: Loc,
    id: u16,
    r: &R,
    tr: &mut Vec<TraceHit>,
) -> Result<(), &'static str> {
    let site = available(s, p, at.sq, false).ok_or("site cannot attack")?;
    let u = &s.units[s.unit_index(id).ok_or("missing target")?];
    if !legal(s, p, u, at) {
        return Err("illegal site attack");
    }
    s.sites[at.sq as usize].as_mut().unwrap().combat_turn = Some(s.turn);
    let mut battle =
        Battle::with_source(s, None, p, at, Some(AttackTarget::Unit(id)), Response::Stay);
    battle.combat_site = Some(site.entered_at);
    let options = defender_mask(s, None, &battle);
    if options != 0 {
        battle.response = Response::Defend {
            options,
            selected: 0,
        };
        publish(s, battle);
    } else {
        start_fight::<TRACE, R>(s, battle, r, tr)
    }
    Ok(())
}
pub(super) fn can_defend(s: &GameState, b: &Battle) -> bool {
    let p = 1 - b.attacker_player;
    b.combat_site.is_none()
        && available(s, p, b.at.sq, true).is_some()
        && b.attacker.and_then(|id| s.unit_index(id)).is_some_and(|i| {
            let u = &s.units[i];
            visible(s, p, u, b.at)
                && (b.target_unit().is_none() || !s.unit_keywords(u).has(Keywords::CANNOT_BE_DEFENDED))
        })
}
pub(super) fn defend(s: &mut GameState) -> Result<(), &'static str> {
    let b = s.battle.as_ref().unwrap();
    if !can_defend(s, b) {
        return Err("site cannot defend");
    }
    let mut b = take_response(s);
    let site = s.realm.sites[b.at.sq as usize].as_mut().unwrap();
    site.combat_turn = Some(s.turn);
    b.combat_site = Some(site.entered_at);
    publish(s, b);
    Ok(())
}
pub(super) fn participant(s: &GameState, b: &Battle) -> Option<Site> {
    s.sites[b.at.sq as usize].filter(|site| {
        matches!(site.card.site_engagement(),Some(crate::generated_rule_permissions::SiteEngagement::FightHere { .. }))
            && !site.is_rubble
            && Some(site.entered_at) == b.combat_site
            && site.combat_turn == Some(s.turn)
            && !s.site_is_silenced(site.sq)
    })
}
pub(super) fn power(site: &Site) -> i16 {
    site.card.def().attack.unwrap_or_default() as i16
}
/// The site strikes as if it were a unit, but it is still a site to anything protected from sites.
pub(super) fn blow(s: &GameState, site: &Site, target: &Unit, amount: i16) -> IncomingStrike {
    IncomingStrike {
        recipient: target.id,
        source_id: None,
        source_card: site.card,
        modifiers: crate::damage::modify::Strike::site(site),
        lances: None,
        amount: if protected(s, site, target) { 0 } else { amount },
        lethal: false,
        healing_player: None,
        next_strike_healing: [0; 2],
    }
}
pub(super) fn begin<const TRACE: bool, R: ScriptRegistry>(
    s: &mut GameState,
    mut b: Battle,
    r: &R,
    tr: &mut Vec<TraceHit>,
) {
    let Some(site) = participant(s, &b) else {
        if b.attacker.is_some() {
            b.combat_site = None;
            start_fight::<TRACE, R>(s, b, r, tr);
        }
        return;
    };
    if let Some(id) = b.attacker {
        let Some(i) = s.unit_index(id) else { return };
        let u = &s.units[i];
        if geometry::occupies(s, u, b.at) && !u.is_disabled() {
            start_pass::<TRACE, R>(s, b, true, r, tr);
        }
        return;
    }
    let fighters = b.fighters(s);
    let power = power(&site);
    if power > 0 && fighters.len() > 1 {
        b.response = Response::Allocate {
            first_strike: false,
            remaining: power,
        };
        publish(s, b);
        return;
    }
    if let Some(&id) = fighters.first() {
        b.assignments.push((id, power));
    }
    strike::<TRACE, R>(s, b, r, tr);
}
/// A site's own attack. Damage cannot kill the site, so nobody gains by striking first.
pub(super) fn strike<const TRACE: bool, R: ScriptRegistry>(
    s: &mut GameState,
    b: Battle,
    r: &R,
    tr: &mut Vec<TraceHit>,
) {
    let Some(site) = participant(s, &b) else {
        return;
    };
    let mut pass = StrikePass::new(false);
    let mut strikes = PerUnit::new();
    for &id in &b.fighters(s) {
        crate::catalog::minion_restrictions::on_fight(s, id);
        let i = s.unit_index(id).expect("fighter in the realm");
        let u = s.units[i];
        // The site still strikes a defender allocated zero damage.
        let amount = b.assignments.iter()
            .find_map(|&(target, amount)| (target == id).then_some(amount))
            .unwrap_or(0);
        strikes.push(blow(s, &site, &u, amount));
        if !u.is_disabled() && !crate::catalog::minion_combat::doesnt_strike_back_while_defending(s, &u) {
            let amount = crate::catalog::equipment_rules::site_strike_damage(s, &u, s.unit_attack(&u));
            pass.site_damage.push((crate::effects::EffectCtx::from_unit(&u), amount));
            pass.record_striker(&mut s.units[i]);
        }
    }
    PendingDamage { battle: b, pass, strikes, retaliation_count: 0 }.start::<TRACE, R>(s, r, tr);
}
