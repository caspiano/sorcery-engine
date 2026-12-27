//! One executable rule can be cited by several printed occurrences. Keep
//! invocation, continuation and ledger identity independent of source lines.
use super::{Bound, Card, Clause, Slots, prevention};
use crate::declarations::resolutions::DEFINITIONS;
use crate::domain::{Ability, Branch, EffectSummary, Event, Op, Role, Term};
use crate::dsl::printed::{DeckRule, NamedPermission};
use serde::Serialize;
use std::{borrow::Cow, collections::BTreeSet};

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(tag = "family")]
pub(crate) enum Rule {
    Activated {
        #[serde(skip_serializing_if = "Option::is_none")]
        event: Option<Event>,
    },
    Passive,
    Cast,
    Triggered {
        #[serde(skip_serializing_if = "Option::is_none")]
        event: Option<Event>,
        shared_deathrite: bool,
    },
    Replacement,
    Policy {
        #[serde(skip_serializing_if = "Option::is_none")]
        deck: Option<DeckRule>,
    },
    Custom {
        handler: Handler,
        #[serde(skip_serializing_if = "Option::is_none")]
        event: Option<Event>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub(crate) enum Handler {
    Permission(NamedPermission),
    Companion,
}

impl Handler {
    pub(crate) fn binding(self) -> &'static str {
        match self {
            Self::Permission(p) => p.binding(),
            Self::Companion => "companion_rule",
        }
    }

    pub(crate) fn reason(self) -> &'static str {
        match self {
            Self::Permission(p) => p.reason(),
            Self::Companion => {
                "One two-sided avatar links the first site action, two distinct companions, a flip and an entry trigger."
            }
        }
    }
}

// The registrations supply the expected owners independently of the report.
// Missing all occurrences of a handler must fail as surely as losing one.
pub(crate) fn exceptions() -> Vec<(&'static str, Handler, &'static [&'static str])> {
    let mut expected: Vec<(_, _, &[_])> = crate::declarations::RULE_PERMISSIONS
        .iter()
        .map(|&(_, name, _, rule)| (name, Handler::Permission(rule), &[][..]))
        .collect();
    for &(kind, text, keys, _) in super::core_plans::COMPANION_RULE.rows {
        let crate::dsl::printed::Evidence::Explicit(keys) = keys else {
            panic!("companion rules need explicit occurrences for {kind} {text:?}");
        };
        let owners = crate::dsl::printed::owners(kind, text);
        assert!(!owners.is_empty(), "missing owner of {kind} companion rule");
        expected.extend(
            owners
                .into_iter()
                .map(|name| (name, Handler::Companion, keys)),
        );
    }
    expected
}

impl NamedPermission {
    pub(crate) fn binding(self) -> &'static str {
        match self {
            Self::ImmutableSite => "site_board_rule",
            Self::ProtectOwnSite => "protects_own_site",
            Self::AlternateMinionCost => "alternate_minion_cost",
            Self::FireSpellcasterSite => "generated_cards",
        }
    }

    pub(crate) fn reason(self) -> &'static str {
        match self {
            Self::ImmutableSite => {
                "This site's identity protects it against movement, destruction and modification."
            }
            Self::ProtectOwnSite => "Protection follows the minion's current site.",
            Self::AlternateMinionCost => {
                "The bearer changes the payment and threshold checks for a minion spell."
            }
            Self::FireSpellcasterSite => {
                "Casting from this site also requires the spell to be Fire."
            }
        }
    }
}

#[test]
fn named_permissions_require_kind_name_text_and_binding() {
    let mut cards = crate::catalogue();
    for &(kind, name, text, permission) in crate::declarations::RULE_PERMISSIONS {
        let card = cards.iter_mut().find(|card| card.name == name).unwrap();
        let binding = permission.binding();
        let key = if permission == NamedPermission::ProtectOwnSite {
            "Static/1"
        } else {
            "Static/0"
        };
        let clause = crate::dsl::printed::fragment(kind, text, key).unwrap();
        let row = Clause {
            hook: "Static",
            clause,
            ..Default::default()
        };
        let named = |card: &Card, binding: &str| {
            let slots = super::instructions(card);
            match Instruction::bind(card, &slots, &row, 0, key, binding).rule {
                Rule::Custom {
                    handler: Handler::Permission(op),
                    ..
                } => Some(op),
                _ => None,
            }
        };
        assert_eq!(named(card, binding), Some(permission));
        assert_eq!(named(card, "unrelated"), None);
        card.kind = kind.to_lowercase();
        assert_eq!(named(card, binding), None);
        card.kind = kind.into();
        card.text.push('.');
        assert_eq!(named(card, binding), None);
        card.text = text.into();
        card.name = name.to_lowercase();
        assert_eq!(named(card, binding), None);
    }
}

