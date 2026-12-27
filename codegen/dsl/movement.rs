//! Select an adjacent unit relative to the destination. The enclosing
//! ability supplies the payment, timing and continuation.
use crate::declarations::{SiteStep, SiteTriggerSpec, Target};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Destination {
    Here,
    Target(Target),
}

pub(crate) const fn target(site: Target) -> Destination {
    Destination::Target(site)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Subject {
    AbovegroundUnit,
    Minion,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Adjacent {
    pub destination: Destination,
    pub subject: Subject,
}

// A pull moves a unit by force. A lure asks that minion to take its own
// step. Only the spatial relationship is shared.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Pull(pub Adjacent);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Lure(Adjacent);

impl Destination {
    pub(crate) const fn pull_adjacent(self, subject: Subject) -> Pull {
        Pull(Adjacent {
            destination: self,
            subject,
        })
    }

    pub(crate) const fn lure_adjacent(self, subject: Subject) -> Lure {
        assert!(
            matches!((self, subject), (Self::Here, Subject::Minion)),
            "site activation requires an adjacent minion stepping here"
        );
        Lure(Adjacent {
            destination: self,
            subject,
        })
    }
}

impl Lure {
    pub(crate) const fn once_on_your_turn(self) -> SiteTriggerSpec {
        SiteTriggerSpec::ForceStep(SiteStep::Lure(self))
    }
    pub(crate) fn selection(self) -> Adjacent {
        self.0
    }
}

#[test]
#[should_panic(expected = "site activation requires an adjacent minion stepping here")]
fn a_lure_requires_a_minion() {
    Destination::Here.lure_adjacent(Subject::AbovegroundUnit);
}
