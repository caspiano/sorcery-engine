use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub(crate) const RULES: &[(&str, &str, Borrow)] = &[
    cards::Dragonlord!(borrowing),
    cards::Imposter!(borrowing),
    cards::LordOfLies!(borrowing),
    cards::ThePallidBust!(borrowing),
    cards::VivienTheEnchantress!(borrowing),
    cards::Saintweald!(borrowing),
    cards::RealmEater!(borrowing),
    cards::Bladedancer!(borrowing),
];
