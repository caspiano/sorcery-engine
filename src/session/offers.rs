//! Adapt engine-only positions to detached choices. Only the host retains replies.
use crate::engine::Activation;
use crate::engine::PullApartSource;
use super::*;
use crate::ecs::observation::policy_from_offers;

/// Additional requests indexed by [Choice::Special]. Positions in engine storage
/// are private. The server retains the matching action for each choice.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub enum SpecialChoice {
    /// Pick up or drop this group together. Both lists contain live IDs.
    Cargo {
        /// Acting unit ID.
        carrier: u16,
        /// True for pickup and false for drop.
        pickup: bool,
        /// Sorted artifact IDs.
        artifacts: Vec<u16>,
        /// Sorted passenger IDs.
        units: Vec<u16>,
    },
    /// Commit to using this source before learning its atlas destinations.
    CommitAtlas {
        /// Activating unit ID. The next decision is restricted to its placements or reveal.
        source: u16,
    },
}

/// A simultaneous load. IDs in each list are sorted and contain no board slots.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub struct CargoMenu {
    /// Live carrier ID.
    pub carrier: u16,
    /// Pickup when true, drop otherwise.
    pub pickup: bool,
    /// Eligible artifact IDs.
    pub artifacts: Vec<u16>,
    /// Eligible passenger IDs.
    pub passengers: Vec<u16>,
    /// Maximum number of passengers in this load.
    pub passenger_limit: usize,
}

impl CargoMenu {
    fn from_group(group: crate::game::CargoGroup<'_>) -> Self {
        let mut artifacts: Vec<_> = group.artifacts().collect();
        let mut passengers: Vec<_> = group.passengers().collect();
        artifacts.sort_unstable();
        passengers.sort_unstable();
        Self { carrier: group.carrier(), pickup: group.is_pickup(), artifacts, passengers,
            passenger_limit: group.passenger_limit() }
    }

    fn valid(&self, selected: u64) -> bool {
        let riders = selected >> self.artifacts.len();
        selected != 0 && riders >> self.passengers.len() == 0
            && riders.count_ones() as usize <= self.passenger_limit
    }

    pub(super) fn resolve(&self, state: &GameState, viewer: Player, selected: u64) -> Option<Action> {
        if !self.valid(selected) { return None; }
        let pick = |ids: &[u16], bits: u64| ids.iter().enumerate()
            .filter_map(|(i, &id)| (bits & (1 << i) != 0).then_some(id)).collect::<Vec<_>>();
        state.grouped_actions(viewer.into()).cargo.iter()
            .find(|g| g.carrier() == self.carrier && g.is_pickup() == self.pickup)?
            .select(&pick(&self.artifacts, selected),
                    &pick(&self.passengers, selected >> self.artifacts.len()))
    }
}

impl Decision {
    /// Match a route to its unit and destination. A full packed prefix
    /// may still have more steps, including on the way to a defense.
    /// During a ContinueRoute choice this submits additional steps for
    /// the same unit. The declaration remains open until FinishSelection.
    pub fn route_choice(&self, unit_id: u16, path: MovePath) -> Option<Choice> {
        if let Some(crate::engine::ChoicePurpose::ContinueRoute { unit_id: id }) = self.view.choice_purpose {
            let visible = self.view.visible_choices.iter().position(|a| *a == Action::FinishSelection)?;
            return (id == unit_id && !path.is_empty()).then_some(Choice::Route { visible, path });
        }
        let dest = path.destination();
        let mut prefix = None;
        for visible in 0..self.view.visible_choices.len() {
            let Some((id, offered)) = self.route_option(visible) else { continue };
            if id != unit_id { continue; }
            if offered == dest { return Some(Choice::Route { visible, path }); }
            if path.len() == MovePath::CAPACITY && offered.is_some() { prefix = Some(visible); }
        }
        let visible = prefix?;
        Some(Choice::Route { visible, path })
    }

    pub(super) fn route_option(&self, visible: usize) -> Option<(u16, Option<crate::grid::Loc>)> {
        match *self.view.visible_choices.get(visible)? {
            Action::MoveByPath { unit_id, path, attack: None } => Some((unit_id, path.destination())),
            Action::MoveUnit { unit_id, dest } => Some((unit_id, Some(dest))),
            _ => None,
        }
    }

