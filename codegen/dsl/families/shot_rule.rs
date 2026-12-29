use crate::dsl::cards;
use super::*;

impl ShotRule {
    const fn count(mut self, n: u16) -> Self {
        if let Self::Volley { count, .. } = &mut self { *count = Some(n); }
        self
    }
    const fn range(mut self, n: u8) -> Self {
        if let Self::Volley { range, .. } = &mut self { *range = Some(n); }
        self
    }
    const fn redirect(mut self) -> Self {
        if let Self::Volley { redirect, .. } = &mut self { *redirect = true; }
        self
    }
    const fn banish_recast(mut self) -> Self {
        if let Self::Volley { banish_recast, .. } = &mut self { *banish_recast = true; }
        self
    }
}

const fn volley(damage: i16) -> ShotRule {
    ShotRule::Volley { count: None, damage, range: None, redirect: false, banish_recast: false }
}

cards::register! {
    pub(crate) RULES: (&str, &str, ShotRule) => shot_rule;
}
