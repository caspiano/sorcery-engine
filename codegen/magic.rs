use crate::{Card, declarations::Target, dsl::selection::Selection};
use std::fmt::Write;
pub(super) mod ops {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum MagicToken {
        FootSoldier,
        Skeleton,
    }
    include!("magic_ops.rs");
}
use ops::{DamageArea::*, MagicRule, MagicRule::*, MagicToken::*, Prelude::*, Sites::*, Tribe::*};

#[path = "dsl/families/magic.rs"]
mod magic_rules;
use magic_rules::RULES;

pub(crate) fn bind(c: &Card) -> Option<(Option<Selection<Target>>, MagicRule)> {
    if c.kind != "Magic" {
        return None;
    }
    RULES
        .iter()
        .find_map(|&(text, target, rule)| (c.text == text).then_some((target, rule)))
}
/// A site Ward protects its locations as well as the site itself.
/// The selector is the single source for code generation and effect analysis.
pub(super) fn targets_ground(selector: Option<Selection<Target>>) -> bool {
    matches!(
        selector,
        Some(Selection::Target(
            Target::WaterSite | Target::Boil | Target::Extinguish | Target::NearbySite
            | Target::LocationWithinTwoSteps | Target::Incinerate
        ))
    )
}

pub(super) fn emit(out: &mut String, cards: &[Card]) {
    out.push_str("pub(crate) mod magic {\n");
    out.push_str("use crate::cards::CardId as MagicToken;\nuse super::named::{FootSoldier, Skeleton};\n");
    out.push_str(include_str!("magic_ops.rs"));
    out.push_str("use self::{MagicRule::*, Tribe::*, Sites::*, DamageArea::*, Prelude::*};\nimpl crate::cards::CardId { pub(crate) fn magic_rule(self) -> Option<MagicRule> { match self.0 {\n");
    for (id, c) in cards.iter().enumerate() {
        if let Some((_, rule)) = bind(c) {
            writeln!(out, "    {id} => Some({rule:?}), // {}", c.name).unwrap();
        }
    }
    out.push_str("    _ => None,\n} }\n");
    out.push_str("pub(crate) fn magic_targets_ground(self) -> bool { match self.0 {\n");
    for (id, c) in cards.iter().enumerate() {
        if let Some((selector, _)) = bind(c) && targets_ground(selector) {
            writeln!(out, "    {id} => true, // {}", c.name).unwrap();
        }
    }
    out.push_str("    _ => false,\n} } }\n}\n");
}

#[test]
fn renamed_magic_keeps_its_policy_and_rejects_other_card_types() {
    for &(text, target, rule) in RULES {
        let mut c: Card = serde_json::from_value(serde_json::json!({
            "name":"Renamed", "type":"Magic", "text":text, "keywords":{}, "script":{}
        }))
        .unwrap();
        assert_eq!(bind(&c), Some((target, rule)));
        let mut generated = String::new();
        emit(&mut generated, std::slice::from_ref(&c));
        assert!(generated.contains(&format!("{rule:?}")));
        let (meaning, _, _, status) = super::declared_rule_projection(&c, text).unwrap();
        assert_eq!(status, "typed");
        assert!(meaning.contains(&format!("{rule:?}")));
        c.kind = "Site".into();
        assert!(bind(&c).is_none());
    }
}
