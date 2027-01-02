//! Which units an action counts as an action of.
//!
//! Codex, Interact and At Rest. A unit that activates a special ability
//! interacts with the realm, so it loses Stealth and can't drop anything until
//! the next turn. It isn't at rest until the Storyline is empty.
//!
//! The source of an ability decides this, never the unit an action happens to
//! name. A card in a hand or a cemetery, a site and an artifact have abilities
//! of their own, and no unit activates those. An artifact or a neighbour can
//! also give a unit an ability, and then that unit activates it. A unit tapped
//! to pay for an ability counts as activating it (Codex, Kill Credit).
use super::{Action, Activation, PullApartSource, SiteTarget};
use crate::artifact_activation::Holder;
use crate::state::{GameState, PlayerId, Unit};
use smallvec::{SmallVec, smallvec};

/// The units that act, found before the action resolves. Its costs can remove the source.
#[derive(Default)]
pub(crate) struct Actors {
    ids: SmallVec<[u16; 2]>,
    /// Sneak Thief: "stay Stealthed".
    stays_stealthed: bool,
}

impl Actors {
    pub(crate) fn unit(id: u16) -> Self {
        Self { ids: smallvec![id], stays_stealthed: false }
    }

    fn units(ids: impl IntoIterator<Item = u16>) -> Self {
        Self { ids: ids.into_iter().collect(), stays_stealthed: false }
    }

    /// Activate with these units. They aren't at rest while the effect resolves.
    /// They have interacted only once the activation is accepted.
    pub(crate) fn activate<E>(
        &self, state: &mut GameState, resolve: impl FnOnce(&mut GameState) -> Result<(), E>,
    ) -> Result<(), E> {
        let active = state.active_units.len();
        for &id in &self.ids {
            crate::resting::mark(state, id);
        }
        if let Err(error) = resolve(state) {
            state.active_units.truncate(active);
            return Err(error);
        }
        self.interact(state);
        Ok(())
    }

    fn interact(&self, state: &mut GameState) {
        for &id in &self.ids {
            if let Some(slot) = state.unit_index(id) {
                let unit = &mut state.units[slot];
                if self.stays_stealthed {
                    unit.turn_actions |= Unit::INTERACTED;
                } else {
                    unit.begin_interaction();
                }
            }
            // The effect can have brought in the first minion that checks who is at rest.
            crate::resting::mark(state, id);
        }
    }
}

