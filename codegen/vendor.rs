//! Extract candidate operations from vendor hooks. These are evidence for reviewed casts.
use super::operand::*;
use regex::Regex;
use std::sync::LazyLock;
macro_rules! captures {
    ($src:expr,$pattern:literal) => {{
        static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new($pattern).unwrap());
        RE.captures_iter($src)
    }};
}
fn duration(d: Option<regex::Match>) -> Duration {
    if d.is_some_and(|v| v.as_str() == "permanent") {
        Duration::Permanent
    } else {
        Duration::EndOfTurn
    }
}
pub fn extract(src: Option<&str>) -> Hook {
    use Operand::*;
    let Some(src) = src else {
        return Hook::default();
    };
    let mut ops = vec![];
    for m in captures!(src, r"ctx\.dealDamage\s*\(\s*[^,]+,\s*(\d+)\s*\)") {
        ops.push(Damage(m[1].parse().unwrap()))
    }
    for m in captures!(src, r"ctx\.heal\s*\(\s*[^,]+,\s*(\d+)\s*\)") {
        ops.push(Heal(m[1].parse().unwrap()))
    }
    for m in captures!(
        src,
        r#"ctx\.draw(?:Card)?\s*\(\s*[^,]+,\s*['"](spellbook|atlas)['"](?:\s*,\s*(\d+))?"#
    ) {
        let count = if m[0].starts_with("ctx.drawCard") {
            1
        } else if let Some(count) = m.get(2) {
            count.as_str().parse::<u8>().unwrap()
        } else {
            continue;
        };
        ops.push(if &m[1] == "atlas" {
            DrawAtlas(count)
        } else {
            DrawSpellbook(count)
        })
    }
    for m in captures!(src, r"ctx\.gainLife\s*\(\s*([^,]+),\s*(\d+)\s*\)") {
        let n = m[2].parse().unwrap();
        if matches!(m[1].trim(), "ctx.player" | "ctx.controller") {
            ops.push(GainLife(n, Recipient::Controller))
        } else if m[1].contains("1 - ctx.player") {
            ops.push(GainLife(n, Recipient::Opponent))
        } else {
            ops.push(GainLife(n, Recipient::Dynamic))
        }
    }
    for m in captures!(src, r"ctx\.loseLife\s*\(\s*([^,]+),\s*(\d+)\s*\)") {
        let who = if m[1].contains("1 -") || m[1].contains("opp") {
            Recipient::Opponent
        } else {
            Recipient::Controller
        };
        ops.push(LoseLife(m[2].parse().unwrap(), who))
    }
    for m in captures!(src, r#"ctx\.summonToken\s*\(\s*[^,]+,\s*['"]([^'"]+)['"]"#) {
        ops.push(SummonToken(m[1].to_string()))
    }
    for (action, op) in [
        ("kill", KillUnit),
        ("banish", BanishUnit),
        ("bounce", BounceUnit),
        ("tap", TapUnit(Subject::ChosenUnit)),
        ("untap", UntapUnit(Subject::ChosenUnit)),
        ("destroySite", DestroySite),
        ("floodSite", FloodSite),
    ] {
        if src
            .split_once(&format!("ctx.{action}"))
            .is_some_and(|(_, tail)| tail.trim_start().starts_with('('))
        {
            ops.push(op)
        }
    }
    for m in captures!(
        src,
        r#"ctx\.addPower\s*\(\s*[^,]+,\s*(-?\d+)\s*(?:,\s*['"]([^'"]+)['"])?"#
    ) {
        ops.push(ModifyPower(m[1].parse().unwrap(), duration(m.get(2))))
    }
    for m in captures!(
        src,
        r#"ctx\.grantKeyword\s*\(\s*[^,]+,\s*['"]([a-zA-Z]+)['"]\s*(?:,\s*['"]([^'"]+)['"])?"#
    ) {
        let kw = match &m[1] {
            "strikeFirst" => "STRIKE_FIRST".into(),
            s if [
                "airborne",
                "burrowing",
                "submerge",
                "voidwalk",
                "charge",
                "immobile",
                "lethal",
                "stealth",
                "ward",
                "lance",
                "spellcaster",
                "waterbound",
                "landbound",
            ]
            .contains(&s) =>
            {
                s.to_uppercase()
            }
            _ => continue,
        };
        ops.push(GrantKeyword(kw.into(), duration(m.get(2)), Subject::ChosenUnit))
    }
    for m in captures!(
        src,
        r"ctx\.(gainMana|discardRandom)\s*\(\s*([^,]+),\s*(\d+)\s*\)"
    ) {
        let count = m[3].parse::<u8>().unwrap();
        let who = if m[2].contains("1 -") || m[2].contains("opp") {
            Recipient::Opponent
        } else {
            Recipient::Controller
        };
        ops.push(if &m[1] == "gainMana" {
            GainMana(count)
        } else {
            DiscardRandom(count, who)
        })
    }
    Hook {
        incomplete: ops
            .iter()
            .any(|op| matches!(op, GainLife(_, Recipient::Dynamic)))
            || ops.is_empty()
            || has!(src, r"\b(?:ctx\.ask|for|while)\s*\("),
        ops,
    }
}
