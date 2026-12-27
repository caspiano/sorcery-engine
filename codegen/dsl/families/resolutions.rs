use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

cards::register! {
    pub(crate) DEFINITIONS: (&str, Program) => resolutions;
}
