use crate::catalog::core_plans::Grid;
use crate::dsl::book;
use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub const MINION_DEATHRITE_RULES: &[(&str, &str, MinionDeathriteSpec<'static>)] = &[
    cards::TheGreenKnight!(minion_deathrite),
    cards::EstrangedLoner!(minion_deathrite),
];

pub const REDIRECTIONS: &[(&str,&str,Redirect)] = &[
    cards::Bruin!(redirections),
    cards::GoatForAzazel!(redirections),
    cards::SirGawain!(redirections),
    cards::RoyalBodyguard!(redirections),
];

pub const CONDITIONAL_KEYWORDS: &[(&str, Condition, Keyword)] = &[
    cards::Nanurluk!(conditional_keywords),
    cards::TheWhiteDeath!(conditional_keywords),
];

// Each movement clause contributes independently to the current form.
pub const MOVEMENT_RULES: &[(&str, &str, MovementRuleSpec)] = &[
    cards::OldSaltAnchorman!(movement),
    cards::DriftwoodMarrows!(movement),
    cards::UnlandEel!(movement),
    cards::Adtonitum!(movement),
];

pub const ENTRY_COPY_RULES: &[(&str, &str, EntryCopySpec)] = &[
    cards::SelfsameSimulacrum!(entry_copy),
    cards::Mimic!(entry_copy),
    cards::EvilTwin!(entry_copy),
];

pub const ZERO_UNLESS_ADJACENT: &[(&str, Adjacent)] = &[
    cards::ProfaneRevenant!(zero_unless_adjacent),
    cards::ReveredRevenant!(zero_unless_adjacent),
];

pub const MINION_PASSIVE_RULES: &[(&str, &str, MinionPassiveSpec)] = &[
    cards::DalceanPhalanx!(minion_passive),
    cards::EastWestDragon!(minion_passive),
    cards::BlackKnight!(minion_passive),
    cards::GossamerGhost!(minion_passive),
    cards::GrandOldBoar!(minion_passive),
    cards::SirMorien!(minion_passive),
    cards::SaracenRaiders!(minion_passive),
    cards::SaracenScout!(minion_passive),
    cards::WeatheredTrunks!(minion_passive),
    cards::WhiteKnight!(minion_passive),
    cards::TideNaiads!(minion_passive),
    cards::PhantasmalShade!(minion_passive),
    cards::RowdyBoys!(minion_passive),
    cards::Sawbones!(minion_passive),
    cards::SirIronside!(minion_passive),
    cards::Wolpertinger!(minion_passive),
    cards::OutbackStrider!(minion_passive),
    cards::SedgeCrabs!(minion_passive),
    cards::SirPelleas!(minion_passive),
    cards::TheDoomOfDilmun!(minion_passive),
    cards::RoamingMonster!(minion_passive),
    cards::ZeppelinOfZealots!(minion_passive),
    cards::StoneGazeGorgons!(minion_passive),
    cards::SirLancelot!(minion_passive),
    cards::StompingMammoth!(minion_passive),
    cards::MossTroll!(minion_passive),
    cards::PhaseAssassin!(minion_passive),
    cards::VaristusTheEvictor!(minion_passive),
    cards::WayfaringPilgrim!(minion_passive),
    cards::IgnisRex!(minion_passive),
];

pub const MINION_CONDITION_RULES: &[(&str, &str, MinionConditionSpec)] = &[
    cards::EnragedFamiliar!(minion_condition),
    cards::AvengingAngel!(minion_condition),
    cards::HollowOne!(minion_condition),
    cards::KeeningBanshee!(minion_condition),
    cards::CastleHaunt!(minion_condition),
    cards::FelbogFrogMen!(minion_condition),
    cards::BarrowWight!(minion_condition),
    cards::BoneJumble!(minion_condition),
    cards::FowlBones!(minion_condition),
    cards::ZombieBruiser!(minion_condition),
];

pub const UNIT_GENESIS_RULES: &[(&str, &str, UnitGenesisSpec)] = &[
    cards::ArchangelSamael!(unit_genesis),
    cards::BaneOfAventis!(unit_genesis),
    cards::CemeteryRats!(unit_genesis),
    cards::Crucifix!(unit_genesis),
    cards::DeathDealer!(unit_genesis),
    cards::DeepSeaMermaids!(unit_genesis),
    cards::Flayer!(unit_genesis),
    cards::FullTiltGoliaths!(unit_genesis),
    cards::MasterNecromancer!(unit_genesis),
    cards::Nightwatchmen!(unit_genesis),
    cards::NoviceNecromancer!(unit_genesis),
    cards::Scarecrow!(unit_genesis),
    cards::ShrineOfTheDragonlord!(unit_genesis),
    cards::SirMorien!(unit_genesis),
    cards::SlumberingGiantess!(unit_genesis),
    cards::StaticServant!(unit_genesis),
    cards::WraetannisTitan!(unit_genesis),
];

pub const UNIT_ACTIVATED_RULES: &[(&str, &str, UnitActivatedSpec)] = &[
    cards::AbaddonSuccubus!(unit_activated),
    cards::AriaWraith!(unit_activated),
    cards::FrozenHorror!(unit_activated),
    cards::GloamToads!(unit_activated),
    cards::AvatarOfFire!(unit_activated),
    cards::FrostMage!(unit_activated),
    cards::Flamecaller!(unit_activated),
    cards::DracoCorvus!(unit_activated),
    cards::CoyNixie!(unit_activated),
    cards::BullDemonsOfAdum!(unit_activated),
    cards::MaidenMotherCrone!(unit_activated),
    cards::VrilRevenant!(unit_activated),
    cards::QueenGuinevere!(unit_activated),
    cards::WillingTribute!(unit_activated),
    cards::Spearmarshal!(unit_activated),
    cards::BookBurners!(unit_activated),
    cards::Clairvoyant!(unit_activated),
    cards::YokaiKappas!(unit_activated),
    cards::NimbusJinn!(unit_activated),
    cards::StiffPitchWitch!(unit_activated),
    cards::SouthpawDyrodor!(unit_activated),
    cards::SirTristan!(unit_activated),
    cards::ThunderingGiant!(unit_activated),
    cards::VesperSwarm!(unit_activated),
];
