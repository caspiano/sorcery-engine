//! Paths through one operation. Continuations refer to occurrence keys on the same card.
use serde::{Deserialize, Serialize};

/// A lost target can cancel a program. An empty choice may instead skip an
/// operation. Neither outcome implies optional payment.
#[derive(Clone, Copy, Debug, Eq, PartialEq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Outcome<T = String> {
    Cancel,
    Unavailable,
    Finish,
    Continue(T),
    Schedule(T),
}

/// Variant names are the stable JSON identifiers for analysis clients.
#[derive(Clone, Copy, Debug, Eq, PartialEq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Condition {
    InvalidTarget,
    NoEligibleUnit,
    NoActivationChoice,
    LureAttempted,
    PullAttempted,
    RecyclingComplete,
    DrawComplete,
    EmptyWindow,
    CardsVisible,
    BottomComplete,
    SleepFailed,
    SleepApplied,
    StaleApplication,
    WakeDeclined,
    SearchFinished,
    Woken,
    ShuffleIfNeeded,
}

impl Condition {
    /// Review text for people reading a program.
    pub const fn label(self) -> &'static str {
        match self {
            Self::InvalidTarget => {
                "Target site is absent, rubble or no longer matches the required terrain at resolution"
            }
            Self::NoEligibleUnit => "Site is valid but no unit can be pulled",
            Self::NoActivationChoice => "No adjacent minion can legally step here",
            Self::LureAttempted => "A minion was chosen to step here",
            Self::PullAttempted => "A unit was chosen and the pull was attempted",
            Self::RecyclingComplete => "Recycling and any shuffles finish, including zero chosen",
            Self::DrawComplete => "Mandatory draw resolves",
            Self::EmptyWindow => "Window is empty",
            Self::CardsVisible => "At least one card is visible",
            Self::BottomComplete => "Remaining cards have been ordered",
            Self::SleepFailed => "No sleep was applied",
            Self::SleepApplied => "Sleep was applied",
            Self::StaleApplication => {
                "Unit is absent or the original sleep has ended or been replaced"
            }
            Self::WakeDeclined => "Controller declines to wake the unit",
            Self::SearchFinished => "Original sleep is consumed and search finishes",
            Self::Woken => "Original sleep is consumed",
            Self::ShuffleIfNeeded => "Shuffle if needed after the search",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Path<T = String> {
    pub when: Condition,
    pub outcome: Outcome<T>,
}

impl Path<&str> {
    pub fn into_owned(self) -> Path {
        use Outcome::*;
        Path {
            when: self.when,
            outcome: match self.outcome {
                Cancel => Cancel,
                Unavailable => Unavailable,
                Finish => Finish,
                Continue(key) => Continue(key.to_owned()),
                Schedule(key) => Schedule(key.to_owned()),
            },
        }
    }
}
