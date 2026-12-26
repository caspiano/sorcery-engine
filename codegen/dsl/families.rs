pub(crate) mod printings;
pub(crate) mod programs;
mod resumable;
mod zone_spells;

pub(crate) use resumable::SEQUENCES;
#[cfg(test)]
pub(crate) use super::book::DreamQuest::TEXT as DREAM_QUEST_TEXT;
pub(crate) use zone_spells::{LOOK_RULES, SLEEP_RULES};
