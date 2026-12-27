//! Lower zone declarations into the existing engine plans.
use super::Slots;
use std::fmt::Write;
#[path = "delayed_ops.rs"]
pub(super) mod ops;
use ops::{MayWake, SearchFilter::*, SearchToHand, SleepUntilHurt, Sleeper::*};

use crate::dsl::vocabulary::{
    Allied, Asleep, BottomRest, Hurt, Is, Look, May, Selected, SleepRule, StartOfYourNextTurn,
    ToHand, UnitKind, Wake,
};

pub(super) const fn lower_look(rule: &BottomRest) -> u8 {
    let BottomRest(ToHand(Look(window))) = rule;
    assert!(*window > 0, "look requires a nonempty window");
    *window
}

fn lower(rule: &SleepRule) -> SleepUntilHurt {
    let Hurt = rule.effect.until;
    let choose = match rule.target {
        Allied(UnitKind::Spellcaster) => AlliedSpellcaster,
        Allied(UnitKind::Minion) => AlliedMinion,
    };
    let next_start = rule.effect.on_applied.as_ref().map(
        |May(StartOfYourNextTurn, Is(Selected, Asleep), Wake(Selected, effect))| MayWake {
            then: effect.as_ref().map(|ToHand(search)| SearchToHand {
                filter: if search.minions_only {
                    MinionOnly
                } else {
                    AnySpell
                },
                shuffle: search.shuffle,
            }),
        },
    );
    SleepUntilHurt { choose, next_start }
}

pub(super) fn bind(line: &str) -> Option<SleepUntilHurt> {
    crate::dsl::printed::unique_match(
        "Magic",
        line,
        crate::dsl::SLEEP_RULES.iter().filter_map(|(text, rule)| (*text == line).then_some((*text, rule))),
    ).map(lower)
}

impl SleepUntilHurt {
    pub(super) fn keys(self) -> &'static [&'static str] {
        match self.next_start {
            None => &["Cast/0"],
            Some(wake) if wake.then.is_some_and(|s| s.shuffle) => {
                &["Cast/0", "StartOfTurn/1", "Cast/2"]
            }
            Some(_) => &["Cast/0", "StartOfTurn/1"],
        }
    }
}
#[test]
fn printed_spell_compiles_to_the_declared_program() {
    let text = crate::dsl::DREAM_QUEST_TEXT;
    assert_eq!(
        bind(text),
        Some(SleepUntilHurt {
            choose: AlliedSpellcaster,
            next_start: Some(MayWake {
                then: Some(SearchToHand {
                    filter: AnySpell,
                    shuffle: true
                })
            })
        })
    );
    assert_eq!(bind(&text.replace("your next turn", "each turn")), None);
    assert_eq!(bind(&format!("{text} Draw a spell.")), None);
}
pub(super) fn emit(out: &mut String, slots: &[Slots]) {
    out.push_str("pub(crate) mod delayed {\n");
    out.push_str(include_str!("delayed_ops.rs"));
    out.push_str("impl crate::cards::CardId { pub(crate) fn delayed_program(self) -> Option<SleepUntilHurt> {\nuse Sleeper::*; use SearchFilter::*; match self.0 {\n");
    for (id, slot) in slots.iter().enumerate() {
        for (_, bound) in &slot.sources {
            if let super::Bound::Delayed(program) = bound {
                writeln!(out, "{id} => Some({program:?}),").unwrap();
            }
        }
    }
    out.push_str("_ => None,\n} } } }\n");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsl::vocabulary::*;

    #[test]
    fn every_reviewed_form_has_a_unique_binding_and_valid_lowering() {
        let mut seen = std::collections::BTreeSet::new();
        for (text, rule) in crate::dsl::LOOK_RULES {
            assert!(seen.insert(text), "ambiguous spell: {text}");
            assert!(lower_look(rule) > 0);
        }
        for (text, rule) in crate::dsl::SLEEP_RULES {
            assert!(seen.insert(text), "ambiguous spell: {text}");
            assert_eq!(bind(text), Some(lower(rule)));
        }
    }

    #[test]
    fn filters_and_shuffle_are_independent_of_printed_text() {
        let pick = search(YourSpellbook)
            .minions()
            .take_one_into(YourHand)
            .shuffle_after_pick();
        let offer = at(StartOfYourNextTurn)
            .when(Selected.is(Asleep))
            .may(wake(Selected).then(pick));
        let rule = spell()
            .choose(Allied(Minion))
            .apply(Sleep.until(Hurt).on_applied(offer));
        let plan = lower(&rule);
        assert_eq!(plan.choose, AlliedMinion);
        assert_eq!(
            plan.search(),
            Some(SearchToHand {
                filter: MinionOnly,
                shuffle: true
            })
        );
        assert_eq!(plan.keys(), &["Cast/0", "StartOfTurn/1", "Cast/2"]);
    }

    #[test]
    fn sleep_without_a_trigger_schedules_nothing() {
        let rule = spell().choose(Allied(Spellcaster)).apply(Sleep.until(Hurt));
        assert_eq!(lower(&rule).next_start, None);
    }

    #[test]
    #[should_panic(expected = "duplicate sleep trigger")]
    fn reject_duplicate_sleep_trigger() {
        let offer = || {
            at(StartOfYourNextTurn)
                .when(Selected.is(Asleep))
                .may(wake(Selected))
        };
        Sleep.until(Hurt).on_applied(offer()).on_applied(offer());
    }

    #[test]
    #[should_panic(expected = "look requires a nonempty window")]
    fn reject_empty_window() {
        lower_look(
            &spell()
                .look(YourSpellbook, 0)
                .take_one_into(YourHand)
                .bottom_rest_in_any_order(),
        );
    }
}