/// Find the units that `player` acts with by declaring this action.
///
/// Both matches are exhaustive. A new ability has to state whose it is.
pub(crate) fn actors(state: &GameState, player: PlayerId, action: Action) -> Actors {
    // Activated abilities wait for an empty Storyline. A reply can share the
    // form of one, such as a site that a spell plays without the Avatar.
    if state.has_pending_response() {
        return Actors::default();
    }
    let avatar = || Actors::units(state.avatar_of(player).map(|avatar| avatar.id));
    match action {
        Action::ActivateAbility { source_id, ability } | Action::ActivateGranted { source_id, ability, .. } => {
            activators(state, player, source_id, ability)
        }
        // "Tap → Play or draw a site" belongs to the Avatar, whatever it does with the site.
        Action::AvatarDrawSite
        | Action::AvatarPlaySite { .. }
        | Action::AvatarPlayAtlasSite { .. }
        | Action::PlayCollectionSite { .. }
        | Action::PlaySiteCopy { .. }
        | Action::PullApart { source: PullApartSource::Site { .. } | PullApartSource::Avatar, .. }
        | Action::FloodAndTeleport { .. } => avatar(),
        // Only opens a choice that the player can still take back. The Avatar acts when it pays.
        Action::CopyFromCemetery { .. } => Actors::default(),
        Action::SummonEvil { source_id, .. }
        | Action::Constrict { source_id, .. }
        | Action::ShootRanged { unit_id: source_id, .. } => Actors::unit(source_id),
        Action::ActivateSite { target, .. } => match target {
            // Fae City taps a Faerie to pay.
            SiteTarget::Aim { unit_id, .. } => Actors::unit(unit_id),
            SiteTarget::None
            | SiteTarget::Element(_)
            | SiteTarget::Unit(_)
            | SiteTarget::Move { .. }
            | SiteTarget::Step { .. }
            | SiteTarget::Transform { .. }
            | SiteTarget::Site(_)
            | SiteTarget::Destination(_)
            | SiteTarget::Offering(_) => Actors::default(),
        },
        // Abilities of a site or of an artifact that no unit has to use.
        Action::TransformSite { .. }
        | Action::SiteAttack { .. }
        | Action::SpringTrap { .. }
        | Action::SpringTrapAt { .. }
        | Action::SpringTrapAlong { .. }
        | Action::SpringDirectionalTrap { .. }
        | Action::ClaimTreasure { .. } => Actors::default(),
        // Basic abilities don't interact. A strike, a shot or a spell does, and
        // combat and casting record that themselves when it happens.
        Action::MoveUnit { .. }
        | Action::MoveByPath { .. }
        | Action::MoveAndAttack { .. }
        | Action::AttackUnit { .. }
        | Action::AttackUnitAt { .. }
        | Action::AttackSite { .. }
        | Action::PickUp { .. }
        | Action::PickUpCargo { .. }
        | Action::Drop { .. }
        | Action::DropCargo { .. }
        | Action::CastSpell { .. }
        | Action::CastSpellFrom { .. }
        | Action::CastMinion { .. }
        | Action::CastMinionWithCaster { .. }
        | Action::CastCemeteryMinion { .. }
        | Action::CastByBanishment { .. }
        | Action::CastMagic { .. }
        | Action::CastMagicWithX { .. }
        | Action::CastCemeteryMagic { .. }
        | Action::CastSiteMagic { .. }
        | Action::CastPlunderedSiteMagic { .. }
        | Action::CastArtifact { .. }
        | Action::CastFacingArtifact { .. }
        | Action::CastCarriedArtifact { .. }
        | Action::CastAura { .. }
        | Action::CastBorderAura { .. } => Actors::default(),
        // The turn and its setup.
        Action::KeepHand | Action::Mulligan { .. } | Action::DrawChoice { .. } | Action::EndTurn => Actors::default(),
        // Replies to a choice that is already open.
        Action::OrderDrawTrigger { .. }
        | Action::ChooseCard { .. }
        | Action::SearchSpellbook
        | Action::ChooseFoundCard { .. }
        | Action::ChooseSacrifice { .. }
        | Action::ChooseSacrificeType { .. }
        | Action::Teleport { .. }
        | Action::TeleportFootprint { .. }
        | Action::ChooseDirection { .. }
        | Action::ChooseMovement { .. }
        | Action::ChooseTrapProjectile { .. }
        | Action::ChooseProjectileHit { .. }
        | Action::PathShot { .. }
        | Action::Pursue { .. }
        | Action::OrderPursuit { .. }
        | Action::ChoosePower { .. }
        | Action::ChooseWard { .. }
        | Action::ChooseDamage { .. }
        | Action::BoostSiteDamage { .. }
        | Action::ChooseDamagePrevention { .. }
        | Action::ChooseStepOrigin { .. }
        | Action::OrderWallCrossing { .. }
        | Action::OrderAttackedSite { .. }
        | Action::OrderAttackedSiteAura { .. }
        | Action::ChooseDamageRedirect { .. }
        | Action::ChooseDamageModifier { .. }
        | Action::DeclareDrawSplit { .. }
        | Action::OrderStartTrigger { .. }
        | Action::OrderStartSiteTrigger { .. }
        | Action::OrderStartArtifactTrigger { .. }
        | Action::ChooseArtifactPayment { .. }
        | Action::OrderStartAuraTrigger { .. }
        | Action::OrderStartTargetedTrigger { .. }
        | Action::OrderCastReaction { .. }
        | Action::OrderGrantedCastReaction { .. }
        | Action::OrderCastSiteReaction { .. }
        | Action::ChooseTarget { .. }
        | Action::ChooseSquare { .. }
        | Action::ChooseDeck { .. }
        | Action::ChooseBottom { .. }
        | Action::OrderDeathrite { .. }
        | Action::OrderKillTrigger { .. }
        | Action::ChooseKillDraw { .. }
        | Action::OrderArtifactDeathTrigger { .. }
        | Action::OrderSiteDeathTrigger { .. }
        | Action::OrderEndTrigger { .. }
        | Action::OrderEndSiteTrigger { .. }
        | Action::OrderEndAuraTrigger { .. }
        | Action::ChooseStep { .. }
        | Action::ChooseBearer { .. }
        | Action::ChooseRandomOutcome { .. }
        | Action::ChooseRandomDiscardKind { .. }
        | Action::ChooseHandCard { .. }
        | Action::ChooseSiteAffinity { .. }
        | Action::ChooseDeckOrder { .. }
        | Action::ChooseLookedDeckCard { .. }
        | Action::ChooseWake { .. }
        | Action::OrderSiteGenesis { .. }
        | Action::ChooseSiteGenesisTarget { .. }
        | Action::ChooseSiteGenesisToken { .. }
        | Action::ChooseGenesisTarget { .. }
        | Action::ChoosePlacement { .. }
        | Action::ChooseOptional { .. }
        | Action::DeclineTrapReactivation
        | Action::ChooseDestination { .. }
        | Action::ChooseSites { .. }
        | Action::ChooseDrag { .. }
        | Action::ChooseFacing { .. }
        | Action::ChoosePayment { .. }
        | Action::ChooseCost { .. }
        | Action::RaiseMinion { .. }
        | Action::ChooseUnitStep { .. }
        | Action::ChooseUnit { .. }
        | Action::ChooseUnitEffect { .. }
        | Action::ChooseEntityAt { .. }
        | Action::ChooseEntity { .. }
        | Action::ChooseArtifact { .. }
        | Action::OrderPassiveEntry { .. }
        | Action::OrderGenesis { .. }
        | Action::OrderGrantedGenesis { .. }
        | Action::OrderSummonSite { .. }
        | Action::OrderSummonAura { .. }
        | Action::AnimateAura { .. }
        | Action::PlaceAuraCopy { .. }
        | Action::PlaceOversized { .. }
        | Action::ShrinkAvatar { .. }
        | Action::ChooseProjectileOrigin { .. }
        | Action::CastBuriedMagic { .. }
        | Action::DeclineBuriedMagic
        | Action::DefendWithSite
        | Action::StrikeDefendingSite
        | Action::TapForReveal { .. }
        | Action::HideArtifact { .. }
        | Action::SummonRevealed { .. }
        | Action::BanishRevealed { .. }
        | Action::BottomRevealed { .. }
        | Action::CastFree { .. }
        | Action::FinishSelection
        | Action::Stitch { .. }
        | Action::DamagePart { .. }
        | Action::ChoosePlayer { .. }
        | Action::ChooseCemeteryCard { .. }
        | Action::CastCopiedMagic { .. }
        | Action::ChooseCaster { .. }
        | Action::ChooseCast { .. }
        | Action::ChooseMoveAttack { .. }
        | Action::Evade { .. }
        | Action::CastResponse { .. }
        | Action::PassDefenseResponses
        | Action::PassAttackResponses
        | Action::ChooseDefender { .. }
        | Action::Defend { .. }
        | Action::StayInFight { .. }
        | Action::AllocateDamage { .. }
        | Action::Intercept { .. }
        | Action::RespondToRip { .. }
        | Action::DrawFromCollection { .. }
        | Action::DeclineCollectionCast => Actors::default(),
    }
}

