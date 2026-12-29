use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

impl Plan {
    const fn banish_evil(mut self) -> Self {
        if let Self::Grid { banish_evil, .. } = &mut self { *banish_evil = true; }
        self
    }
    const fn ward_centre(mut self) -> Self {
        if let Self::Grid { ward_centre, .. } = &mut self { *ward_centre = true; }
        self
    }
    const fn minions_only(mut self) -> Self {
        if let Self::Grid { minions_only, .. } = &mut self { *minions_only = true; }
        self
    }
}

const fn area(aim: Aim, cells: &'static [(i8, i8, i16)]) -> Plan {
    Plan::Grid { aim, cells, banish_evil: false, ward_centre: false, minions_only: false }
}

cards::register! {
    pub(crate) PLANS: (&str, Plan) => allocations;
    pub(crate) DIRECTIONS: (&str, Pattern) => directions;
}
