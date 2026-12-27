//! Ordered steps of the resumable programs. These operate on the typed
//! payloads emitted to the native engine. No display string is parsed.
use super::{
    Bound,
    delayed::ops::{SearchToHand, SleepUntilHurt, Sleeper},
    zone_plan::ops::{ZoneAction, ZonePlan},
};
use crate::domain::Role;
use crate::{
    declarations::Target,
    dsl::{
        movement::{Destination, Lure, Pull},
        selection::Selection,
    },
};
use serde::Serialize;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Step {
    PullAdjacent(Pull),
    LureAdjacent(Lure),
    RecycleUniques,
    Draw(u8),
    Look(u8),
    TakeAndBottom(u8),
    Sleep(SleepUntilHurt),
    Wake(Option<SearchToHand>),
    Shuffle,
}

impl ZoneAction {
    pub(super) fn step(self, key: &str) -> Step {
        match key {
            "Cast/0" => match self {
                Self::Pull(pull) => Step::PullAdjacent(pull),
                Self::RecycleUniques => Step::RecycleUniques,
            },
            "Cast/1" => Step::Draw(1),
            _ => panic!("unexpected draw sequence clause {key}"),
        }
    }

    pub(super) fn target(self) -> Target {
        match self {
            Self::Pull(pull) => pull.target(),
            Self::RecycleUniques => Target::None,
        }
    }
}

impl Pull {
    pub(super) fn target(self) -> Target {
        match self.0.destination {
            Destination::Target(site) => site,
            Destination::Here => Target::None,
        }
    }
}

impl SleepUntilHurt {
    pub(super) fn step(self, key: &str) -> Option<Step> {
        match key {
            "Cast/0" => Some(Step::Sleep(self)),
            "StartOfTurn/1" => Some(Step::Wake(self.next_start?.then)),
            "Cast/2" if self.search()?.shuffle => Some(Step::Shuffle),
            _ => None,
        }
    }
}

pub(super) fn look(count: u8, key: &str) -> Option<Step> {
    match key {
        "Cast/0" => Some(Step::Look(count)),
        "Cast/1" => Some(Step::TakeAndBottom(count)),
        _ => None,
    }
}

