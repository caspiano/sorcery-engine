#[cfg(test)]
mod origin_tests;
pub(crate) mod artifact;
pub(crate) mod costs;
pub(crate) mod destination_grant;
pub(crate) mod minion;
pub(crate) mod permanent;
pub(crate) mod reactions;
pub(crate) mod site_spellcaster;

use crate::ecs::site_genesis::Occurrence;
use crate::grid::{Loc, Region};
use crate::state::{GameState, PlayerId};

/// A Spellcaster that isn't a unit: an Omphalos or a site (Dream-Quest FAQ dadbf02c).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) enum Fixture {
    Artifact(u16),
    Site(Occurrence),
}

impl Fixture {
    /// A site is in both of its regions.
    pub(crate) fn shares_region(self, state: &GameState, at: Loc, other: Loc) -> bool {
        matches!(self, Self::Site(_)) && other.region != Region::Void
            || crate::ecs::geometry::locations_share_region(state, at, other)
    }
}

/// Every Spellcaster `player` controls that isn't a unit, and where it is.
pub(crate) fn fixtures(state: &GameState, player: PlayerId) -> impl Iterator<Item = (Fixture, Loc)> + '_ {
    let artifacts = state.artifacts.iter()
        .filter(move |artifact| permanent::omphalos_elements(artifact.card) != 0
            && state.artifact_controller(artifact) == Some(player)
            && !state.artifact_silenced_by_acid_rain(artifact))
        .map(|artifact| (Fixture::Artifact(artifact.id), Loc { sq: artifact.sq, region: artifact.region }));
    let sites = state.sites.iter().flatten()
        .filter(move |site| site_spellcaster::site_caster_for(state, player, site.sq).is_some())
        .map(|&site| (Fixture::Site(site.into()), Loc { sq: site.sq, region: Region::Surface }));
    artifacts.chain(sites)
}
