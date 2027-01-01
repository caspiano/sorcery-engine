//! Check public decision names and guard the boundary with printed ability slots.
use crate::{
    files::{read, walk},
    tables::Action,
};
use anyhow::{Context, Result, bail, ensure};
use regex::Regex;
use std::{collections::HashSet, path::Path, sync::LazyLock};

/// Some printed names also describe game operations. Review the specific
/// public spelling so a future card-prefixed variant still gets checked.
const MECHANICS: &[&str] = &[
    "ClaimTreasure",
    "Displace",
    "DisplaceTarget",
    "FloodAndTeleport",
    "ShrinkAvatar",
    "Spirit",
    "Swap",
    "SwapSites",
    "SwapTarget",
    "Teleport",
    "TeleportFootprint",
];

/// These historical abbreviations omit part of the catalogue title.
const ABBREVIATIONS: &[&str] = &[
    "VaultDraw",
    "OrbCopy",
    "RackStretch",
    "CagePlacement",
    "Maelstrom",
    "ChooseDetonation",
    "Cradle",
];

/// The variants of an enum whose body starts the text.
fn variants(text: &str) -> Vec<&str> {
    static VARIANT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^    ([A-Z]\w*)").unwrap());
    let body = text.split_once("\n}").map_or(text, |(body, _)| body);
    VARIANT
        .captures_iter(body)
        .map(|found| found.get(1).unwrap().as_str())
        .collect()
}

fn names_in(text: &str) -> Vec<&str> {
    static TYPE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?m)^pub (enum|struct) (\w+)").unwrap());
    let mut names = Vec::new();
    for found in TYPE.captures_iter(text) {
        names.push(found.get(2).unwrap().as_str());
        if &found[1] == "enum" {
            names.extend(variants(&text[found.get(0).unwrap().end()..]));
        }
    }
    names
}

fn normalize(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        .collect()
}

fn check_names<'a>(
    titles: impl IntoIterator<Item = &'a str>,
    path: &str,
    text: &str,
) -> Result<()> {
    static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new("[A-Z][a-z0-9]*").unwrap());
    let titles: HashSet<String> = titles.into_iter().map(normalize).collect();
    for identifier in names_in(text) {
        if MECHANICS.contains(&identifier) {
            continue;
        }
        let words: Vec<_> = WORD
            .find_iter(identifier)
            .map(|word| word.as_str())
            .collect();
        let named = (0..words.len()).any(|from| {
            (from + 1..=words.len())
                .any(|to| titles.contains(&normalize(&words[from..to].concat())))
        });
        ensure!(
            !named && !ABBREVIATIONS.iter().any(|part| identifier.contains(part)),
            "Card-specific public decision {path}: {identifier}"
        );
    }
    Ok(())
}

fn check_bindings(path: &str, text: &str) -> Result<()> {
    static NUMERIC: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\bconst\s+[A-Z0-9_]+_ABILITY\s*:\s*u8\b").unwrap());
    static PRINTED: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"Activation::Printed\s*\{([^{}]*)\}").unwrap());
    static ENCODED: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\bslot:\s*(?:0x|\d{2,}|\w+_ABILITY\b)").unwrap());
    static NON_TARGET: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"target_sq:\s*Some\((?:owner\b|dir_index\()|target_unit:\s*Some\((?:hand_idx|idx|index)\b",
        )
        .unwrap()
    });
    if NUMERIC.is_match(text) {
        bail!("Numeric ability identifier in {path}");
    }
    for fields in PRINTED.captures_iter(text) {
        if ENCODED.is_match(&fields[1]) {
            bail!("Encoded activation slot in {path}");
        }
        if NON_TARGET.is_match(&fields[1]) {
            bail!("Non-target in a printed target field in {path}");
        }
    }
    Ok(())
}

pub fn check_decisions(root: &Path, titles: &[&str], inventory: &[Action]) -> Result<()> {
    let src = root.join("src");
    let types = read(src.join("actions/types.rs"))?;
    let (_, body) = types
        .split_once("pub enum Action {")
        .context("Missing the public action enum")?;
    ensure!(
        variants(body)
            .into_iter()
            .eq(inventory.iter().map(|row| row.variant.as_str())),
        "Update the public action inventory in spec/actions.tsv"
    );

    for name in [
        "actions/types.rs",
        "actions/order.rs",
        "damage/prevention.rs",
        "damage/redirect.rs",
        "session/offers.rs",
    ] {
        check_names(titles.iter().copied(), name, &read(src.join(name))?)?;
    }
    for path in walk(&src)? {
        let name = path.strip_prefix(root)?;
        let generated = name
            .components()
            .any(|part| part.as_os_str() == "generated");
        if path.extension().is_some_and(|extension| extension == "rs") && !generated {
            check_bindings(&name.display().to_string(), &read(&path)?)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_names_are_detected_even_on_new_typed_payloads() {
        let cards = ["Frost Weaver", "Flood", "Teleport", "Pond"];
        let good = "pub enum Choice {\n    FloodAndTeleport,\n    RespondToRip,\n}";
        check_names(cards, "good", good).unwrap();
        for name in [
            "ChooseFrostWeaverTarget",
            "SpareFloodMinion",
            "OrderVaultDraw",
        ] {
            let text = format!("pub enum Mode {{\n    {name},\n}}");
            let error = check_names(cards, "broken", &text).unwrap_err().to_string();
            assert!(error.contains(name), "{error}");
        }
    }

    #[test]
    fn spatial_fields_cannot_be_used_for_legacy_cost_encodings() {
        check_bindings(
            "ok",
            "Activation::Printed { slot: 0, target_sq: Some(sq), target_unit: Some(id) }",
        )
        .unwrap();
        for text in [
            "pub(crate) const TOSS_ABILITY: u8 = 161;",
            "Activation::Printed { slot: 0xA1, .. }",
            "Activation::Printed { slot: 161, .. }",
            "Activation::Printed { slot: 0, target_sq: Some(owner), .. }",
            "Activation::Printed { slot: 0, target_unit: Some(hand_idx as u16), .. }",
        ] {
            check_bindings("broken", text).expect_err(text);
        }
    }
}
