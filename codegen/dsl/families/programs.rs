//! Direct hook bodies. A phase owns its complete, ordered operation list.
//! Single-line instructions can coexist on one printing at different phases.
use crate::dsl::cards;
use crate::dsl::printed::*;
use crate::operand::{
    Duration::Permanent,
    Operand::{self, *},
    Recipient::*,
    Subject::*,
};
use crate::operand::GrantedKeyword;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    Cast,
    Genesis,
    Deathrite,
    Start,
}
use Phase::*;

type Program = (&'static str, &'static str, Phase, &'static [Operand]);
impl AtTime<Printed, Phase> {
    const fn perform(self, operations: &'static [Operand]) -> Program {
        assert!(!operations.is_empty(), "empty hook");
        self.apply(operations)
    }
}

cards::register! {
    pub(crate) HOOKS: Program => cast | deathrite | genesis | start;
    pub(crate) MANA: (&str, &str, Income) => mana;
}

#[derive(Clone, Copy)]
pub(crate) enum Income {
    Controller(u8),
    AffectedSite(u8),
}
