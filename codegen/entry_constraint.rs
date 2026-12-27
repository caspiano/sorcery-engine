use crate::Card;
#[path = "entry_constraint_ops.rs"]
pub(super) mod ops;
use ops::{EntryConstraint, EntryConstraint::*};

#[path = "dsl/families/entry_constraint.rs"]
mod entry_constraint_rules;
use entry_constraint_rules::RULES;

super::slot_policy!(EntryConstraint, entry_constraint, entry_constraint);
