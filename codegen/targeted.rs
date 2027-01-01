use super::Slots;
use crate::{Card, declarations::Target, dsl::selection::Selection};
use std::fmt::Write;
#[allow(dead_code)]
pub(crate) mod ops {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Token {
        Frog,
        Soldier,
        Bone,
        Eltham,
        Serava,
    }
    include!("targeted_ops.rs");
}
use ops::{SummonAt::*, Below::*, Caster, Caster::*, KeywordEffect::*, Rule, Rule::*, Token::*, Victims::*};
#[path = "dsl/families/targeted.rs"]
mod targeted_rules;
use targeted_rules::RULES;
pub(crate) type Plan = (Option<Selection<Target>>, Caster, Rule);

/// A separate casting permission contributes facts without executing the effect twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    Cast,
    Permission,
    Effect,
}

impl Part {
    pub(super) fn describe(self, (selection, caster, rule): Plan) -> String {
        let target = Target::of(selection);
        match self {
            Self::Cast => format!("{caster:?} → {target:?} → {rule:?}"),
            Self::Permission => format!("Additional caster: {caster:?}"),
            Self::Effect => format!("{target:?} → {rule:?}"),
        }
    }
}

pub(super) fn bind(c: &Card) -> Option<Plan> {
    super::bind_magic(c, RULES.iter().map(|&(text, target, caster, rule)| (text, (target, caster, rule))))
}
/// Derive the excluded tribe from the destruction operation itself.
pub(crate) fn other_minion(plan: Option<Plan>) -> String {
    let Some((Some(Selection::Target(Target::OtherMinion)), _, KillTribeAndTarget { tribe })) = plan else {
        panic!("additional victim requires a tribe effect");
    };
    format!(
        "OtherMinion {{ excluded: crate::generated_rule_permissions::targeted::Victims::{tribe:?}.mask() }}"
    )
}

pub(super) fn emit(out: &mut String, cards: &[Card], slots: &[Slots]) {
    out.push_str("pub(crate) mod targeted {\n");
    out.push_str("use crate::cards::CardId as Token;\nuse super::named::{Frog, FootSoldier as Soldier, Skeleton as Bone, ElthamTownsfolk as Eltham, SeravaTownsfolk as Serava};\n");
    out.push_str(include_str!("targeted_ops.rs"));
    out.push_str("use self::{Caster::*, Below::*, KeywordEffect::*, SummonAt::*, Victims::*, Rule::*};\nimpl crate::cards::CardId { pub(crate) fn targeted(self)->Option<(Caster,Rule)>{match self.0 {\n");
    for (id, c) in cards.iter().enumerate() {
        if let Some((_, caster, rule)) = slots[id].targeted() {
            writeln!(
                out,
                "    {id} => Some(({caster:?}, {rule:?})), // {}",
                c.name
            )
            .unwrap();
        }
    }
    out.push_str("_ => None,\n} } }\n}\n");
}

#[test]
fn renamed_magic_keeps_its_policy_and_rejects_other_card_types() {
    for &(text, selection, caster, rule) in RULES {
        let target = Target::of(selection);
        let mut c = crate::fixture_card("Renamed", "Magic", text);
        assert_eq!(bind(&c), Some((selection, caster, rule)));
        let (generated, slots) = super::check_magic_emission(&c, rule, emit);
        let cards = std::slice::from_ref(&c);
        let rows = text
            .split("\n\n")
            .zip(["0", "1"])
            .map(|(clause, ordinal)| super::Clause {
                card: &c.name,
                hook: "Cast",
                ordinal,
                clause,
                route: "Native",
                ..Default::default()
            });
        let super::Projection { pilot: report, rows: effects, .. } = super::project(cards, &slots, rows, &[], &[Default::default()]);
        assert_eq!(effects.len(), text.split("\n\n").count());
        let mut lines = report.lines().skip(1);
        if effects.len() == 2 {
            let permission = lines.next().unwrap();
            assert!(permission.contains(&format!("Additional caster: {caster:?}")));
            assert!(!permission.contains(&format!("{rule:?}")));
        }
        assert!(
            lines
                .next()
                .unwrap()
                .contains(&format!("{target:?} → {rule:?}"))
        );
        assert_eq!(generated.matches("0 => Some((").count(), 1);
        c.kind = "Site".into();
        assert!(bind(&c).is_none());
    }
}