impl Rule {
    fn bind(
        card: &Card,
        slots: &Slots,
        row: &Clause<'_>,
        key: &str,
        binding: &str,
        source: Option<&Bound>,
        prevention: Option<prevention::Policy>,
    ) -> Self {
        use Event as E;
        use Rule::*;
        if let Some(permission) = slots.printed.named_at(card, key, row.clause)
            && permission.binding() == binding
        {
            return Custom {
                handler: Handler::Permission(permission),
                event: None,
            };
        }
        if binding == Handler::Companion.binding() {
            return Custom {
                handler: Handler::Companion,
                event: (row.hook == "Activated").then_some(E::Activated),
            };
        }
        // The ledger calls the shuffle Cast/2. It belongs to the wake
        // continuation, so it listens at the next start and pays no new cost.
        let hook = match (source, key) {
            (Some(Bound::Delayed(_)), "Cast/2") => "StartOfTurn",
            _ => row.hook,
        };
        match hook {
            "Cast" => Cast,
            "Activated" => Activated {
                event: Some(E::Activated),
            },
            "Ability" if binding == "site_placement" => Policy { deck: None },
            "Activation" | "Activate" | "Ability" => Activated { event: None },
            "Setup" | "Trap" | "Play" => Policy { deck: None },
            "Replacement" => Replacement,
            "Static" if row.route == "Inert" => Policy {
                deck: slots
                    .printed
                    .deck
                    .filter(|_| key == "Static/0")
                    .map(|r| r.op),
            },
            "Static"
                if matches!(binding, "printed_redirection" | "death_preventions")
                    || matches!(
                        prevention,
                        Some(
                            prevention::Policy::FirstAbove(_)
                                | prevention::Policy::Unit(_)
                                | prevention::Policy::ReturnToPreventStrike
                                | prevention::Policy::FireToTurnPower(_)
                        )
                    ) =>
            {
                Replacement
            }
            "Static"
                if matches!(
                    binding,
                    "site_income"
                        | "site_placement"
                        | "marked_cast_policy"
                        | "single_site_placement"
                        | "trap_rule"
                        | "trap_damage"
                ) =>
            {
                Policy { deck: None }
            }
            "Static" | "Keyword" | "Carry" => Passive,
            _ => Triggered {
                event: match hook {
                    "Genesis" => Some(E::Genesis),
                    "Deathrite" => Some(E::Death),
                    "StartOfTurn" | "StartTrigger" => Some(E::Start),
                    "EndOfTurn" => Some(E::End),
                    "Death" | "DeathPrevented" | "Enter" | "Summon" | "DrawTrigger"
                    | "SiteMovement" | "SpellCast" | "AfterRangedStrike" | "Attack"
                    | "AttackResponse" | "Strike" | "Kill" | "Triggered" | "Trigger"
                    | "CastReaction" => None,
                    _ => panic!("unrecognized hook on {}#{key}", card.name),
                },
                shared_deathrite: binding == "hook_deathrite"
                    && crate::routes::shared_genesis(card),
            },
        }
    }

    // Prefix each occurrence's evidence. These terms describe a single
    // invocation of the parent program even if several clauses cite it.
    pub(super) fn listeners(self, terms: &mut Vec<Term>) {
        use Event as E;
        let (event, shared) = match self {
            Self::Cast => (E::Cast, false),
            Self::Activated { event: Some(e) } | Self::Custom { event: Some(e), .. } => (e, false),
            Self::Triggered {
                event: Some(e),
                shared_deathrite,
            } => (e, shared_deathrite),
            _ => return,
        };
        let listen = |e| Term::new(Role::Source, Op::Listen(e));
        terms.insert(0, listen(event).must());
        if shared {
            let other = if event == E::Genesis {
                E::Death
            } else {
                E::Genesis
            };
            terms.insert(1, listen(other).branch(Branch::Alternative));
        }
        if shared || event == E::Death {
            // A spell can also invoke Deathrite on a living source.
            terms.insert(1, listen(E::Deathrite).branch(Branch::Alternative));
        }
    }
}

