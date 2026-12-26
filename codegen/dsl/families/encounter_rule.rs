use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub(crate) const RULES: &[(&str, &str, EncounterRule)] = &[
    cards::MoonClanWerewolf!(encounter_rule),
    cards::OrmundHarpooneers!(encounter_rule),
    cards::SiegeGiant!(encounter_rule),
    cards::SneakThief!(encounter_rule),
    cards::Megalurker!(encounter_rule),
    cards::OneShotWizard!(encounter_rule),
    cards::ScavengingFiend!(encounter_rule),
    cards::SirPerceval!(encounter_rule),
    cards::SirYvain!(encounter_rule),
    cards::TheLadyOfTheLake!(encounter_rule),
    cards::ThingInTheIce!(encounter_rule),
    cards::UltimateHorror!(encounter_rule),
    cards::MazeMinotaur!(encounter_rule),
    cards::SwivenScout!(encounter_rule),
    cards::MordricDruids!(encounter_rule),
    cards::QueenOfMidland!(encounter_rule),
    cards::SirAgravaine!(encounter_rule),
    cards::SirBalin!(encounter_rule),
    cards::SirPellinore!(encounter_rule),
];