    pub(super) fn route_action(&self, visible: usize, path: MovePath) -> Option<Action> {
        if let Some(crate::engine::ChoicePurpose::ContinueRoute { unit_id }) = self.view.choice_purpose {
            return (!path.is_empty() && self.view.visible_choices.get(visible) == Some(&Action::FinishSelection))
                .then_some(Action::MoveByPath { unit_id, path, attack: None });
        }
        let (unit_id, offered) = self.route_option(visible)?;
        let prefix = path.len() == MovePath::CAPACITY && offered.is_some();
        (prefix || path.destination() == offered)
            .then_some(Action::MoveByPath { unit_id, path, attack: None })
    }

    /// Encode a nonempty selection of live IDs from one compact cargo menu.
    pub fn cargo_choice(&self, group: usize, artifacts: &[u16], passengers: &[u16]) -> Option<Choice> {
        let menu = self.cargo.get(group)?;
        let mask = |ids: &[u16], picks: &[u16]| picks.iter().try_fold(0u64, |bits, id| {
            let bit = 1 << ids.binary_search(id).ok()?;
            (bits & bit == 0).then_some(bits | bit)
        });
        let selected = mask(&menu.artifacts, artifacts)?
            | (mask(&menu.passengers, passengers)? << menu.artifacts.len());
        menu.valid(selected).then_some(Choice::Cargo { group, selected })
    }
}

#[derive(Clone, Copy)]
pub(super) enum Reply {
    Apply(Action),
    Commit(u16),
}

fn cargo(
    state: &GameState,
    carrier: u16,
    pickup: bool,
    artifacts: u16,
    units: u64,
) -> SpecialChoice {
    fn ids(mut bits: u64, id: impl Fn(usize) -> u16) -> Vec<u16> {
        let mut result = Vec::with_capacity(bits.count_ones() as usize);
        while bits != 0 {
            result.push(id(bits.trailing_zeros() as usize));
            bits &= bits - 1;
        }
        result.sort_unstable();
        result
    }
    SpecialChoice::Cargo {
        carrier,
        pickup,
        artifacts: ids(artifacts.into(), |i| state.artifacts[i].id),
        units: ids(units, |i| state.units[i].id),
    }
}

pub(super) fn commit_reveals_atlas(state: &GameState, source: u16) -> bool {
    let Some(index) = state.unit_index(source) else {
        return false;
    };
    let card = state.units[index].card;
    card.plays_only_from_atlas()
        || card.genesis_zone_rule()
            == Some(crate::catalog::genesis_zones::GenesisZoneRule::TapPlayTopSiteMoveLoseAbility)
}

fn atlas_source(state: &GameState, player: u8, action: Action) -> Option<u16> {
    match action {
        Action::AvatarPlayAtlasSite { .. }
        | Action::PlaySiteCopy { hand_idx: None, .. }
        | Action::PullApart { source: PullApartSource::Site { hand_idx: None, .. }, .. } => Some(state.avatar_of(player)?.id),
        Action::ActivateAbility { source_id, ability: Activation::RevealAtlas } => Some(source_id),
        Action::ActivateAbility { source_id, ability: Activation::PlayAtlas { .. } | Activation::PlayAtlasInRift { .. } } if !state.has_pending_response() => Some(source_id),
        _ => None,
    }
}

