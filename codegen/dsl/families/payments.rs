use crate::dsl::cards;
use super::*;

cards::register! {
    pub(crate) RULES: Definition<Terms> => payments;
}
