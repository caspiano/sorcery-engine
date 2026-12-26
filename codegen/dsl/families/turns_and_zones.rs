use crate::dsl::book;
use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub const MINION_TRIGGER_RULES: &[(&str, &str, MinionTriggerRuleSpec)] = &[
    cards::SirGareth!(minion_trigger),
    cards::XeraphineKonrul!(minion_trigger),
    cards::TheGreenKnight!(minion_trigger),
    cards::TvinnaxBerserker!(minion_trigger),
    cards::ArchangelGabriel!(minion_trigger),
    cards::ArchangelMichael!(minion_trigger),
    cards::ArchangelRaphael!(minion_trigger),
    cards::CarrionBeetles!(minion_trigger),
    cards::Dreadwing!(minion_trigger),
    cards::MiracleWorkers!(minion_trigger),
    cards::RedmaneHyena!(minion_trigger),
    cards::VileImp!(minion_trigger),
];

pub const UNIT_PROJECTILE_RULES: &[(&str, &str, UnitProjectileRuleSpec)] = &[
    cards::BoneSpear!(unit_projectile),
    cards::ColickyDragonettes!(unit_projectile),
];

pub const TURN_CHOICE_RULES: &[(&str, &str, TurnChoiceRuleSpec)] = &[
    cards::MoverOfMountains!(turn_choice),
    cards::HibernalLegion!(turn_choice),
    cards::LocustsOfIllyria!(turn_choice),
    cards::Regurgitator!(turn_choice),
    cards::Runeling!(turn_choice),
];

pub const GENESIS_ZONE_RULES: &[(&str, &str, GenesisZoneRuleSpec)] = &[
    cards::FrontierSettlers!(genesis_zone),
    cards::CauldronCrones!(genesis_zone),
    cards::EmberleafDryad!(genesis_zone),
    cards::ReedCordMeasurer!(genesis_zone),
];

pub const SEARCH_RULES: &[(&str, &str, SearchRuleSpec)] = &[
    cards::AssortedAnimals!(search),
    cards::CallToWar!(search),
    cards::HighlandPrincess!(search),
    cards::Haystack!(search),
];

pub const END_TURN_POLICY_RULES: &[(&str, TurnText, EndTurnPolicySpec)] = &[
    cards::ConquerorWorm!(end_turn_policy),
    cards::GneissgnathGnomes!(end_turn_policy),
    cards::PanoramaManticore!(end_turn_policy),
    cards::TorshammarTrinket!(end_turn_policy),
    cards::WarpSpasm!(end_turn_policy),
];

pub const START_TURN_POLICY_RULES: &[(&str, TurnText, StartTurnPolicySpec)] = &[
    cards::CraveGolem!(start_turn_policy),
    cards::GuileSirens!(start_turn_policy),
    cards::SeelieCourt!(start_turn_policy),
    cards::Seer!(start_turn_policy),
    cards::Treasure!(start_turn_policy),
    cards::UnseelieCourt!(start_turn_policy),
    cards::ToothFaeries!(start_turn_policy),
    cards::WeddingHall!(start_turn_policy),
];

pub const CARRIED_BY_BEAST_RULES: &[(&str, &str)] = &[cards::SirTomThumb!(carried_by_beast)];

pub const KILL_TRIGGER_POLICY_RULES: &[(&str, &str, KillTriggerPolicySpec)] =
    &[
        cards::WarpSpasm!(kill_trigger_policy),
    ];