impl Session {
    pub(super) fn project_decision(&self, viewer: Player, seat: Player) -> Decision {
        let state = &self.state;
        let player = u8::from(seat);
        let mut actions = Vec::new();
        let groups = crate::actions::adaptive(state, viewer.into(), &*crate::RULES, &mut actions);
        let menus = if self.atlas.is_none() {
            groups.into_iter().map(CargoMenu::from_group).collect()
        } else { Vec::new() };
        let mut mapped = Vec::new();
        let mut extra = smallvec::SmallVec::<[Action; 2]>::new();
        let mut committed = smallvec::SmallVec::<[Action; 2]>::new();
        let hidden = state.players[usize::from(player)]
            .revealed_atlas_top()
            .is_none();
        for &action in &actions {
            if let Some(source) = atlas_source(state, player, action) {
                if self.atlas == Some(source) {
                    committed.push(action);
                } else if hidden
                    && !mapped
                        .iter()
                        .any(|(_, reply)| matches!(reply,Reply::Commit(id) if *id==source))
                {
                    mapped.push((SpecialChoice::CommitAtlas { source }, Reply::Commit(source)));
                } else if !hidden {
                    extra.push(action);
                }
                continue;
            }
            let option = match action {
                Action::PickUpArtifacts { unit_id, slots }
                | Action::DropArtifacts { unit_id, slots } => cargo(
                    state,
                    unit_id,
                    matches!(action, Action::PickUpArtifacts { .. }),
                    slots,
                    0,
                ),
                Action::PickUpCargo {
                    unit_id,
                    artifacts,
                    units,
                }
                | Action::DropCargo {
                    unit_id,
                    artifacts,
                    units,
                } => cargo(
                    state,
                    unit_id,
                    matches!(action, Action::PickUpCargo { .. }),
                    artifacts,
                    units,
                ),
                // Main and opening site plays already went through the policy
                // validator. A suspended genesis prompt has its own legal list.
                Action::AvatarDrawSite
                | Action::AvatarPlaySite { .. }
                | Action::PlaySiteCopy {
                    hand_idx: Some(_), ..
                }
                | Action::PullApart { source: PullApartSource::Site { hand_idx: Some(_), .. }, .. } if state.has_pending_response() => {
                    extra.push(action);
                    continue;
                }
                _ => continue,
            };
            mapped.push((option, Reply::Apply(action)));
        }
        if self.atlas.is_some() {
            actions.clear();
            mapped.clear();
            extra = committed;
        }
        let mut stolen = Vec::new();
        let mut view = policy_from_offers(state, viewer, &*crate::RULES, actions, Some(&mut stolen));
        for action in extra {
            if !view.visible_choices.contains(&action) {
                view.visible_choices.push(action);
            }
        }
        if let Some(controlled) = &mut view.controlled
            && controlled.viewer == seat
        {
            controlled.visible_choices.clone_from(&view.visible_choices);
        }
        let (special, replies) = mapped.into_iter().unzip();
        Decision {
            identity: self.identity.clone(),
            revision: self.revision,
            seat,
            view,
            special,
            cargo: menus,
            replies,
            stolen: stolen.into_boxed_slice(),
        }
    }
}

impl Session {
    /// Audit a current request against the full legal action list.
    ///
    /// This diagnostic repeats expansion and scans reply mappings. Results may
    /// contain hidden information. Never send them or their count to a client.
    /// A blind atlas commitment represents all its destinations until the next
    /// decision. After commitment only that source is eligible.
    pub fn unrepresented_actions(&self, request: &Decision) -> Result<Vec<Action>, SubmitError> {
        let mut missing = Vec::new();
        self.audit_projection(request, |action| missing.push(action))?;
        Ok(missing)
    }

    // Check both directions against one independent expansion. A positive cursor
    // match proves membership. Sorted choices, duplicates and blind commitments
    // can break order, so a cursor miss always falls back to exact membership.
    fn audit_projection(
        &self, request: &Decision, mut missing: impl FnMut(Action),
    ) -> Result<bool, SubmitError> {
        if request.revision != self.revision || !Arc::ptr_eq(&request.identity, &self.identity) {
            return Err(SubmitError::Stale);
        }
        let mut offers = Vec::new();
        let groups = crate::actions::adaptive(&self.state, request.view.viewer.into(), &*crate::RULES, &mut offers);
        let menus = groups.into_iter().filter(|_| self.atlas.is_none()).map(CargoMenu::from_group);
        if !menus.eq(request.cargo.iter().cloned()) {
            return Err(SubmitError::InvalidChoice);
        }
        let seat = request.seat.into();
        if let Some(source) = self.atlas {
            offers.retain(|&a| atlas_source(&self.state, seat, a) == Some(source));
        }
        let mut visible = request.view.visible_choices.iter().peekable();
        let mut stolen = request.stolen.iter().peekable();
        let mut special = request.replies.iter().filter_map(|reply| match reply {
            Reply::Apply(action) => Some(action),
            Reply::Commit(_) => None,
        }).peekable();
        for &action in &offers {
            if visible.next_if(|&&a| a == action).is_some()
                || stolen.next_if(|&&a| a == action).is_some()
                || special.next_if(|&&a| a == action).is_some()
            {
                continue;
            }
            let source = atlas_source(&self.state, seat, action);
            if !request.view.visible_choices.contains(&action)
                && !request.stolen.contains(&action)
                && !request.replies.iter().any(|reply| match reply {
                    Reply::Apply(a) => *a == action,
                    Reply::Commit(id) => source == Some(*id),
                })
            {
                missing(action);
            }
        }
        Ok(visible.all(|a| offers.contains(a)))
    }
}

