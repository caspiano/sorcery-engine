use crate::{Card, declarations::Target};
use std::fmt::Write;
#[allow(dead_code)]
pub(super) mod ops {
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
use ops::{At::*, Below::*, Caster, Caster::*, Grant::*, Rule, Rule::*, Token::*, Victims::*};
#[path = "dsl/families/targeted.rs"]
mod targeted_rules;
use targeted_rules::RULES;
/// Targeted instructions are either a single cast or a permission
/// paragraph followed by its effect. Both consumers use this boundary.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    Cast,
    Permission,
    Effect,
}

pub(super) fn part(c: &Card, key: &str) -> Option<Part> {
    match (c.text.split_once("\n\n"), key) {
        (None, "Cast/0") => Some(Part::Cast),
        (Some(_), "Cast/0") => Some(Part::Permission),
        (Some((_, effect)), "Cast/1") if !effect.contains("\n\n") => Some(Part::Effect),
        _ => None,
    }
}

pub(crate) fn bind(c: &Card) -> Option<(Target, Caster, Rule)> {
    if c.kind != "Magic" {
        return None;
    }
    RULES
        .iter()
        .find_map(|&(text, t, caster, rule)| (text == c.text).then_some((t, caster, rule)))
}
/// Derive the excluded tribe from the destruction operation itself.
pub(crate) fn other_minion(c: &Card) -> String {
    let Some((Target::OtherMinion, _, KillTribeAndTarget { tribe })) = bind(c) else {
        panic!("additional victim requires a tribe effect");
    };
    format!("OtherMinion {{ excluded: crate::generated_rule_permissions::targeted::Victims::{tribe:?}.mask() }}")
}

pub(super) fn emit(out: &mut String, cards: &[Card]) {
    out.push_str("pub(crate) mod targeted {\n");
    out.push_str("use crate::cards::CardId as Token;\nuse super::named::{Frog, FootSoldier as Soldier, Skeleton as Bone, ElthamTownsfolk as Eltham, SeravaTownsfolk as Serava};\n");
    out.push_str(include_str!("targeted_ops.rs"));
    out.push_str("use self::{Caster::*, Below::*, Grant::*, At::*, Victims::*, Rule::*};\nimpl crate::cards::CardId { pub(crate) fn targeted(self)->Option<(Caster,Rule)>{match self.0 {\n");
    for (id, c) in cards.iter().enumerate() {
        if let Some((_, caster, rule)) = bind(c) {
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
    for &(text, target, caster, rule) in RULES {
        let mut c: Card = serde_json::from_value(serde_json::json!({
            "name":"Renamed", "type":"Magic", "text":text, "keywords":{}, "script":{}
        }))
        .unwrap();
        assert_eq!(bind(&c), Some((target, caster, rule)));
        let mut generated = String::new();
        emit(&mut generated, std::slice::from_ref(&c));
        assert!(generated.contains(&format!("{rule:?}")));
        let (meaning, _, _, status) = super::declared_rule_projection(&c, text).unwrap();
        assert_eq!(status, "typed");
        assert!(meaning.contains(&format!("{rule:?}")));
        if let Some((first, second)) = text.split_once("\n\n") {
            let permission = super::declared_rule_projection(&c, first).unwrap().0;
            let effect = super::declared_rule_projection(&c, second).unwrap().0;
            assert!(permission.contains(&format!("{caster:?}")));
            assert!(!permission.contains(&format!("{rule:?}")));
            assert!(effect.contains(&format!("{rule:?}")));
            assert!(!effect.contains(&format!("{caster:?}")));
        } else {
            assert!(part(&c, "Cast/1").is_none());
        }
        c.kind = "Site".into();
        assert!(bind(&c).is_none());
    }
}
