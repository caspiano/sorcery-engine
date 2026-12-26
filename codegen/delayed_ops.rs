#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // A given catalogue can use a subset of the DSL.
pub(crate) enum Sleeper {
    AlliedSpellcaster,
    AlliedMinion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // A given catalogue can use a subset of the DSL.
pub(crate) enum SearchFilter {
    AnySpell,
    MinionOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SearchToHand {
    pub filter: SearchFilter,
    pub shuffle: bool,
}

/// Scheduled only on success. The original unit must still be asleep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MayWake {
    pub then: Option<SearchToHand>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SleepUntilHurt {
    pub choose: Sleeper,
    pub next_start: Option<MayWake>,
}

impl SleepUntilHurt {
    pub(crate) fn search(self) -> Option<SearchToHand> {
        self.next_start?.then
    }
}
