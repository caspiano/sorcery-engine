use crate::dsl::book;
use crate::dsl::cards;
use super::*;
use crate::dsl::printed::*;

pub(crate) const ARTIFACT_INCOME: &[Definition<ArtifactIncome>] =
    &[cards::EtherCore!(artifact_income)];

pub(crate) const ARTIFACT_LIABILITY: &[Definition<Liability>] = &[
    cards::NadirSeed!(artifact_liability),
    cards::BladeOfThorns!(artifact_liability),
];

pub(crate) const ARTIFACT_PULL: &[Definition<ArtifactPull>] = &[cards::RedRockOfRavannis!(artifact_pull)];

pub(crate) const DRAW_EFFECT: &[Definition<DrawEffect>] = &[
    cards::ChainsOfPrometheus!(draw_effect),
    cards::IronMaiden!(draw_effect),
];

pub(crate) const ARCHIVE_CYCLE: &[Definition<ArchiveCycle>] = &[cards::KairosTheArchivist!(archive_cycle)];

pub(crate) const MARKED_REWARD: &[Definition<MarkedReward>] = &[cards::TreasureMap!(marked_reward)];

pub(crate) const DOCUMENT_CAST: &[Definition<DocumentCast>] = &[
    cards::BookOfTheDead!(document_cast),
    cards::TheMalleusMaleficarum!(document_cast),
];

pub(crate) const STRIKE_RIDER: &[Definition<StrikeRider>] = &[cards::PeacemakerArbalest!(strike_rider)];
