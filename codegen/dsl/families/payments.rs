use crate::dsl::cards;
use super::*;

impl Terms {
    const fn less(mut self, n: u16) -> Self {
        if let Self::Offer { less, .. } = &mut self { *less = n; }
        self
    }
    const fn limit(mut self, n: u8) -> Self {
        if let Self::Offer { limit, .. } = &mut self { *limit = n; }
        self
    }
    const fn copy(mut self) -> Self {
        if let Self::Offer { copy, .. } = &mut self { *copy = true; }
        self
    }
}

const fn offer(zones: &'static [Zone], select: Select, fate: Fate) -> Terms {
    Terms::Offer { zones, select, fate, less: 0, limit: 1, copy: false }
}

cards::register! {
    @single;
    pub(crate) RULES: Definition<Terms> => payments;
}
