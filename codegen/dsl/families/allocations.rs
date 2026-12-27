use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

cards::register! {
    pub(crate) PLANS: (&str, Plan) => allocations;
    pub(crate) DIRECTIONS: (&str, Pattern) => directions;
}
