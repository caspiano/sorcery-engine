//! Canonical selectors for DSL declarations. These are snapshots of the reviewed
//! catalogue, independent of any alternate input used for composition tests.
use crate::Card;
use std::fmt::Write;

#[allow(non_snake_case, dead_code)]
mod entries {
    include!("../../cards/printed.rs");
}
pub(crate) use entries::*;

pub(crate) fn symbol(name: &str) -> String {
    let mut result = String::new();
    let mut capital = true;
    for ch in name.chars() {
        if ch == '\'' || ch == '’' {
            continue;
        }
        if !ch.is_alphanumeric() {
            capital = true;
        } else if capital {
            if result.is_empty() && ch.is_numeric() {
                result.push('_');
            }
            result.extend(ch.to_uppercase());
            capital = false;
        } else {
            result.push(ch);
        }
    }
    result
}

pub(crate) fn snapshot(cards: &[Card]) -> String {
    let mut names = std::collections::BTreeMap::new();
    let mut output =
        String::from("// @generated from cards/catalogue.json by codegen --refresh-printings\n");
    for card in cards {
        let id = symbol(&card.name);
        assert!(!id.is_empty() && id != "Self", "invalid printing symbol for {:?}", card.name);
        if let Some(previous) = names.insert(id.clone(), card.name.as_str()) {
            panic!("duplicate printing symbol {id} for {previous:?} and {:?}", card.name);
        }
        writeln!(output, "pub mod {id} {{").unwrap();
        writeln!(output, "    pub const NAME: &str = {:?};", card.name).unwrap();
        writeln!(output, "    pub const TEXT: &str = {:?};", card.text).unwrap();
        if card.text.contains('\n') {
            for (i, line) in card
                .text
                .lines()
                .filter(|line| !line.is_empty())
                .enumerate()
            {
                writeln!(output, "    pub const LINE_{}: &str = {line:?};", i + 1).unwrap();
            }
        }
        output.push_str("}\n");
    }
    output
}

#[test]
#[should_panic(expected = "duplicate printing symbol FirstLight for \"First-Light\" and \"First Light\"")]
fn normalized_symbols_report_both_printings() {
    let mut cards = crate::catalogue();
    cards[0].name = "First-Light".into();
    cards[1].name = "First Light".into();
    snapshot(&cards[..2]);
}

#[test]
#[should_panic(expected = "invalid printing symbol")]
fn reserved_symbol_cannot_be_written_to_the_snapshot() {
    let mut cards = crate::catalogue();
    cards[0].name = "Self".into();
    snapshot(&cards[..1]);
}
