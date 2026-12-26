use crate::dsl::book;
use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub(crate) const ENTRY_HAND_OR_CONTROL: &[Definition<EntryCommand>] = &[
    cards::MorganaLeFay!(entry_hand_or_control),
    cards::CourtesanThaïs!(entry_hand_or_control),
];

pub(crate) const UNIT_TRAIT: &[Definition<UnitTrait>] = &[
    cards::AzuridgeCaravan!(unit_trait),
    cards::RhittaGawrOfSnowdonia!(unit_trait),
];

pub(crate) const END_SITE_REMOVAL: &[Definition<EndSiteRemoval>] = &[cards::LordOfTheVoid!(end_site_removal)];

pub(crate) const TOP_ACCESS: &[Definition<TopAccess>] = &[
    cards::Merlin!(top_access),
    cards::DoomsdayCult!(top_access),
];

pub(crate) const BODY_SHAPE: &[Definition<BodyShape>] = &[
    cards::Jormungand!(body_shape),
    cards::MountainGiant!(body_shape),
    cards::Megamoeba!(body_shape),
    cards::Aethermoeba!(body_shape),
];

pub(crate) const SITE_EXCHANGE: &[Definition<SiteExchange>] = &[cards::AtlasWanderers!(site_exchange)];

pub(crate) const ENCOUNTER_GENESIS: &[Definition<EncounterGenesis>] = &[
    cards::ArjaroExorcist!(encounter_genesis),
    cards::InstigatorImp!(encounter_genesis),
];

pub(crate) const AIM: &[(&str, &str, Aim)] = {
    use AimCost::*;
    &[
        cards::BalorOfTheEvilEye!(aim),
        cards::Cherubim!(aim),
        cards::FlametongueNewt!(aim),
        cards::MesterStoorWorm!(aim),
        cards::SunspearTribe!(aim),
    ]
};

pub(crate) const UNIT_ACTION: &[Definition<UnitAction>] = &[
    cards::Asmodeus!(unit_action),
    cards::FarEastAssassin!(unit_action),
];

pub(crate) const END_MOVEMENT: &[Definition<EndMovement>] = &[
    cards::Aino!(end_movement),
    cards::LordOfGreed!(end_movement),
];

pub(crate) const UNIT_RESPONSE: &[Definition<UnitResponse>] = &[
    cards::BridgeTroll!(unit_response),
    cards::GhostShip!(unit_response),
    cards::LordOfDestruction!(unit_response),
];

pub(crate) const TETHER: &[Definition<Tether>] = &[cards::CerberusInChains!(tether)];

pub(crate) const WATER_PURSUIT: &[Definition<WaterPursuit>] = &[cards::GiantShark!(water_pursuit)];

pub(crate) const PLUNDER_RULE: &[Definition<PlunderRule>] = &[
    cards::SeaRaider!(plunder_rule),
    cards::CaptainBaldassare!(plunder_rule),
];

pub(crate) const INHERITANCE: &[Definition<Inheritance>] = &[cards::GrigoriRasputin!(inheritance)];

pub(crate) const REVEAL_GENESIS: &[Definition<RevealGenesis>] = &[
    cards::FriskyRedSquirrel!(reveal_genesis),
    cards::TheInquisition!(reveal_genesis),
];

pub(crate) const SUMMON_WHEN_SEEN: &[Definition<SightTrigger>] = &[cards::TheInquisition!(summon_when_seen)];

pub(crate) const SITE_DEFENCE: &[Definition<SiteDefence>] =
    &[cards::OrderOfTheSacredOak!(site_defence)];