/// Host-only validation failure. Do not forward private coverage diagnostics to clients.
#[derive(Debug, PartialEq, Eq)]
pub enum ProjectionError {
    /// An expired decision or a decision from another session.
    Stale,
    /// A decision with no reply available.
    NoChoices,
    /// The public action list includes a choice outside the current offers.
    IllegalVisible,
    /// The compact cargo menus do not describe the available loads.
    InvalidCargo,
    /// Some legal actions lack a public reply mapping.
    Incomplete {
        /// Number of missing mappings, for host diagnostics only.
        missing: usize,
    },
}

impl std::fmt::Display for ProjectionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidCargo => f.write_str("invalid cargo menus"),
            Self::IllegalVisible => f.write_str("illegal visible action"),
            Self::Stale => f.write_str("stale decision"),
            Self::NoChoices => f.write_str("decision has no choices"),
            Self::Incomplete { missing } => write!(f, "{missing} legal actions lack a reply mapping"),
        }
    }
}

impl std::error::Error for ProjectionError {}

impl Session {
    /// Verify the current request covers all legal actions and offers only legal visible actions.
    /// Repeats expansion. Use [Self::unrepresented_actions] for the private list.
    pub fn check_projection(&self, request: &Decision) -> Result<(), ProjectionError> {
        let mut missing = 0;
        let legal = self.audit_projection(request, |_| missing += 1)
            .map_err(|err| match err {
                SubmitError::Stale => ProjectionError::Stale,
                _ => ProjectionError::InvalidCargo,
            })?;
        if !request.has_choices() {
            Err(ProjectionError::NoChoices)
        } else if missing > 0 {
            Err(ProjectionError::Incomplete { missing })
        } else if !legal {
            Err(ProjectionError::IllegalVisible)
        } else {
            Ok(())
        }
    }
}

use super::{Choice, EntityRef};
use crate::actions::{CastSource, CostChoice, HandChoice, OptionalEffect, SearchPick};
use crate::cards::CardId;
use crate::engine::DeckChoice;

/// Where a legal [Choice] originates, in Sorcery: Contested Realm terms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
#[cfg_attr(feature = "ecs-replay", serde(tag = "type", rename_all = "snake_case"))]
#[non_exhaustive]
pub enum ChoiceSource {
    /// A Unit, Artifact, Aura or Site in the Realm (including the Void).
    Realm {
        /// Originating realm entity.
        entity: EntityRef,
    },
    /// A card slot in the acting seat's Hand.
    Hand {
        /// Zero-based index in the acting seat's hand.
        index: usize,
    },
    /// A card in a Cemetery.
    Cemetery {
        /// Owner of the cemetery pile.
        owner: Player,
        /// Zero-based index in that cemetery.
        index: usize,
    },
    /// A card in the Collection.
    Collection {
        /// Card identity in the collection.
        card: CardId,
    },
    /// The Spellbook or Atlas pile (draw, search or top-of-deck play).
    Deck {
        /// Which deck pile.
        deck: DeckChoice,
    },
    /// A spell held by a Pith Imp (`Choice::Stolen`).
    Stolen {
        /// Zero-based index into `observation().stolen_choices`.
        index: usize,
    },
    /// A turn, phase or modal prompt reply with no single card source.
    Prompt,
}

fn cast_source(source: CastSource, seat: Player) -> ChoiceSource {
    match source {
        CastSource::Hand(index) => ChoiceSource::Hand { index },
        CastSource::Cemetery(index) | CastSource::Plundered(index) => {
            ChoiceSource::Cemetery { owner: seat, index }
        }
        CastSource::BanishForCopy { owner, index } => ChoiceSource::Cemetery {
            owner: Player::try_from(owner).unwrap_or(seat),
            index,
        },
        CastSource::Collection(card) => ChoiceSource::Collection { card },
        CastSource::SpellbookTop(_) => ChoiceSource::Deck {
            deck: DeckChoice::Spellbook,
        },
        CastSource::Document { artifact_id, .. } => ChoiceSource::Realm {
            entity: EntityRef::Artifact(artifact_id),
        },
        CastSource::Stolen(index) => ChoiceSource::Stolen { index },
        CastSource::Private(_) => ChoiceSource::Prompt,
    }
}

