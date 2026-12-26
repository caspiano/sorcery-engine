use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub(crate) const DEFINITIONS: &[(&str, Program)] = &[
    cards::WitherwingHero!(resolutions),
    cards::WindSylph!(resolutions),
    cards::ScourgeZombies!(resolutions),
    cards::ThoseWhoLinger!(resolutions),
    cards::RatKing!(resolutions),
    cards::Nosferatu!(resolutions),
    cards::HelpfulHob!(resolutions),
    cards::LavaElemental!(resolutions),
    cards::MesmerDemon!(resolutions),
    cards::MageSlayer!(resolutions),
    cards::MonsterHunter!(resolutions),
    cards::KissersOfWounds!(resolutions),
    cards::HereticsOfSeth!(resolutions),
    cards::KingswoodPoachers!(resolutions),
    cards::LegionOfGall!(resolutions),
    cards::RiddleSphinx!(resolutions),
    cards::BrotherKnight!(resolutions),
    cards::HighlandFalconer!(resolutions),
    cards::ApostlesOfThamariel!(resolutions),
    cards::AdeptIllusionist!(resolutions),
    cards::BrobdingnagBullfrog!(resolutions),
    cards::GuardianAngel!(resolutions),
    cards::Gargantula!(resolutions),
    cards::Hotwheel!(resolutions),
    cards::MonasteryGargoyle!(resolutions),
    cards::Nightmare!(resolutions),
    cards::Seraphim!(resolutions),
    cards::UnlandAngler!(resolutions),
];
