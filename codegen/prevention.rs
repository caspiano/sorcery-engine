use super::prevention_ops::{PrintedPrevention, PrintedPrevention::*, UnitDamageFilter::*};
use super::{Card, Slots};

#[derive(Debug, Copy, Clone)]
pub(super) enum Policy {
    Unit(PrintedPrevention),
    FirstAbove(i16),
    LethalNearby,
    ProtectAlliesFromLethal,
    ReturnToPreventStrike,
    BearerAllElements,
    BearerAgainstPower(i16),
    FireToTurnPower(i8),
}
use Policy::*;

impl Policy {
    pub(super) fn method(self) -> &'static str {
        match self {
            Unit(_) => "printed_prevention",
            FirstAbove(_) => "first_damage_above",
            LethalNearby => "grants_lethal_nearby",
            ProtectAlliesFromLethal => "protects_nearby_from_lethal",
            ReturnToPreventStrike => "returns_to_prevent_strike",
            BearerAllElements => "bearer_immune_with_all_elements",
            BearerAgainstPower(_) => "bearer_immunity_threshold",
            FireToTurnPower(_) => "fire_to_turn_power",
        }
    }
    fn expression(self) -> String {
        match self {
            Unit(rule) => format!("Some(PrintedPrevention::{rule:?})"),
            FirstAbove(n) | BearerAgainstPower(n) => format!("Some({n})"),
            FireToTurnPower(n) => format!("Some({n})"),
            _ => "true".into(),
        }
    }
}

use crate::dsl::cards;
cards::register! {
    PRINTED: (&str, &str, Policy) => prevent;
}

pub(super) fn bind(kind: &str, name: &str, text: &str) -> Option<Policy> {
    let text = text.trim_end_matches('.');
    if let Some(policy) = crate::dsl::printed::unique_match(
        kind,
        text,
        PRINTED.iter().filter_map(|&(ty, line, policy)| {
            (ty == kind && line.trim_end_matches('.') == text).then_some((line, policy))
        }),
    ) {
        return Some(policy);
    }
    // Parameterised variants can also be composed in alternate catalogues.
    let number = |prefix: &str, suffix: &str| {
        text.strip_prefix(prefix)?
            .strip_suffix(suffix)?
            .parse::<i16>()
            .ok()
            .filter(|n| *n > 0)
    };
    Some(match (kind, text) {
        ("Artifact", "Damage dealt to minions nearby is lethal") => LethalNearby,
        (
            "Artifact",
            "If bearer would take strike damage, prevent it and return this helmet to hand",
        ) => ReturnToPreventStrike,
        ("Artifact", "If they have all four, they are also immune to damage") => BearerAllElements,
        ("Artifact", _) => {
            if let Some(n) = number(
                "If it has more than ",
                " power, prevent the first instance of damage it would take each turn",
            ) {
                FirstAbove(n)
            } else {
                BearerAgainstPower(number(
                    "Bearer minion takes no damage from units with ",
                    " or more power, and is also a Faerie",
                )?)
            }
        }
        ("Minion", "Nearby allies are immune to Lethal") => ProtectAlliesFromLethal,
        ("Minion" | "Avatar", _) => {
            // Accept a self-reference or the subject of a copied, reviewed
            // instruction. A sentence about a third party is a different rule.
            const FIRE: &str = " would take fire damage, it gains +";
            if let Some((subject, rest)) = text.strip_prefix("If ").and_then(|s| s.split_once(FIRE)) {
                let reviewed = PRINTED.iter().any(|&(_, line, rule)| {
                    matches!(rule, FireToTurnPower(_))
                        && line.strip_prefix("If ").and_then(|s| s.split_once(FIRE))
                            .is_some_and(|(source, _)| source == subject)
                });
                if subject.is_empty() || !(subject == name || reviewed) {
                    return None;
                }
                let power = rest.strip_suffix(" power this turn instead")?.parse::<i8>().ok()?;
                return (power > 0).then_some(FireToTurnPower(power));
            }
            Unit(match text {
                "Takes no damage from Deserts" => ImmuneToDeserts,
                "Takes no damage from fire spells" => ImmuneToFireMagic,
                "Units nearby take no damage from Magic spells" => NearbyImmuneToMagic,
                "Takes no damage from Demon, Spirit, or Undead minions" => ImmuneToUnits(Tribes),
                "Takes no damage from ranged strikes" => ImmuneToUnits(RangedStrike),
                "Nearby allies take no damage from Demons, Spirits, and Undead" => {
                    NearbyAlliesImmuneToUnits {
                        source: Tribes,
                        faeries_only: false,
                    }
                }
                "The first time Tuft Turtles would take damage each turn, prevent that damage" => {
                    PreventFirstDamageEachTurn
                }
                "Immune to fire damage" => ImmuneToFireDamage,
                _ => {
                    if let Some(n) = number("Takes ", " less damage") {
                        Reduce(n)
                    } else if let Some(n) = number("Nearby allies take ", " less damage") {
                        ReduceNearbyAllied(n)
                    } else if let Some(n) =
                        number("Takes no damage from units with ", " or more power")
                    {
                        ImmuneToUnits(PowerAtLeast(n))
                    } else {
                        NearbyAlliesImmuneToUnits {
                            source: PowerAtLeast(number(
                                "Nearby allied Faeries take no damage from units with ",
                                " or more power",
                            )?),
                            faeries_only: true,
                        }
                    }
                }
            })
        }
        _ => return None,
    })
}

