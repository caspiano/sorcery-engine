/// A pull chooses a single-square surface unit after the site is targeted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PullSite {
    Water,
    Land,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PullSubject {
    AbovegroundUnit,
    SurfaceMinion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AdjacentPull {
    pub destination: PullSite,
    pub subject: PullSubject,
}

/// The cast target can be lost before resolution. A valid target with no
/// eligible candidate skips only this action. A choice suspends the sequence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionDecision {
    Cancel,
    Skip,
    Choose,
}

impl SelectionDecision {
    pub const fn classify(valid_target: bool, has_candidates: bool) -> Self {
        match (valid_target, has_candidates) {
            (false, _) => Self::Cancel,
            (true, false) => Self::Skip,
            (true, true) => Self::Choose,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoneAction {
    PullAdjacent(AdjacentPull),
    RecycleUniques,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoneContinuation {
    Draw,
}
