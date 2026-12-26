use crate::dsl::book;
use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub(crate) const SITE_ARRIVAL: &[Definition<SiteArrival>] = &[
    cards::ValleyOfDelight!(site_arrival),
    cards::PoisonedWell!(site_arrival),
];

pub(crate) const SITE_SACRIFICE: &[Definition<SiteSacrifice>] =
    &[cards::Sinkhole!(site_sacrifice)];

pub(crate) const TERRAIN_POLICY: &[Definition<TerrainPolicy>] = &[
    cards::PosternGate!(terrain_policy),
    cards::NoMansLand!(terrain_policy),
    cards::PerilousBridge!(terrain_policy),
    cards::GnomeHollows!(terrain_policy),
];

pub(crate) const SITE_ENGAGEMENT: &[Definition<SiteEngagement>] = &[
    cards::FreeCity!(site_engagement),
    cards::WizardsDen!(site_engagement),
];

pub(crate) const SITE_STACK: &[Definition<SiteStack>] = &[
    cards::TheBaseOfBabel!(site_stack),
    cards::TheApexOfBabel!(site_stack),
    cards::ErsatzPlatz!(site_stack),
];

pub(crate) const DESTINATION_PRICE: &[Definition<DestinationPrice>] = &[
    cards::Hamlet!(destination_price),
    cards::Town!(destination_price),
    cards::MajorCity!(destination_price),
    cards::Camelot!(destination_price),
    cards::DragonlordsLair!(destination_price),
];

pub(crate) const SITE_FLIGHT: &[Definition<SiteFlight>] =
    &[
        cards::CloudCity!(site_flight),
    ];

pub(crate) const SITE_OVERLAP: &[Definition<SiteOverlap>] = &[cards::TheVoid!(site_overlap)];

pub(crate) const SITE_CONTACT: &[Definition<SiteContact>] = &[
    cards::BottomlessPit!(site_contact),
    cards::BriarPatch!(site_contact),
];

pub(crate) const MOVEMENT_TRAP: &[Definition<MovementTrap>] = &[
    cards::SpringstemMeadow!(movement_trap),
    cards::Landslide!(movement_trap),
    cards::Avalanche!(movement_trap),
];

pub(crate) const SITE_EVENT: &[Definition<SiteEvent>] = &[
    cards::TrappersRest!(site_event),
    cards::VaultsOfZul!(site_event),
    cards::Maelström!(site_event),
    cards::TheEmpyrean!(site_event),
];

pub(crate) const TRAP_RULE: &[Definition<TrapRule>] = &[
    cards::Bouldermaw!(trap_rule),
    cards::IcicleDome!(trap_rule),
    cards::DeepSnow!(trap_rule),
];
