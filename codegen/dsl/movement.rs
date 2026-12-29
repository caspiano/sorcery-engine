//! A lure asks a minion to take its own step. It cannot be used as a forced pull.
use crate::declarations::{SiteStep, SiteTriggerSpec};

pub(crate) struct Here;
pub(crate) struct Minion;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Lure;

impl Here {
    pub(crate) const fn lure_adjacent(self, _: Minion) -> Lure {
        Lure
    }
}

impl Lure {
    pub(crate) const fn once_on_your_turn(self) -> SiteTriggerSpec {
        SiteTriggerSpec::ForceStep(SiteStep::Lure(self))
    }
}