pub(super) struct Instruction<'a> {
    pub row: &'a Clause<'a>,
    operation: Option<usize>,
    pub key: &'a str,
    pub binding: &'a str,
    pub source: Option<&'a Bound>,
    pub step: Option<super::flow::Step>,
    pub prevention: Option<prevention::Policy>,
    pub rule: Rule,
}

impl<'a> Instruction<'a> {
    pub(super) fn bind(
        card: &Card,
        slots: &'a Slots,
        row: &'a Clause<'a>,
        line: usize,
        key: &'a str,
        binding: &'a str,
    ) -> Self {
        let source = slots
            .sources
            .iter()
            .find(|(n, _)| *n == line)
            .map(|(_, b)| b);
        let prevention = slots.prevention_for(binding);
        let rule = Rule::bind(card, slots, row, key, binding, source, prevention);
        Self {
            row,
            operation: None,
            step: super::flow::step(slots, source, binding, key),
            key,
            binding,
            source,
            prevention,
            rule,
        }
    }

    // One hook can have several independent steps, or several overlapping
    // citations of one step. Only split when the ordered fragments account
    // for a complete instruction and there is one operation per fragment.
    pub(super) fn bind_program_origins(
        &mut self,
        card: &Card,
        rows: &[Clause],
        evidence: &crate::effects::ProgramEvidence,
    ) {
        let Some((slot, _)) = super::hook_slot(self.row.hook) else {
            return;
        };
        let ops = &evidence.operations[slot];
        if ops.len() < 2 || evidence.incomplete[slot] {
            return;
        }
        let mut parts: Vec<_> = rows
            .iter()
            .filter(|r| r.hook == self.row.hook && r.route == self.row.route)
            .map(|r| {
                (
                    r.ordinal.parse::<usize>().expect("invalid program ordinal"),
                    r.clause,
                )
            })
            .collect();
        if parts.len() < 2 {
            return;
        }
        parts.sort_by_key(|p| p.0);
        let line = parts.iter().map(|p| p.1).collect::<Vec<_>>().join(" ");
        assert!(
            parts.len() == ops.len() && card.text.lines().any(|s| s == line),
            "ambiguous {} program origins on {}",
            self.row.hook,
            card.name
        );
        let ordinal = self.row.ordinal.parse::<usize>().unwrap();
        self.operation = Some(parts.iter().position(|p| p.0 == ordinal).unwrap());
    }

    pub(super) fn operation_range(&self, count: usize) -> std::ops::Range<usize> {
        self.operation.map_or(0..count, |index| index..index + 1)
    }

