use super::Card;
use super::prevention_ops::{PrintedPrevention, PrintedPrevention::*, UnitDamageFilter::*};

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

use crate::dsl::{cards,printed::{avatar,artifact,minion}};
const PRINTED: &[(&str, &str, Policy)] = &[
    cards::AskelonPhoenix!(prevent),
    cards::DrumsOfDoom!(prevent),
    cards::Excalibur!(prevent),
    cards::FourberieKnot!(prevent),
    cards::GoswhitHelmet!(prevent),
    cards::IgnisRex!(prevent),
    cards::Ironclad!(prevent),
    cards::LavaSalamander!(prevent),
    cards::PlateOfTheWhale!(prevent),
    cards::RimlandNomads!(prevent),
    cards::Shellycoat!(prevent),
    cards::ShieldMaidens!(prevent),
    cards::SirGalahad!(prevent),
    cards::SirPriamus!(prevent),
    cards::SirianTemplar!(prevent),
    cards::SlingPixies!(prevent),
    cards::TheFaerieQueene!(prevent),
    cards::TragedyWorrywart!(prevent),
    cards::TuftedTurtles!(prevent),
    cards::YourkeCrossbowmen!(prevent),
];

pub(super) fn bind(kind: &str, text: &str) -> Option<Policy> {
    let text = text.trim_end_matches('.');
    if let Some((_,_,policy)) = PRINTED.iter().find(|(ty,line,_)| *ty==kind && line.trim_end_matches('.')==text) {
        return Some(*policy);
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
            if let Some(n) = number(
                "If Askelon Phoenix would take fire damage, it gains +",
                " power this turn instead",
            ) {
                return Some(FireToTurnPower(n.try_into().ok()?));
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

pub(super) fn projection(kind: &str, text: &str) -> Option<(String, &'static str)> {
    let policy = bind(kind, text)?;
    Some((format!("{policy:?}"), policy.method()))
}

pub(super) fn policies(c: &Card) -> impl Iterator<Item = Policy> + '_ {
    c.text
        .lines()
        .flat_map(|line| line.split(". "))
        .filter_map(move |line| {
            bind(&c.kind, line).or_else(|| bind(&c.kind, line.rsplit_once(", ")?.1))
        })
}
pub fn damage_prevention(cards: &[Card]) -> String {
    use std::fmt::Write;
    let mut out = String::from(
        "// @generated by sorcery-codegen — do not edit manually.\nuse crate::cards::CardId;\n",
    );
    out.push_str(include_str!("prevention_ops.rs"));
    out.push_str("use UnitDamageFilter::*;\n");
    let rules: Vec<_> = cards
        .iter()
        .map(|c| policies(c).collect::<Vec<_>>())
        .collect();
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
        for (id, entries) in rules.iter().enumerate() {
            let mut hits = entries.iter().filter(|rule| rule.method() == method);
            if let Some(rule) = hits.next() {
                assert!(
                    hits.next().is_none(),
                    "ambiguous {method} on {}",
                    cards[id].name
                );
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
        assert_eq!(bind(kind, text).unwrap().expression(), expected);
        assert!(bind("Magic", text).is_none());
    }
}

pub(super) fn reduction(c: &Card, method: &str) -> Option<(bool, Option<i16>, String)> {
    let p = policies(c).find(|p| p.method() == method)?;
    let (near, n) = match p {
        Unit(Reduce(n)) => (false, Some(n)),
        Unit(ReduceNearbyAllied(n)) => (true, Some(n)),
        Unit(NearbyImmuneToMagic | NearbyAlliesImmuneToUnits { .. }) => (true, None),
        Unit(_)
        | ReturnToPreventStrike
        | FirstAbove(_)
        | BearerAllElements
        | BearerAgainstPower(_) => (false, None),
        _ => return None,
    };
    Some((near, n, format!("{p:?}")))
}
