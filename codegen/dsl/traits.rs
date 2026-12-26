//! Join intrinsic printing properties before text-based rule composition. Only
//! the import boundary uses names. Subsequent dispatch works on the bound data.
use crate::{
    Card,
    operand::{Hook, Operand},
};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Timing {
    Cast,
    Genesis,
    Deathrite,
    Start,
    End,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Element {
    Air,
    Earth,
    Fire,
    Water,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Target {
    Unit,
    Site,
    Square,
    Artifact,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Property {
    Program(Timing, &'static [Operand]),
    Target(Target),
    Provides(&'static [Element]),
    BearerMovement(u8),
    SummonUnderground,
    SummonUnderwater,
    CastFromCemetery,
    Trap,
    MagicProtected,
    CantDrop,
    UnitCantDrop,
    BlocksCarryingHere,
    AurasPreventDrop,
    StealsCarried,
    Immovable,
    BearerTruesight,
    CantAttackSites,
    CantDefendEver,
    CantDefend,
    CantBeDefended,
    CantIntercept,
    // Stable classification for the existing CardIr representation.
    Continuous,
    Ability,
    OnEntry,
    OnSpellCast,
    CostModifier,
    DamageModifier,
    DamagePreventer,
    GrantsPower,
    GrantsKeywords,
    OnWouldDie,
    Registered,
}
pub(crate) struct Row {
    pub name: &'static str,
    pub kind: &'static str,
    pub properties: &'static [Property],
}

impl Card {
    pub(crate) fn printed_hook(&self, phase: Timing) -> Option<Hook> {
        use Property::*;
        self.properties
            .iter()
            .find_map(|p| match *p {
                Program(t, ops) if t == phase => Some(Hook::fixed(ops)),
                _ => None,
            })
            .or_else(|| self.compact.hook(phase))
    }

    /// Only historical imports populate script. Typed properties are kept as
    /// borrowed static slices through binding, analysis and emission.
    pub(crate) fn has(&self, flag: Property) -> bool {
        if self.script.is_null() {
            return self.properties.contains(&flag);
        }
        use Property::*;
        let key = match flag {
            CastFromCemetery => "castFromCemetery",
            Trap => "siteTrap",
            MagicProtected => "magicProtected",
            CantDrop => "cantDrop",
            UnitCantDrop => "unitCantDrop",
            BlocksCarryingHere => "blocksCarryingHere",
            AurasPreventDrop => "aurasPreventDrop",
            StealsCarried => "stealsCarried",
            Immovable => "immovable",
            BearerTruesight => "bearerTruesight",
            CantAttackSites => "cantAttackSites",
            CantDefendEver => "cantDefendEver",
            CantDefend => "cantDefend",
            CantBeDefended => "cantBeDefended",
            CantIntercept => "cantIntercept",
            Continuous => "conts",
            Ability => "abilities",
            OnEntry => "onUnitEntersSquare",
            OnSpellCast => "onSpellCast",
            CostModifier => "costModifier",
            DamageModifier => "damageModifier",
            DamagePreventer => "damagePreventer",
            GrantsPower => "grantsPower",
            GrantsKeywords => "grantsKeywords",
            OnWouldDie => "onWouldDie",
            Registered => "registered",
            _ => panic!("expected a flag property"),
        };
        crate::catalog::set(&self.script[key])
    }

    pub(crate) fn required_region(&self) -> Option<&str> {
        self.properties
            .iter()
            .find_map(|p| match p {
                Property::SummonUnderground => Some("underground"),
                Property::SummonUnderwater => Some("underwater"),
                _ => None,
            })
            .or_else(|| self.script["mustSummonRegion"].as_str())
    }

    pub(crate) fn affinity(&self) -> Option<[u64; 4]> {
        if let Some(v) = self.script.get("affinityBonus") {
            return Some(crate::catalog::ELEMENTS.map(|k| v[k].as_u64().unwrap_or(0)));
        }
        self.properties.iter().find_map(|p| match p {
            Property::Provides(elements) => Some(
                [Element::Air, Element::Earth, Element::Fire, Element::Water]
                    .map(|e| u64::from(elements.contains(&e))),
            ),
            _ => None,
        })
    }

    pub(crate) fn bearer_movement(&self) -> Option<u64> {
        if let Some(grants) = self.script.get("bearerKeywords") {
            let mut grants = grants
                .as_array()?
                .iter()
                .filter(|k| !k["movement"].is_null());
            let value = grants.next()?["movement"].as_u64()?;
            return grants.next().is_none().then_some(value);
        }
        self.properties.iter().find_map(|p| match p {
            Property::BearerMovement(n) => Some(u64::from(*n)),
            _ => None,
        })
    }
}

fn validate(row: &Row) {
    let mut phases = HashSet::new();
    for (index, property) in row.properties.iter().enumerate() {
        use Property::*;
        let previous = &row.properties[..index];
        assert!(
            !previous.iter().any(|other| std::mem::discriminant(property)
                == std::mem::discriminant(other)
                && !matches!(property, Program(..))
                || matches!(
                    (property, other),
                    (SummonUnderground, SummonUnderwater) | (SummonUnderwater, SummonUnderground)
                )),
            "duplicate or contradictory property on {}: {property:?}",
            row.name
        );
        if let Provides(elements) = property {
            assert!(
                !elements.is_empty()
                    && elements
                        .iter()
                        .enumerate()
                        .all(|(i, e)| !elements[..i].contains(e)),
                "invalid affinity on {}",
                row.name
            );
        }

        let phase = match property {
            Program(t, ops) => {
                assert!(!ops.is_empty(), "empty hook on {}", row.name);
                t
            }
            _ => continue,
        };
        assert!(
            phases.insert(*phase),
            "duplicate {phase:?} hook on {}",
            row.name
        );
    }
}

pub(crate) fn bind(cards: &mut [Card], canonical: bool) {
    let mut rows = HashMap::new();
    let mut legacy = crate::compact::records();
    for row in crate::dsl::cards::ALL.iter().flat_map(|group| group.iter()) {
        validate(row);
        assert!(
            rows.insert(row.name, row).is_none(),
            "duplicate DSL printing {}",
            row.name
        );
    }
    for card in cards {
        let Some(row) = rows.remove(card.name.as_str()) else {
            assert!(!canonical, "missing DSL printing {}", card.name);
            continue;
        };
        if canonical {
            assert_eq!(row.kind, card.kind, "wrong card family for {}", card.name);
            assert!(
                card.script.is_null(),
                "unexpected imported script on {}",
                card.name
            );
        }
        if card.script.is_null() {
            card.properties = row.properties;
            card.compact = legacy.remove(row.name).unwrap_or_default();
            if let crate::compact::Legacy::Summary(phase, _) = card.compact {
                assert!(
                    !row.properties
                        .iter()
                        .any(|p| matches!(p,Property::Program(t,_) if *t==phase)),
                    "legacy summary conflicts with program on {}",
                    row.name
                );
            }
        }
    }
    if canonical {
        assert!(legacy.is_empty(), "unknown legacy rows");
        assert!(rows.is_empty(), "unused DSL printings: {:?}", rows.keys());
    }
}

#[cfg(test)]
mod tests {
    use super::{Property::*, *};

    #[test]
    fn reject_contradictory_printings_before_lowering() {
        let invalid: &[&'static [Property]] = &[
            &[SummonUnderwater, SummonUnderground],
            &[Target(super::Target::Site), Target(super::Target::Unit)],
            &[Provides(&[Element::Air, Element::Air])],
            &[Program(Timing::Cast, &[])],
            &[
                Program(Timing::Genesis, &[Operand::DestroySite]),
                Program(Timing::Genesis, &[Operand::KillUnit]),
            ],
        ];
        for properties in invalid {
            let row = Row {
                name: "Fixture",
                kind: "Minion",
                properties,
            };
            assert!(
                std::panic::catch_unwind(|| validate(&row)).is_err(),
                "{properties:?}"
            );
        }
    }
}