fn action_source(action: Action, seat: Player) -> ChoiceSource {
    let unit = |id: u16| ChoiceSource::Realm { entity: EntityRef::Unit(id) };
    let artifact = |id: u16| ChoiceSource::Realm { entity: EntityRef::Artifact(id) };
    let site = |sq: u8| ChoiceSource::Realm { entity: EntityRef::Site(sq) };
    let aura = |id: u16| ChoiceSource::Realm { entity: EntityRef::Aura(id) };

    match action {
        // Hand-sourced plays, casts and discards.
        Action::CastMinion { hand_idx, .. }
        | Action::CastMagic { hand_idx, .. }
        | Action::CastMagicWithX { hand_idx, .. }
        | Action::CastArtifact { hand_idx, .. }
        | Action::CastCarriedArtifact { hand_idx, .. }
        | Action::CastAura { hand_idx, .. }
        | Action::CastBorderAura { hand_idx, .. } => ChoiceSource::Hand {
            index: usize::from(hand_idx),
        },
        Action::AvatarPlaySite { hand_idx, .. }
        | Action::CastSiteMagic { hand_idx, .. }
        | Action::PlaySiteCopy { hand_idx: Some(hand_idx), .. }
        | Action::CastMinionWithCaster { hand_idx, .. }
        | Action::CastFacingArtifact { hand_idx, .. }
        | Action::SummonEvil { hand_idx, .. } => ChoiceSource::Hand { index: hand_idx },
        Action::PlaySiteCopy { hand_idx: None, .. }
        | Action::AvatarPlayAtlasSite { .. }
        | Action::AvatarDrawSite => ChoiceSource::Deck {
            deck: DeckChoice::Atlas,
        },
        Action::PullApart { source, .. } => match source {
            PullApartSource::Site { hand_idx: Some(index), .. } => ChoiceSource::Hand { index },
            PullApartSource::Site { hand_idx: None, .. } => ChoiceSource::Deck {
                deck: DeckChoice::Atlas,
            },
            PullApartSource::Avatar => ChoiceSource::Prompt,
        },
        Action::CastSpell { source, .. }
        | Action::CastSpellFrom { source, .. }
        | Action::CastResponse { source, .. } => cast_source(source, seat),
        Action::ChooseHandCard { choice } => match choice {
            HandChoice::Discard { hand_idx }
            | HandChoice::Banish { hand_idx, .. }
            | HandChoice::Transform { hand_idx, .. } => ChoiceSource::Hand { index: hand_idx },
            _ => ChoiceSource::Prompt,
        },
        Action::ChooseCost { choice: CostChoice::OfferHand { hand_idx } } => {
            ChoiceSource::Hand { index: hand_idx }
        }

        // Cemetery-sourced plays.
        Action::CastCemeteryMinion { cemetery_idx, .. }
        | Action::CastCemeteryMagic { cemetery_idx, .. }
        | Action::CastPlunderedSiteMagic { cemetery_idx, .. }
        | Action::CastByBanishment { cemetery_idx, .. } => ChoiceSource::Cemetery {
            owner: seat,
            index: cemetery_idx,
        },
        Action::CastBuriedMagic { owner, cemetery_idx, .. } => ChoiceSource::Cemetery {
            owner: Player::try_from(owner).unwrap_or(seat),
            index: cemetery_idx,
        },

        // Collection-sourced plays.
        Action::PlayCollectionSite { card, .. } | Action::DrawFromCollection { card } => {
            ChoiceSource::Collection { card }
        }

        // Deck-sourced draws and searches.
        Action::DrawChoice { deck } | Action::ChooseDeck { deck: Some(deck) } => {
            ChoiceSource::Deck { deck }
        }
        Action::SearchSpellbook => ChoiceSource::Deck {
            deck: DeckChoice::Spellbook,
        },
        Action::ChooseFoundCard { card: Some(pick) } => match pick {
            SearchPick::Hand(index) => ChoiceSource::Hand { index },
            SearchPick::Cemetery(c) => ChoiceSource::Cemetery {
                owner: Player::try_from(c.owner).unwrap_or(seat),
                index: c.index,
            },
            SearchPick::Collection { card, .. } => ChoiceSource::Collection { card },
            SearchPick::Spellbook(_) | SearchPick::SpellbookOccurrence { .. } => {
                ChoiceSource::Deck {
                    deck: DeckChoice::Spellbook,
                }
            }
        },

        // Unit-sourced Realm actions.
        Action::MoveUnit { unit_id, .. }
        | Action::MoveByPath { unit_id, .. }
        | Action::Teleport { unit_id, .. }
        | Action::TeleportFootprint { unit_id, .. }
        | Action::ShootRanged { unit_id, .. }
        | Action::TapForReveal { unit_id }
        | Action::ChooseWake { unit_id, .. }
        | Action::PickUp { unit_id, .. }
        | Action::Drop { unit_id, .. }
        | Action::PickUpArtifacts { unit_id, .. }
        | Action::DropArtifacts { unit_id, .. }
        | Action::PickUpCargo { unit_id, .. }
        | Action::DropCargo { unit_id, .. }
        | Action::Intercept { unit_id: Some(unit_id) } => unit(unit_id),
        Action::AttackUnit { attacker_id, .. }
        | Action::AttackUnitAt { attacker_id, .. }
        | Action::AttackSite { attacker_id, .. }
        | Action::MoveAndAttack { attacker_id, .. }
        | Action::ChooseMoveAttack { attacker_id, .. } => unit(attacker_id),
        Action::ActivateAbility { source_id, .. }
        | Action::CopyFromCemetery { source_id }
        | Action::Pursue { source_id, .. }
        | Action::Constrict { source_id, .. } => unit(source_id),
        Action::ChooseOptional {
            effect: OptionalEffect::Trigger { source_id },
            ..
        } => unit(source_id),

        // Artifact-sourced Realm actions.
        Action::HideArtifact { artifact_id }
        | Action::ClaimTreasure { artifact_id }
        | Action::ChooseFacing { artifact_id, .. } => artifact(artifact_id),

        // Site-sourced Realm actions.
        Action::ActivateSite { sq, .. }
        | Action::SpringTrap { sq, .. }
        | Action::SpringTrapAt { sq, .. }
        | Action::SpringTrapAlong { sq, .. }
        | Action::SpringDirectionalTrap { sq, .. }
        | Action::FloodAndTeleport { sq }
        | Action::TransformSite { sq } => site(sq),
        Action::SiteAttack { at, .. } => site(at.sq),

        // Aura-sourced Realm actions.
        Action::AnimateAura { aura_id: Some(id) } => aura(id),

        // Everything else is a turn, phase or modal prompt reply.
        _ => ChoiceSource::Prompt,
    }
}

