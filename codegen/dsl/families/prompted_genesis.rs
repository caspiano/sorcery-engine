use crate::dsl::{cards, selection::Selection};
use super::*;
use ops::{Outcome, Reach, Subject};

impl PromptedGenesis {
    const fn optional(mut self) -> Self {
        if let Self::Select { optional, .. } = &mut self {
            *optional = true;
        }
        self
    }
}

const fn select(reach: Reach, select: Selection<Subject>, outcome: Outcome) -> PromptedGenesis {
    PromptedGenesis::Select { reach, select, optional: false, outcome }
}

cards::register! {
    pub(crate) RULES: (&str, &str, PromptedGenesis) => prompted_genesis;
}
