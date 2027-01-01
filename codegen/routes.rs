//! Derive optional native executors from the same typed declarations as
//! the rule lookups. An announcement target is independent of a later choice.
use crate::{Card, declarations::*};

pub(crate) fn immediate(c: &Card) -> Option<usize> {
    if c.kind != "Magic" {
        return None;
    }
    let mut matches = IMMEDIATE_MAGIC_RULES
        .iter()
        .enumerate()
        .filter(|(_, (text, _, _))| c.text == *text);
    let (index, _) = matches.next()?;
    assert!(matches.next().is_none(), "ambiguous Magic on {}", c.name);
    Some(index)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CastRoute {
    Immediate(Target, ImmediateMagicRuleSpec),
    SacrificeUndead,
}
impl CastRoute {
    pub(crate) fn target(self) -> Target {
        match self {
            Self::Immediate(target, _) => target,
            Self::SacrificeUndead => Target::SacrificeUndead,
        }
    }
    pub(crate) fn handler(self) -> &'static str {
        match self {
            Self::Immediate(..) => "catalog::immediate_magic::run",
            Self::SacrificeUndead => "catalog::unit_projectiles::bone_spear",
        }
    }
}

#[cfg(test)]
pub(crate) fn cast(c: &Card) -> Option<CastRoute> {
    cast_route(c, immediate(c))
}

pub(crate) fn cast_route(c: &Card, immediate: Option<usize>) -> Option<CastRoute> {
    if c.kind != "Magic" {
        return None;
    }
    let mut route = immediate.map(|id| {
        let (_, selection, rule) = IMMEDIATE_MAGIC_RULES[id];
        CastRoute::Immediate(Target::of(selection), rule)
    });
    for &(kind, line, op) in UNIT_PROJECTILE_RULES {
        if kind == c.kind
            && c.text.lines().any(|s| s == line)
            && matches!(op, UnitProjectileRuleSpec::SacrificeUndeadShoot { .. })
        {
            assert!(
                route.replace(CastRoute::SacrificeUndead).is_none(),
                "duplicate cast on {}",
                c.name
            );
        }
    }
    route
}

pub(crate) fn shared_genesis(c: &Card) -> bool {
    HOOK_DEATHRITE_RULES.iter().any(|&(kind, text, rule)| {
        matches!(rule, DeathTrigger::GenesisAndDeathrite(_))
            && c.kind == kind
            && c.text.lines().any(|line| line == text)
    })
}

#[cfg(test)]
pub(crate) fn genesis(c: &Card) -> Option<&'static str> {
    genesis_route(c, &crate::catalog::instructions(c))
}

pub(crate) fn genesis_route(c: &Card, slots: &crate::catalog::Slots) -> Option<&'static str> {
    use GenesisZoneRuleSpec::*;
    let mut routes = slots.printed.unit_genesis.into_iter()
        .map(|_| "summon::unit_genesis::run")
        .chain(shared_genesis(c).then_some("hooks::minions::deathrite::genesis"))
        .chain(
            slots.printed.genesis_zone.into_iter().filter_map(|rule| {
                    Some(match rule.op {
                        TapPlayTopSiteMoveLoseAbility => return None,
                        GenesisMaySacrificeOtherDraw { .. } => {
                            "catalog::genesis_zones::cauldron_crones"
                        }
                        GenesisPlayTopSiteToAdjacentRubble => {
                            "catalog::genesis_zones::emberleaf_dryad"
                        }
                        GenesisPlayOrDrawSite => "catalog::genesis_zones::reed_cord_measurer",
                    })
                }),
        );
    let first = routes.next()?;
    assert!(routes.next().is_none(), "duplicate Genesis on {}", c.name);
    Some(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(kind: &str, text: &str) -> Card {
        serde_json::from_value(serde_json::json!({
            "name": "Renamed", "type": kind, "text": text, "script": {}, "keywords": {}
        }))
        .unwrap()
    }

    #[test]
    fn handlers_follow_the_instruction_and_reject_other_kinds() {
        for &(text, selection, op) in IMMEDIATE_MAGIC_RULES {
            assert_eq!(
                cast(&card("Magic", text)),
                Some(CastRoute::Immediate(Target::of(selection), op))
            );
            assert_eq!(cast(&card("Site", text)), None);
            assert_eq!(cast(&card("Magic", &format!("{text} Draw."))), None);
        }
        for &(kind, text, _) in UNIT_GENESIS_RULES {
            assert_eq!(
                genesis(&card(kind, text)),
                Some("summon::unit_genesis::run")
            );
            assert_eq!(genesis(&card("Magic", text)), None);
        }
        for &(kind, text, trigger) in HOOK_DEATHRITE_RULES {
            let shared = matches!(trigger, DeathTrigger::GenesisAndDeathrite(_));
            assert_eq!(shared, text.starts_with("Genesis & Deathrite →"), "{text}");
            assert_eq!(
                genesis(&card(kind, text)),
                shared.then_some("hooks::minions::deathrite::genesis"),
                "{text}"
            );
            assert_eq!(genesis(&card("Magic", text)), None);
        }
        for &(kind, text, op) in GENESIS_ZONE_RULES {
            assert_eq!(
                genesis(&card(kind, text)).is_some(),
                !matches!(op, GenesisZoneRuleSpec::TapPlayTopSiteMoveLoseAbility)
            );
        }
        for &(kind, text, op) in UNIT_PROJECTILE_RULES {
            if matches!(op, UnitProjectileRuleSpec::SacrificeUndeadShoot { .. }) {
                assert_eq!(cast(&card(kind, text)), Some(CastRoute::SacrificeUndead));
            }
        }
    }

    #[test]
    #[should_panic(expected = "conflicting rules")]
    fn conflicting_genesis_never_silently_selects_the_first_route() {
        let mut entries = UNIT_GENESIS_RULES.iter().filter(|r| r.0 == "Minion");
        let a = entries.next().unwrap().1;
        let b = entries.next().unwrap().1;
        genesis(&card("Minion", &format!("{a}\n{b}")));
    }
}
