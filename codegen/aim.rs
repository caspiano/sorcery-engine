//! Bind one directional activation per source. The lowered value is shared by
//! the runtime emitter and the occurrence projector.
use super::{
    Bound, Card, Slots,
    core_plans::{
        self,
        ops::{Aim, AimCost, AimEffect, Grid},
    },
};
use crate::dsl::cards::grid;
use AimCost::*;
use std::fmt::Write;

crate::dsl::cards::register! {
    AIM: (&str, &str, Aim) => aim;
}

impl AimCost {
    pub(crate) const fn projectile(self, damage: i16) -> Aim {
        assert!(damage > 0);
        Aim {
            cost: self,
            effect: AimEffect::Projectile(damage),
        }
    }
    pub(crate) const fn volley(self, damage: i16) -> Aim {
        assert!(damage > 0);
        Aim {
            cost: self,
            effect: AimEffect::Volley(damage),
        }
    }
    pub(crate) const fn lethal_area(self, grid: Grid) -> Aim {
        assert!(grid.origin.0 < grid.rows.len());
        let width = grid.rows[grid.origin.0].len();
        assert!(grid.origin.1 < width);
        let mut i = 0;
        while i < grid.rows.len() {
            assert!(grid.rows[i].len() == width);
            i += 1;
        }
        Aim {
            cost: self,
            effect: AimEffect::LethalArea(grid),
        }
    }
}

pub(super) fn bind(line: &str) -> Option<Aim> {
    let mut bound = None;
    for &(kind, printed, mut plan) in AIM {
        if kind != "Minion" {
            continue;
        }
        match &mut plan.effect {
            AimEffect::Projectile(n) | AimEffect::Volley(n) => {
                let Some(value) = crate::dsl::printed::number_in(printed, *n, line) else {
                    continue;
                };
                *n = value
                    .ok()
                    .filter(|n| *n > 0)
                    .unwrap_or_else(|| panic!("review aimed damage: {line}"));
            }
            AimEffect::LethalArea(_) if printed != line => continue,
            AimEffect::LethalArea(_) => {}
        }
        assert!(
            bound.replace(plan).is_none_or(|other| other == plan),
            "ambiguous directional ability: {line}"
        );
    }
    bound
}

pub(super) fn emit(out: &mut String, cards: &[Card], slots: &[Slots]) {
    out.push_str(
        "impl crate::cards::CardId { pub(crate) fn aim(self) -> Option<Aim> { match self.0 {\n",
    );
    for (id, (card, slots)) in cards.iter().zip(slots).enumerate() {
        for (_, source) in &slots.sources {
            let Bound::Aim(Aim { cost, effect }) = source else {
                continue;
            };
            let effect = match effect {
                AimEffect::Projectile(n) => format!("Projectile({n})"),
                AimEffect::Volley(n) => format!("Volley({n})"),
                AimEffect::LethalArea(grid) => {
                    format!("LethalArea({})", core_plans::grid_literal(*grid))
                }
            };
            writeln!(out, "    {id} => Some(Aim {{ cost: AimCost::{cost:?}, effect: AimEffect::{effect} }}), // {}", card.name).unwrap();
        }
    }
    out.push_str("    _ => None,\n} } }\n");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_directional_clause_is_bound_by_its_instruction() {
        let cards = crate::catalogue();
        for &(kind, text, plan) in AIM {
            let mut count = 0;
            for c in cards
                .iter()
                .filter(|c| c.kind == kind && c.text.lines().any(|l| l == text))
            {
                let slots = super::super::bind_cards(std::slice::from_ref(c));
                assert!(
                    slots[0].sources.iter().any(|(_, b)| *b == Bound::Aim(plan)),
                    "{}",
                    c.name
                );
                count += 1;
            }
            assert!(count > 0, "missing directional instruction: {text}");
        }
    }

    #[test]
    #[should_panic(expected = "multiple aimed abilities")]
    fn a_direction_alone_cannot_distinguish_two_aimed_rules_on_one_source() {
        let mut card = crate::catalogue()
            .into_iter()
            .find(|c| c.name == "Sunspear Tribe")
            .unwrap();
        card.text.push('\n');
        card.text.push_str(crate::dsl::book::FlametongueNewt::TEXT);
        super::super::bind_cards(&[card]);
    }

    #[test]
    fn the_granted_instruction_selects_its_cost_independently_of_name_and_order() {
        let mut cards = crate::catalogue();
        for c in cards
            .iter_mut()
            .filter(|c| c.name == "Ghoul" || c.name == "Ogre Goons")
        {
            let text = crate::dsl::book::SunspearTribe::TEXT;
            c.text = if c.name == "Ghoul" {
                format!("Ward\n{text}")
            } else {
                format!("{text}\nWard")
            };
            let [s] = &*super::super::bind_cards(std::slice::from_ref(c)) else {
                unreachable!()
            };
            let Some((_, Bound::Aim(plan))) =
                s.sources.iter().find(|(_, b)| matches!(b, Bound::Aim(_)))
            else {
                panic!("no aim")
            };
            assert_eq!(*plan, AimCost::OncePerGame.projectile(1));
        }
    }

    #[test]
    fn changed_payment_and_damage_reach_both_emitters() {
        use crate::domain::{Change, Event, Op, Resource, Role, emit as event};
        let mut card = crate::catalogue()
            .into_iter()
            .find(|c| c.name == "Cherubim")
            .unwrap();
        card.text = crate::dsl::book::Cherubim::LINE_2.into();
        let cards = std::slice::from_ref(&card);
        let mut bindings = super::super::bind_cards(cards);
        assert_eq!(
            bindings[0].sources,
            [(0, Bound::Aim(AimCost::Tap.projectile(4)))]
        );
        for (cost, amount, payment) in [
            (AimCost::Tap, 4, Resource::Tapped),
            (AimCost::OncePerTurn, 7, Resource::Activation),
        ] {
            bindings[0].sources[0].1 = Bound::Aim(cost.projectile(amount));
            let mut table = String::new();
            emit(&mut table, cards, &bindings);
            assert!(table.contains(&format!(
                "cost: AimCost::{cost:?}, effect: AimEffect::Projectile({amount})"
            )));
            let clause = super::super::Clause {
                card: &card.name,
                hook: "Activated",
                ordinal: "0",
                clause: &card.text,
                route: "Native",
                ..Default::default()
            };
            let crate::catalog::Projection { rows: effects, .. } =
                super::super::project(cards, &bindings, [clause], &[], &[Default::default()]);
            let terms = &effects[0].terms;
            assert!(
                terms
                    .iter()
                    .any(|t| t.op == Op::Write(payment, Change::Set))
            );
            let damage = terms
                .iter()
                .find(|t| t.op == Op::Emit(Event::Damage))
                .unwrap();
            assert_eq!(
                damage.quantity,
                event(Role::Selected, Event::Damage).n(amount).quantity
            );
        }
    }
}