    // Only describe invocations with an explicit dispatch slot. A line can
    // schedule a later invocation, and one direct hook can span several lines.
    pub(super) fn execution(
        &self,
        evidence: &crate::effects::ProgramEvidence,
        line: usize,
    ) -> Option<Execution> {
        if self.row.route == "Inert" {
            return None;
        }
        if self.binding == "CARD_IR" {
            let (slot, hook) = super::hook_slot(self.row.hook)?;
            let ops = &evidence.operations[slot];
            if evidence.incomplete[slot] || ops.is_empty() {
                return None;
            }
            let range = self.operation_range(ops.len());
            return Some(Execution {
                slot,
                hooks: vec![hook],
                operations: range.map(|i| (i, format!("{:?}", ops[i]))).collect(),
            });
        }

        let slot = match self.source {
            Some(
                Bound::Resolution(id)
                | Bound::Sequence(id)
                | Bound::UnitAbility(id)
                | Bound::UnitActivated(id),
            ) => *id,
            // The targeted cast and its caster permission come from one plan.
            Some(Bound::Targeted(..)) => 0,
            _ if self.binding == "allocation" => 0,
            Some(
                Bound::ZonePlan(_)
                | Bound::TakeThenBottom(_)
                | Bound::Delayed(_)
                | Bound::Aim(_)
                | Bound::PromptedGenesis(_)
                | Bound::TapSite
                | Bound::ShotRule(_)
                | Bound::ShotTrigger(_)
                | Bound::Magic(_)
                | Bound::Immediate(_),
            ) => line,
            _ if self.binding == "CAST_PROGRAMS" && evidence.cast.is_some() => 0,
            _ if self.binding == "hook_deathrite" => 0,
            _ if self.step.is_some() => line,
            _ => return None,
        };
        let hooks = if let Some(Bound::Resolution(id)) = self.source {
            let program = DEFINITIONS[*id].1;
            // The repeated trigger owns a separate printed key. Turn programs
            // keep the same keys at both the start and the end checkpoint.
            let repeated = program.repeated_trigger();
            program
                .checkpoints()
                .iter()
                .copied()
                .filter(|&checkpoint| {
                    repeated.is_none_or(|(_, key)| {
                        (self.key == key) == (checkpoint == super::Checkpoint::Death)
                    })
                })
                .map(super::Checkpoint::hook)
                .collect()
        } else {
            match self.rule {
                Rule::Cast => vec!["Cast"],
                Rule::Activated { .. } => vec!["Activated"],
                Rule::Triggered {
                    shared_deathrite: true,
                    ..
                } => vec!["Genesis", "Deathrite"],
                Rule::Triggered {
                    event: Some(Event::Genesis),
                    ..
                } => vec!["Genesis"],
                Rule::Triggered {
                    event: Some(Event::Death),
                    ..
                } => vec!["Deathrite"],
                Rule::Triggered {
                    event: Some(Event::Start),
                    ..
                } => vec!["StartOfTurn"],
                Rule::Triggered {
                    event: Some(Event::End),
                    ..
                } => vec!["EndOfTurn"],
                _ => return None,
            }
        };
        Some(Execution {
            slot,
            hooks,
            operations: match self.source {
                Some(Bound::Sequence(id)) => {
                    crate::declarations::sequences::PLANS[*id].operations(self.row.ordinal)
                }
                Some(Bound::Resolution(id)) => DEFINITIONS[*id].1.operations(self.key),
                _ => self.step.map(|step| step.operation()).into_iter().collect(),
            },
        })
    }

    pub(super) fn program(&self, card: &Card) -> String {
        let binding = self.binding;
        let hook = match binding {
            "zone_plan" if card.kind == "Magic" => "Cast",
            "take_then_bottom" | "delayed_program" => "Cast",
            "resolution" => {
                let Some(Bound::Resolution(id)) = self.source else {
                    unreachable!("unbound resolution")
                };
                DEFINITIONS[*id]
                    .1
                    .fragments()
                    .first()
                    .map_or(self.row.hook, |p| p.0)
            }
            "CARD_IR" | "CAST_PROGRAMS" | "allocation" | "generated_cards" | "sequence" => {
                self.row.hook
            }
            _ => return self.key.into(),
        };
        format!("{binding}/{hook}")
    }
}

impl super::Checkpoint {
    fn hook(self) -> &'static str {
        match self {
            Self::Genesis => "Genesis",
            Self::Activated => "Activated",
            Self::Start => "StartOfTurn",
            Self::End => "EndOfTurn",
            Self::Death => "Deathrite",
            Self::AllyDeath => "AllyDeath",
            Self::AfterMagic => "AfterMagic",
            Self::AllyAttacked => "AllyAttacked",
        }
    }
}

pub(crate) struct Execution {
    pub slot: usize,
    pub hooks: Vec<&'static str>,
    pub operations: Vec<(usize, String)>,
}

pub(crate) struct Plan {
    pub execution: Option<Execution>,
    pub rule: Rule,
    pub flow: Option<super::flow::Flow>,
    pub projector: &'static str,
    pub operand: String,
}

// A review can describe the listener already lowered by a specialist.
// It must not feed inferred events back into dispatch or add another Listen.
#[derive(Serialize)]
pub(crate) struct Review<'a> {
    #[serde(flatten)]
    rule: Rule,
    #[serde(skip_serializing_if = "Option::is_none")]
    events: Option<&'a BTreeSet<Event>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    flow: Option<&'a super::flow::Flow>,
    projector: &'static str,
    operand: Cow<'a, str>,
    #[serde(skip)]
    pub binding: Cow<'a, str>,
    #[serde(skip)]
    pub consumer: &'a str,
}