// Outcomes concern this operation, not reachability of its preconditions.
// A missing eligible object may skip an operation. A lost target may instead
// cancel the entire program. Neither outcome implies optional payment.
#[derive(Clone, Copy, Debug, Serialize, Eq, PartialEq)]
pub(crate) enum Outcome {
    Cancel,
    Unavailable,
    Finish,
    Continue(&'static str),
    Schedule(&'static str),
}

#[derive(Clone, Copy, Debug, Serialize, Eq, PartialEq)]
pub(crate) enum Condition {
    #[serde(rename = "Target site is absent, rubble or no longer water at resolution")]
    InvalidTarget,
    #[serde(rename = "Site is valid but no unit can be pulled")]
    NoEligibleUnit,
    #[serde(rename = "No adjacent minion can legally step here")]
    NoActivationChoice,
    #[serde(rename = "A minion was chosen to step here")]
    LureAttempted,
    #[serde(rename = "A unit was chosen and the pull was attempted")]
    PullAttempted,
    #[serde(rename = "Recycling and any shuffles finish, including zero chosen")]
    RecyclingComplete,
    #[serde(rename = "Mandatory draw resolves")]
    DrawComplete,
    #[serde(rename = "Window is empty")]
    EmptyWindow,
    #[serde(rename = "At least one card is visible")]
    CardsVisible,
    #[serde(rename = "Remaining cards have been ordered")]
    BottomComplete,
    #[serde(rename = "No sleep was applied")]
    SleepFailed,
    #[serde(rename = "Sleep was applied")]
    SleepApplied,
    #[serde(rename = "Unit is absent or the original sleep has ended or been replaced")]
    StaleApplication,
    #[serde(rename = "Controller declines to wake the unit")]
    WakeDeclined,
    #[serde(rename = "Original sleep is consumed and search finishes")]
    SearchFinished,
    #[serde(rename = "Original sleep is consumed")]
    Woken,
    #[serde(rename = "Shuffle if needed after the search")]
    ShuffleIfNeeded,
}

#[derive(Clone, Copy, Debug, Serialize, Eq, PartialEq)]
pub(crate) struct Path {
    pub when: Condition,
    pub outcome: Outcome,
}

#[derive(Debug, Serialize)]
pub(crate) struct Flow {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choose: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub private_to: Option<Role>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inspected_at: Option<&'static str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub paths: Vec<Path>,
}

impl Flow {
    fn new(selection: Option<Selection<Target>>) -> Self {
        let mut flow = Self {
            target: None,
            choose: None,
            private_to: None,
            inspected_at: None,
            paths: vec![],
        };
        match selection {
            Some(Selection::Target(subject)) if subject != Target::None => {
                flow.target = Some(format!("{subject:?}"))
            }
            Some(Selection::Choose(subject)) => flow.choose = Some(format!("{subject:?}")),
            _ => {}
        }
        flow
    }

    fn when(&mut self, when: Condition, outcome: Outcome) {
        self.paths.push(Path { when, outcome });
    }

    fn private_choice(&mut self, subject: String) {
        self.choose = Some(subject);
        self.private_to = Some(Role::Controller);
    }
}

impl Step {
    // Indices are local to a dispatch. A scheduled wake starts a new one.
    pub(super) fn operation(self) -> (usize, String) {
        use Step::*;
        let index = match self {
            PullAdjacent(_) | LureAdjacent(_) | RecycleUniques | Look(_) | Sleep(_) | Wake(_) => 0,
            Draw(_) | TakeAndBottom(_) | Shuffle => 1,
        };
        (index, format!("{self:?}"))
    }

    fn describe(self) -> Flow {
        use Outcome::*;
        use Step::*;
        let mut flow = Flow::new(None);
        match self {
            PullAdjacent(pull) => {
                flow = Flow::new(Some(Selection::Target(pull.target())));
                flow.choose = Some("One adjacent single-square surface unit, including an avatar, neither marked for death nor protected from forced movement".into());
                flow.when(Condition::InvalidTarget, Cancel);
                flow.when(Condition::NoEligibleUnit, Continue("Cast/1"));
                flow.when(Condition::PullAttempted, Continue("Cast/1"));
            }
            LureAdjacent(_) => {
                flow.choose = Some("One adjacent minion affected by sites. The native engine currently checks push eligibility.".into());
                flow.when(Condition::NoActivationChoice, Unavailable);
                flow.when(Condition::LureAttempted, Finish);
            }
            RecycleUniques => {
                flow.choose = Some("Any number of Uniques in your cemetery".into());
                flow.when(Condition::RecyclingComplete, Continue("Cast/1"));
            }
            Draw(count) => {
                flow.choose = Some(format!("Draw {count} from the spellbook or atlas"));
                flow.private_to = Some(Role::Controller);
                flow.when(Condition::DrawComplete, Finish);
            }
            Look(count) => {
                flow.private_choice(format!(
                    "Inspect up to {count} cards on top of your spellbook"
                ));
                flow.when(Condition::EmptyWindow, Finish);
                flow.when(Condition::CardsVisible, Continue("Cast/1"));
            }
            TakeAndBottom(count) => {
                flow.inspected_at = Some("Cast/0");
                flow.private_choice(format!(
                    "Take one of the inspected cards and bottom up to {} others",
                    count - 1
                ));
                flow.when(Condition::BottomComplete, Finish);
            }
            Sleep(program) => {
                flow.choose = Some(
                    match program.choose {
                        Sleeper::AlliedSpellcaster => "Allied Spellcaster",
                        Sleeper::AlliedMinion => "Allied minion",
                    }
                    .into(),
                );
                flow.when(Condition::SleepFailed, Finish);
                flow.when(
                    Condition::SleepApplied,
                    if program.next_start.is_some() {
                        Schedule("StartOfTurn/1")
                    } else {
                        Finish
                    },
                );
            }
            Wake(search) => {
                flow.when(Condition::StaleApplication, Cancel);
                flow.when(Condition::WakeDeclined, Finish);
                if let Some(search) = search {
                    flow.private_choice(format!(
                        "After waking, search your spellbook for {:?}",
                        search.filter
                    ));
                    flow.when(
                        Condition::SearchFinished,
                        if search.shuffle {
                            Continue("Cast/2")
                        } else {
                            Finish
                        },
                    );
                } else {
                    flow.when(Condition::Woken, Finish);
                }
            }
            Shuffle => flow.when(Condition::ShuffleIfNeeded, Finish),
        }
        flow
    }
}

pub(super) fn step(
    slots: &super::Slots,
    source: Option<&Bound>,
    binding: &str,
    key: &str,
) -> Option<Step> {
    use crate::declarations::{SiteStep, SiteTriggerSpec};
    if binding == "site_trigger"
        && let SiteTriggerSpec::ForceStep(SiteStep::Lure(lure)) = slots.printed.site_trigger?.op
    {
        return Some(Step::LureAdjacent(lure));
    }
    match (source?, binding) {
        (Bound::ZonePlan(ZonePlan::ThenDraw(action)), "zone_plan") => Some(action.step(key)),
        (Bound::TakeThenBottom(n), "take_then_bottom") => look(*n, key),
        (Bound::Delayed(program), "delayed_program") => program.step(key),
        _ => None,
    }
}

pub(super) fn describe(instruction: &super::rule::Instruction<'_>) -> Option<Flow> {
    use super::targeted::Part;
    if let Some(op) = instruction.step {
        return Some(op.describe());
    }
    let target = match (instruction.source?, instruction.binding) {
        (Bound::Magic((selection, _)), "magic_rule") => {
            return selection.map(|s| Flow::new(Some(s)));
        }
        (Bound::Targeted((target, _, _), Part::Cast | Part::Effect), "targeted") => *target,
        (Bound::Immediate(id), "immediate_magic") => {
            crate::declarations::IMMEDIATE_MAGIC_RULES[*id].1
        }
        (Bound::Aim(_), "aim") => {
            return Some(Flow::new(Some(Selection::Choose(
                Target::CardinalDirection,
            ))));
        }
        _ => return None,
    };
    (target != Target::None).then(|| Flow::new(Some(Selection::Target(target))))
}
