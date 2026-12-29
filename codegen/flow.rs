//! Ordered steps of the resumable programs. These operate on the typed
//! payloads emitted to the native engine. No display string is parsed.
use super::{
    Bound,
    delayed::ops::{SearchToHand, SleepUntilHurt, Sleeper},
    zone_plan::ops::{PullSite, PullSubject, ZoneAction, ZoneContinuation, ZonePlan},
};
use crate::domain::Role;
use crate::paths::Path;
pub(crate) use crate::paths::{Condition, Outcome};
use crate::{
    declarations::Target,
    dsl::{
        movement::Lure,
        selection::Selection,
    },
};
use serde::Serialize;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Step {
    Zone(ZoneAction, Option<ZoneContinuation>),
    LureAdjacent(Lure),
    Draw(u8),
    Look(u8),
    TakeAndBottom(u8),
    Sleep(SleepUntilHurt),
    Wake(Option<SearchToHand>),
    Shuffle,
}

impl ZoneAction {
    pub(super) fn step(self, then: Option<ZoneContinuation>, key: &str) -> Step {
        match (key, then) {
            ("Cast/0", _) => Step::Zone(self, then),
            ("Cast/1", Some(ZoneContinuation::Draw)) => Step::Draw(1),
            _ => panic!("unexpected zone sequence clause {key}"),
        }
    }

    pub(super) fn target(self) -> Target {
        match self {
            Self::PullAdjacent(pull) => match pull.destination {
                PullSite::Water => Target::WaterSite,
                PullSite::Land => Target::LandSite,
            },
            Self::RecycleUniques => Target::None,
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

// Review output retains the printed explanations. Analysis serializes Path directly.
fn review_paths<S: serde::Serializer>(
    paths: &[Path<&'static str>],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    struct ReviewPath {
        when: &'static str,
        outcome: Outcome<&'static str>,
    }
    serializer.collect_seq(paths.iter().map(|path| ReviewPath {
        when: path.when.label(),
        outcome: path.outcome,
    }))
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
    #[serde(skip_serializing_if = "Vec::is_empty", serialize_with = "review_paths")]
    pub paths: Vec<Path<&'static str>>,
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

    fn when(&mut self, when: Condition, outcome: Outcome<&'static str>) {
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
            Zone(first, _) => return (0, format!("{first:?}")),
            LureAdjacent(_) | Look(_) | Sleep(_) | Wake(_) => 0,
            Draw(_) | TakeAndBottom(_) | Shuffle => 1,
        };
        (index, format!("{self:?}"))
    }

    fn describe(self) -> Flow {
        use Outcome::*;
        use Step::*;
        let mut flow = Flow::new(None);
        match self {
            Zone(first, then) => {
                let next = match then {
                    Some(ZoneContinuation::Draw) => Continue("Cast/1"),
                    None => Finish,
                };
                match first {
                    ZoneAction::PullAdjacent(pull) => {
                        use super::zone_plan::ops::SelectionDecision;
                        flow = Flow::new(Some(Selection::Target(first.target())));
                        let who = match pull.subject {
                            PullSubject::AbovegroundUnit => "unit, including an avatar,",
                            PullSubject::SurfaceMinion => "minion",
                        };
                        flow.choose = Some(format!("One adjacent single-square surface {who} neither marked for death nor protected from forced movement"));
                        // A suspended choice reaches its continuation only after a legal reply.
                        for (when, valid, any) in [
                            (Condition::InvalidTarget, false, false),
                            (Condition::NoEligibleUnit, true, false),
                            (Condition::PullAttempted, true, true),
                        ] {
                            let outcome = match SelectionDecision::classify(valid, any) {
                                SelectionDecision::Cancel => Cancel,
                                SelectionDecision::Skip | SelectionDecision::Choose => next,
                            };
                            flow.when(when, outcome);
                        }
                    }
                    ZoneAction::RecycleUniques => {
                        flow.choose = Some("Any number of Uniques in your cemetery".into());
                        flow.when(Condition::RecyclingComplete, next);
                    }
                }
            }
            LureAdjacent(_) => {
                flow.choose = Some("One adjacent minion affected by sites. The native engine currently checks push eligibility.".into());
                flow.when(Condition::NoActivationChoice, Unavailable);
                flow.when(Condition::LureAttempted, Finish);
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
        (Bound::ZonePlan(ZonePlan::Sequence { first, then }), "zone_plan") => Some(first.step(*then, key)),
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

#[test]
fn analysis_paths_use_symbols_while_reviews_keep_their_labels() {
    use serde_json::{json, to_value};
    let mut flow = Flow::new(None);
    flow.when(Condition::InvalidTarget, Outcome::Cancel);
    flow.when(Condition::NoEligibleUnit, Outcome::Continue("Cast/1"));
    flow.when(Condition::SleepApplied, Outcome::Schedule("StartOfTurn/1"));

    let wire = to_value(&flow.paths).unwrap();
    assert_eq!(wire, json!([
        {"when": "InvalidTarget", "outcome": "Cancel"},
        {"when": "NoEligibleUnit", "outcome": {"Continue": "Cast/1"}},
        {"when": "SleepApplied", "outcome": {"Schedule": "StartOfTurn/1"}}
    ]));
    let decoded: Vec<Path> = serde_json::from_value(wire).unwrap();
    assert!(decoded.into_iter().eq(flow.paths.iter().copied().map(Path::into_owned)));
    let review = to_value(&flow).unwrap();
    assert_eq!(review["paths"][1], json!({
        "when": "Site is valid but no unit can be pulled",
        "outcome": {"Continue": "Cast/1"}
    }));
}