impl Plan {
    pub(crate) fn review<'a>(
        &'a self,
        ability: &'a Ability,
        effects: &'a EffectSummary,
    ) -> Review<'a> {
        let mut view = Review {
            rule: self.rule,
            events: None,
            flow: self.flow.as_ref(),
            projector: self.projector,
            operand: Cow::Borrowed(&self.operand),
            binding: Cow::Borrowed(&ability.binding),
            consumer: &ability.consumer,
        };
        match &mut view.rule {
            Rule::Policy { deck: Some(deck) } => {
                view.binding = Cow::Owned(deck.to_string());
                view.operand = Cow::Owned(format!("CardId::{deck}()"));
                view.consumer = "src/deck.rs#DeckRules::constructed";
            }
            Rule::Triggered { event, .. } | Rule::Activated { event } if event.is_none() => {
                match effects.listens.len() {
                    1 => *event = effects.listens.first().copied(),
                    0 => {
                        // Some hooks dispatch through an ability or entry handler
                        // rather than a listener. Continuations do not dispatch again.
                        *event = match (ability.key.as_str(), ability.binding.as_str()) {
                            (
                                "Ability/0",
                                "unit_rule_ability" | "unit_activated" | "random_event",
                            )
                            | ("Activation/0", "site_flight")
                            | ("Activate/0", "rift_action") => Some(Event::Activated),
                            ("Summon/0", "entry_copy_rule" | "summon_modifier") => {
                                Some(Event::Summoned)
                            }
                            ("Enter/0", "relic_event") => Some(Event::Entry),
                            _ => None,
                        };
                    }
                    _ => view.events = Some(&effects.listens),
                }
            }
            _ => {}
        }
        view
    }
}

#[test]
fn disjoint_program_clauses_follow_source_order_independent_of_operand_shape() {
    use crate::{effects::ProgramEvidence, operand::Operand};
    let mut card = crate::catalogue()
        .into_iter()
        .find(|c| c.name == "Land Surveyor")
        .unwrap();
    card.name = "Compound draw".into();
    card.text = "Genesis → Draw a site. Draw a spell.".into();
    let mut evidence = ProgramEvidence::default();
    evidence.operations[1] = vec![Operand::DrawAtlas(1), Operand::DrawSpellbook(1)];
    let rows =
        [("1", "Draw a spell."), ("0", "Genesis → Draw a site.")].map(|(ordinal, clause)| Clause {
            card: &card.name,
            hook: "Genesis",
            ordinal,
            clause,
            route: "Program",
            ..Default::default()
        });
    let slots = Slots::default();
    for row in &rows {
        let key = format!("Genesis/{}", row.ordinal);
        let mut instruction = Instruction::bind(&card, &slots, row, 0, &key, "CARD_IR");
        instruction.bind_program_origins(&card, &rows, &evidence);
        let operations = instruction.execution(&evidence, 0).unwrap().operations;
        let index = row.ordinal.parse::<usize>().unwrap();
        assert_eq!(
            operations,
            [(index, format!("{:?}", evidence.operations[1][index]))]
        );
    }
}

#[test]
fn equal_operands_keep_distinct_indices_and_incomplete_summaries_have_no_execution() {
    use crate::{effects::ProgramEvidence, operand::Operand};
    let row = Clause {
        hook: "Genesis",
        ordinal: "0",
        route: "Program",
        ..Default::default()
    };
    let instruction = Instruction {
        row: &row,
        operation: None,
        key: "Genesis/0",
        binding: "CARD_IR",
        source: None,
        step: None,
        prevention: None,
        rule: Rule::Triggered {
            event: Some(Event::Genesis),
            shared_deathrite: false,
        },
    };
    let mut evidence = ProgramEvidence::default();
    evidence.operations[1] = vec![Operand::DrawSpellbook(1); 2];
    let execution = instruction.execution(&evidence, 0).unwrap();
    assert_eq!(
        execution
            .operations
            .iter()
            .map(|op| op.0)
            .collect::<Vec<_>>(),
        [0, 1]
    );
    evidence.incomplete[1] = true;
    assert!(instruction.execution(&evidence, 0).is_none());
}
