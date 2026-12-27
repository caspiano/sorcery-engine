use super::{Bound, Slots};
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

pub(crate) type Plan = (Option<Selection<Target>>, MagicRule);

impl Slots {
    pub(crate) fn magic(&self) -> Option<Plan> {
        self.sources.iter().find_map(|(_, rule)| match rule {
            Bound::Magic(plan) => Some(*plan),
            _ => None,
        })
    }
}

pub(super) fn bind(c: &Card) -> Option<Plan> {
    if c.kind != "Magic" {
        return None;
    }
    let mut matches = RULES.iter().filter(|(text, _, _)| c.text == *text);
    let &(_, target, rule) = matches.next()?;
    assert!(matches.next().is_none(), "ambiguous Magic on {}", c.name);
    Some((target, rule))
}
/// A site Ward protects its locations as well as the site itself.
/// The selector is the single source for code generation and effect analysis.
pub(super) fn targets_ground(selector: Option<Selection<Target>>) -> bool {
    matches!(
        selector,
        Some(Selection::Target(
            Target::WaterSite
                | Target::Boil
                | Target::Extinguish
                | Target::NearbySite
                | Target::LocationWithinTwoSteps
                | Target::Incinerate
        ))
    )
}

pub(super) fn emit(out: &mut String, cards: &[Card], slots: &[Slots]) {
    out.push_str("pub(crate) mod magic {\n");
    out.push_str(
        "use crate::cards::CardId as MagicToken;\nuse super::named::{FootSoldier, Skeleton};\n",
    );
    out.push_str(include_str!("magic_ops.rs"));
    out.push_str("use self::{MagicRule::*, Tribe::*, Sites::*, DamageArea::*, Prelude::*};\nimpl crate::cards::CardId { pub(crate) fn magic_rule(self) -> Option<MagicRule> { match self.0 {\n");
    for (id, c) in cards.iter().enumerate() {
        if let Some((_, rule)) = slots[id].magic() {
            writeln!(out, "    {id} => Some({rule:?}), // {}", c.name).unwrap();
        }
    }
    out.push_str("    _ => None,\n} }\n");
    out.push_str("pub(crate) fn magic_targets_ground(self) -> bool { match self.0 {\n");
    for (id, c) in cards.iter().enumerate() {
        if let Some((selector, _)) = slots[id].magic()
            && targets_ground(selector)
        {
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
        let cards = std::slice::from_ref(&c);
        let slots = super::bind_cards(cards);
        emit(&mut generated, cards, &slots);
        assert!(generated.contains(&format!("{rule:?}")));
        let row = super::Clause {
            card: &c.name,
            hook: "Cast",
            ordinal: "0",
            clause: text,
            route: "Native",
            ..Default::default()
        };
        let super::Projection { pilot: report, rows: effects, .. } = super::project(cards, &slots, [row], &[], &[Default::default()]);
        assert!(report.contains(&format!("{rule:?}")));
        assert_eq!(effects[0].binding, "magic_rule");
        c.kind = "Site".into();
        assert!(bind(&c).is_none());
    }
}
