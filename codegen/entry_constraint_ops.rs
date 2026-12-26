#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryConstraint {
    Outerbound,
    ImmuneToDisable,
}
