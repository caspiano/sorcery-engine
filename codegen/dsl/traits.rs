//! Join intrinsic printing properties before text-based rule composition. Only
//! the import boundary uses names. Subsequent dispatch works on the bound data.
use crate::Card;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Element {
    Air,
    Earth,
    Fire,
    Water,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Property {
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
}
pub(crate) struct Row {
    pub(super) printed: &'static str,
    pub(super) header: &'static [&'static str],
    pub(crate) mode: super::cards::Mode,
    pub(crate) registrations: &'static [super::cards::Tag],
    pub(crate) keywords: &'static [super::cards::PrintedKeyword],
    pub name: &'static str,
    pub kind: &'static str,
    pub properties: &'static [Property],
}

impl Card {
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
    for (index, property) in row.properties.iter().enumerate() {
        use Property::*;
        let previous = &row.properties[..index];
        assert!(
            !previous.iter().any(|other| std::mem::discriminant(property)
                == std::mem::discriminant(other)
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
        if !canonical && row.kind != card.kind {
            continue;
        }
        if canonical {
            row.check_header(&card.text);
            row.check_keywords(&card.keywords);
            assert_eq!(row.kind, card.kind, "wrong card family for {}", card.name);
            assert!(
                card.script.is_null(),
                "unexpected imported script on {}",
                card.name
            );
        }
        if card.script.is_null() {
            card.properties = row.properties;
            card.compact = legacy
                .remove(row.name)
                .unwrap_or_else(|| crate::compact::Legacy::for_row(row));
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
    fn alternate_printing_corrections_require_both_name_and_kind() {
        let mut card: Card = serde_json::from_value(serde_json::json!({
            "name": "Skeleton", "type": "Site", "text": "Changed.", "keywords": {}
        })).unwrap();
        bind(std::slice::from_mut(&mut card), false);
        assert!(card.properties.is_empty());
        assert!(!crate::declarations::token(&card));
        card.kind = "Minion".into();
        bind(std::slice::from_mut(&mut card), false);
        assert!(card.has(CantDefend));
        assert!(crate::declarations::token(&card));
    }

    #[test]
    fn reject_contradictory_printings_before_lowering() {
        let invalid: &[&'static [Property]] = &[
            &[SummonUnderwater, SummonUnderground],
            &[CantDrop, CantDrop],
            &[Provides(&[Element::Air, Element::Air])],
        ];
        for properties in invalid {
            let row = Row {
                name: "Fixture",
                printed: "",
                registrations: &[],
                header: &[],
                keywords: &[],
                mode: crate::dsl::cards::Mode::Body,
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
