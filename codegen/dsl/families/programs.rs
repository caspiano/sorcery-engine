//! Direct hook bodies. A phase owns its complete, ordered operation list.
//! Single-line instructions can coexist on one printing at different phases.
use crate::dsl::book;
use crate::dsl::cards;
use crate::dsl::printed::*;
use crate::operand::{
    Duration::Permanent,
    Operand::{self, *},
    Recipient::*,
    Subject::*,
};
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    Cast,
    Genesis,
    Deathrite,
    Start,
}
use Phase::*;

type Program = (&'static str, &'static str, Phase, &'static [Operand]);
impl AtTime<Printed, Phase> {
    const fn perform(self, operations: &'static [Operand]) -> Program {
        assert!(!operations.is_empty(), "empty hook");
        self.apply(operations)
    }
}

pub(crate) const HOOKS: &[Program] = &[
    cards::Begone!(cast),
    cards::Chart!(cast),
    cards::Tithe!(cast),
    cards::Research!(cast),
    cards::GrainSparrow!(genesis),
    cards::GrandmasterWizard!(genesis),
    cards::GreaterBloodDemon!(genesis),
    cards::LesserBloodDemon!(genesis),
    cards::MaidenMotherCrone!(genesis),
    cards::MaidenMotherCrone!(deathrite),
    cards::MuddyPigs!(deathrite),
    cards::MàzujIfrit!(start),
    cards::HuntersLodge!(genesis),
    cards::Brocéliande!(genesis),
];

#[derive(Clone, Copy)]
pub(crate) enum Income {
    Controller(u8),
    AffectedSite(u8),
}
pub(crate) const MANA: &[(&str, &str, Income)] = &[
    cards::Abundance!(mana),
    cards::AmethystCore!(mana),
    cards::OnyxCore!(mana),
    cards::RubyCore!(mana),
    cards::AquamarineCore!(mana),
    cards::KeyToTheCity!(mana),
    cards::ShrineOfTheDragonlord!(mana),
    cards::ÄlvalinneDryads!(mana),
];
