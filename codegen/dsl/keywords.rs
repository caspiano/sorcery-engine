//! Typed printing assertions. The runtime and analysis still share the catalogue
//! keyword mask. Check the full structured input once before canonical binding.
use super::Row;
use crate::dsl::traits::Element;
use serde_json::Value;

#[derive(Clone, Copy, Debug)]
pub(crate) enum PrintedKeyword {
    Airborne,
    Burrowing,
    Charge,
    Immobile,
    Landbound,
    Lethal,
    Stealth,
    Submerge,
    Voidwalk,
    Ward,
    Waterbound,
    Movement(u8),
    Ranged(u8),
    Lance(u8),
    Spellcaster,
    ElementalSpellcaster(&'static [Element]),
    NonOrdinarySpellcaster,
}

fn element_name(element: &Element) -> &'static str {
    match element {
        Element::Air => "air",
        Element::Earth => "earth",
        Element::Fire => "fire",
        Element::Water => "water",
    }
}

impl Row {
    pub(crate) fn check_keywords(&self, printed: &Value) {
        use PrintedKeyword::*;
        let mut expected = serde_json::Map::new();
        for &keyword in self.keywords {
            let (key, value) = match keyword {
                Airborne => ("airborne", Value::Bool(true)),
                Burrowing => ("burrowing", Value::Bool(true)),
                Charge => ("charge", Value::Bool(true)),
                Immobile => ("immobile", Value::Bool(true)),
                Landbound => ("landbound", Value::Bool(true)),
                Lethal => ("lethal", Value::Bool(true)),
                Stealth => ("stealth", Value::Bool(true)),
                Submerge => ("submerge", Value::Bool(true)),
                Voidwalk => ("voidwalk", Value::Bool(true)),
                Ward => ("ward", Value::Bool(true)),
                Waterbound => ("waterbound", Value::Bool(true)),
                Movement(n) => ("movement", n.into()),
                Ranged(n) => ("ranged", n.into()),
                Lance(n) => {
                    expected.insert("lanceCount".into(), n.into());
                    ("lance", Value::Bool(true))
                }
                Spellcaster => ("spellcaster", Value::Bool(true)),
                ElementalSpellcaster(elements) => {
                    match elements {
                        [] => panic!("{} empty spellcaster restriction", self.name),
                        [element] => {
                            expected
                                .insert("spellcasterElement".into(), element_name(element).into());
                        }
                        _ => {
                            expected.insert(
                                "spellcasterElements".into(),
                                elements.iter().map(element_name).collect(),
                            );
                        }
                    }
                    ("spellcaster", Value::Bool(true))
                }
                NonOrdinarySpellcaster => {
                    expected.insert("spellcasterExcludeRarity".into(), "Ordinary".into());
                    ("spellcaster", Value::Bool(true))
                }
            };
            assert!(
                expected.insert(key.into(), value).is_none(),
                "{} duplicate keyword {key}",
                self.name
            );
        }
        assert_eq!(
            &Value::Object(expected),
            printed,
            "{} keyword drift",
            self.name
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::Mode;
    use super::*;
    use PrintedKeyword::*;
    use serde_json::json;

    fn fixture(keywords: &'static [PrintedKeyword]) -> Row {
        Row {
            name: "Fixture",
            kind: "Minion",
            keywords,
            header: &[],
            printed: "",
            registrations: &[],
            mode: Mode::Body,
            properties: &[],
        }
    }

    #[test]
    #[should_panic(expected = "Fixture duplicate keyword ward")]
    fn reject_duplicate_keywords() {
        fixture(&[Ward, Ward]).check_keywords(&json!({"ward":true}));
    }

    #[test]
    #[should_panic(expected = "Fixture keyword drift")]
    fn reject_omitted_keywords() {
        fixture(&[Airborne]).check_keywords(&json!({"airborne":true,"ward":true}));
    }

    #[test]
    #[should_panic(expected = "Fixture keyword drift")]
    fn reject_wrong_lance_count() {
        fixture(&[Lance(1)]).check_keywords(&json!({"lance":true,"lanceCount":3}));
    }
}