impl Decision {
    /// Return the Codex source of a legal [Choice], or `None` if out of bounds.
    pub fn choice_source(&self, choice: Choice) -> Option<ChoiceSource> {
        match choice {
            Choice::Visible(i) => {
                let &action = self.view.visible_choices.get(i)?;
                Some(action_source(action, self.seat))
            }
            Choice::Route { visible, path } => Some(action_source(self.route_action(visible, path)?, self.seat)),
            Choice::Stolen(i) => {
                self.view.stolen_choices.get(i)?;
                Some(ChoiceSource::Stolen { index: i })
            }
            Choice::Special(i) => match self.special.get(i)? {
                SpecialChoice::Cargo { carrier, .. } => Some(ChoiceSource::Realm {
                    entity: EntityRef::Unit(*carrier),
                }),
                SpecialChoice::CommitAtlas { source } => Some(ChoiceSource::Realm {
                    entity: EntityRef::Unit(*source),
                }),
            },
            Choice::Cargo { group, .. } => {
                let menu = self.cargo.get(group)?;
                Some(ChoiceSource::Realm {
                    entity: EntityRef::Unit(menu.carrier),
                })
            }
        }
    }

    /// Return all legal `Visible`, `Stolen`, and `Special` choices originating from `source`.
    pub fn choices_from(&self, source: ChoiceSource) -> Vec<Choice> {
        let mut out = Vec::new();
        for (i, &action) in self.view.visible_choices.iter().enumerate() {
            if action_source(action, self.seat) == source {
                out.push(Choice::Visible(i));
            }
        }
        if let ChoiceSource::Stolen { index } = source {
            if index < self.view.stolen_choices.len() {
                out.push(Choice::Stolen(index));
            }
        }
        for (i, special) in self.special.iter().enumerate() {
            let s = match special {
                SpecialChoice::Cargo { carrier, .. } => ChoiceSource::Realm {
                    entity: EntityRef::Unit(*carrier),
                },
                SpecialChoice::CommitAtlas { source } => ChoiceSource::Realm {
                    entity: EntityRef::Unit(*source),
                },
            };
            if s == source {
                out.push(Choice::Special(i));
            }
        }
        out
    }
}
