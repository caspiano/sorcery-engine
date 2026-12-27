//! Card DSL. See dsl/README.md for the declaration families and compiler boundaries.
pub(crate) mod book;
mod sequence;
pub(crate) mod movement;
pub(crate) mod selection;
mod families;
pub(crate) mod printed;
pub(crate) mod vocabulary;

pub(crate) use families::*;

pub(crate) mod traits;
pub(crate) mod cards;
