use super::Card;
use std::fmt::Write;
#[path = "borrow_ops.rs"]
pub(super) mod ops;
use ops::{Borrow, Borrow::*, Lifetime::*};

#[path = "dsl/families/borrowing.rs"]
mod borrowing_rules;
use borrowing_rules::RULES;
pub(super) fn bind(c: &Card) -> Option<(&'static str, Borrow)> {
    let mut matches = RULES.iter().filter(|(kind, text, _)| {
        c.kind == *kind && c.text.split("\n\n").any(|l| l == *text)
            || (c.kind == *kind && c.text == *text)
    });
    let &(_, text, rule) = matches.next()?;
    assert!(matches.next().is_none(), "overlapping borrowing rules");
    Some((text, rule))
}
pub(super) fn projection(slots: &super::Slots, clause: &str) -> Option<String> {
    let (text, rule) = slots.borrowing?;
    text.contains(clause).then(|| format!("{rule:?}"))
}
pub(super) fn emit(out: &mut String, cards: &[Card], slots: &[super::Slots]) {
    out.push_str("\npub(crate) mod borrowing {\n");
    out.push_str(include_str!("borrow_ops.rs"));
    out.push_str("use self::{Borrow::*,Lifetime::*};\nimpl crate::cards::CardId { pub(crate) fn borrowing(self) -> Option<Borrow> { match self.0 {\n");
    for (id, c) in cards.iter().enumerate() {
        if let Some((_, rule)) = slots[id].borrowing {
            writeln!(out, "    {id} => Some({rule:?}), // {}", c.name).unwrap();
        }
    }
    out.push_str("    _ => None,\n} } }\n}\n");
}

#[test]
fn renamed_instructions_preserve_binding_and_require_the_right_kind() {
    for (kind, text) in RULES.iter().map(|&(kind, text, _)| (kind, text)) {
        let mut card: Card = serde_json::from_value(serde_json::json!({
            "name": "Synthetic", "type": kind, "text": text, "keywords": {}, "script": {}
        }))
        .unwrap();
        let meaning = projection(&super::instructions(&card), text).unwrap();
        card.name = "Another host".into();
        assert_eq!(projection(&super::instructions(&card), text), Some(meaning.clone()));
        let mut out = String::new();
        emit(&mut out, std::slice::from_ref(&card), &[super::instructions(&card)]);
        assert!(out.contains(&format!("0 => Some({meaning})")));
        card.kind = "Magic".into();
        assert!(projection(&super::instructions(&card), text).is_none());
    }
}