impl Slots {
    pub(super) fn prevention_for(&self, method: &str) -> Option<Policy> {
        self.damage_policies
            .iter()
            .find(|(_, p)| p.method() == method)
            .map(|(_, p)| *p)
    }

    pub(super) fn bind_prevention(&mut self, c: &Card) {
        for sentence in c.text.lines().flat_map(|line| line.split(". ")) {
            let mut text = sentence.trim_end_matches('.');
            let policy = bind(&c.kind, &c.name, text).or_else(|| {
                text = text.rsplit_once(", ")?.1;
                bind(&c.kind, &c.name, text)
            });
            if let Some(policy) = policy {
                let method = policy.method();
                assert!(
                    self.prevention_for(method).is_none(),
                    "ambiguous {method} on {}",
                    c.name
                );
                self.damage_policies.push((text.into(), policy));
            }
        }
    }
}

pub fn damage_prevention(cards: &[Card], slots: &[Slots]) -> String {
    assert_eq!(cards.len(), slots.len());
    use std::fmt::Write;
    let mut out = String::from(
        "// @generated by sorcery-codegen — do not edit manually.\nuse crate::cards::CardId;\n",
    );
    out.push_str(include_str!("prevention_ops.rs"));
    out.push_str("use UnitDamageFilter::*;\n");
    for (example, ty) in [
        (FirstAbove(1), "Option<i16>"),
        (Unit(Reduce(1)), "Option<PrintedPrevention>"),
        (LethalNearby, "bool"),
        (ProtectAlliesFromLethal, "bool"),
        (ReturnToPreventStrike, "bool"),
        (BearerAllElements, "bool"),
        (BearerAgainstPower(1), "Option<i16>"),
        (FireToTurnPower(1), "Option<i8>"),
    ] {
        let method = example.method();
        writeln!(
            out,
            "\npub(super) fn {method}(card: CardId) -> {ty} {{\n    match card.0 {{"
        )
        .unwrap();
        for (id, slot) in slots.iter().enumerate() {
            if let Some(rule) = slot.prevention_for(method) {
                writeln!(
                    out,
                    "        {id} => {}, // {}",
                    rule.expression(),
                    cards[id].name
                )
                .unwrap();
            }
        }
        writeln!(
            out,
            "        _ => {},\n    }}\n}}",
            if ty == "bool" { "false" } else { "None" }
        )
        .unwrap();
    }
    out
}

#[test]
fn thresholds_and_amounts_are_not_fixed_to_the_original_printing() {
    for (kind, text, expected) in [
        (
            "Minion",
            "Nearby allies take 3 less damage.",
            "Some(PrintedPrevention::ReduceNearbyAllied(3))",
        ),
        (
            "Minion",
            "Takes no damage from units with 7 or more power.",
            "Some(PrintedPrevention::ImmuneToUnits(PowerAtLeast(7)))",
        ),
        (
            "Artifact",
            "If it has more than 6 power, prevent the first instance of damage it would take each turn.",
            "Some(6)",
        ),
    ] {
        assert_eq!(bind(kind, "Synthetic", text).unwrap().expression(), expected);
        assert!(bind("Magic", "Synthetic", text).is_none());
    }
}

#[test]
fn fire_replacement_accepts_self_and_copied_subjects_only() {
    let line = "If New Bird would take fire damage, it gains +2 power this turn instead.";
    assert!(matches!(bind("Minion", "New Bird", line), Some(FireToTurnPower(2))));
    assert!(bind("Minion", "Other", line).is_none());
    assert!(bind("Magic", "New Bird", line).is_none());
    let copy = line.replace("New Bird", "Askelon Phoenix");
    assert!(matches!(bind("Minion", "Other", &copy), Some(FireToTurnPower(2))));
    for power in ["0", "-1", "128"] {
        assert!(bind("Minion", "New Bird", &line.replace('2', power)).is_none());
    }
}