/// Find the units that activate `ability` of `source_id`.
fn activators(state: &GameState, player: PlayerId, source_id: u16, ability: Activation) -> Actors {
    match ability {
        // The card in hand or in a cemetery has the ability. The action names the
        // unit it transforms or sacrifices.
        Activation::TransformFromHand { .. } | Activation::SacrificeToSummon { .. } => Actors::default(),
        Activation::BanishFromCemetery { owner, index }
            if crate::catalog::special_actions::is_cemetery_ability(state, player, source_id, owner, index) =>
        {
            Actors::default()
        }
        // Rolling Boulder: "Units here have".
        Activation::Push { pusher_id, .. } => Actors::unit(pusher_id),
        Activation::StealArtifact { .. } => Actors { stays_stealthed: true, ..Actors::unit(source_id) },
        // Only opens a choice that the player can still take back. Lord of Lies acts
        // when he has both targets.
        Activation::StartFight => Actors::default(),
        // An artifact can take these forms too.
        Activation::Printed { .. }
        | Activation::Aim(_)
        | Activation::UnitAt { .. }
        | Activation::WithUnit { .. }
        | Activation::LaunchAt { .. }
        | Activation::StorePower { .. }
        | Activation::SpendPower(_)
        | Activation::BanishFromCemetery { .. } => from_source(state, source_id, ability),
        // The unit has the ability, printed or granted.
        Activation::BanishAt { .. }
        | Activation::Discard { .. }
        | Activation::TapForRoll { .. }
        | Activation::LaunchProjectile
        | Activation::SummonCompanion
        | Activation::ThrowUnit { .. }
        | Activation::PullUnit { .. }
        | Activation::CopyDeadMinion { .. }
        | Activation::DiscardForControl { .. }
        | Activation::BorrowSetAside
        | Activation::BanishForAbilities { .. }
        | Activation::DigestSite
        | Activation::TapForMana
        | Activation::DiscardAt { .. }
        | Activation::SwapSites { .. }
        | Activation::Search
        | Activation::PlayOrDrawSite
        | Activation::PlayAtlas { .. }
        | Activation::PlayAtlasInRift { .. }
        | Activation::RevealAtlas
        | Activation::FloodAndTeleport { .. }
        | Activation::PullApart { .. }
        | Activation::ApplyPenalty { .. }
        | Activation::FreeCaptive { .. }
        | Activation::BreakStealth
        | Activation::ThrowArtifact { .. } => Actors::unit(source_id),
    }
}

/// A unit activates its own ability. The text of an artifact says who has the artifact's.
fn from_source(state: &GameState, source_id: u16, ability: Activation) -> Actors {
    let Some(artifact) = state.artifact_source(source_id) else {
        return Actors::unit(source_id);
    };
    let helper = match ability {
        Activation::WithUnit { unit_id, .. } => Some(unit_id),
        Activation::LaunchAt { helper_id, .. } => Some(helper_id),
        _ => None,
    };
    // An animated artifact is a unit and activates what it keeps for itself.
    let itself = state.unit_index(artifact.id).map(|_| artifact.id);
    match artifact.card.artifact_activation().map_or(Holder::Itself, |rule| rule.holder()) {
        Holder::Itself => Actors::units(itself),
        Holder::Bearer => Actors::units(artifact.carried_by),
        Holder::UnitHere => Actors::units(helper),
        Holder::Crew => Actors::units(itself.into_iter().chain(artifact.carried_by).chain(helper)),
    }
}
