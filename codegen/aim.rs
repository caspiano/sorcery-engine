//! Bind one directional activation per source. The lowered value is shared by
//! the runtime emitter and the occurrence projector.
use super::{
    Bound, Card, Slots,
    core_plans::{
        self,
        ops::{Aim, AimCost, AimEffect, Grid},
    },
};
use std::fmt::Write;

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
    let mut rules = core_plans::AIM
        .iter()
        .filter(|(kind, text, _)| *kind == "Minion" && *text == line);
    let first = rules.next()?.2;
    assert!(
        rules.next().is_none(),
        "ambiguous directional ability: {line}"
    );
    Some(first)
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
        for &(kind, text, plan) in core_plans::AIM {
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
}
