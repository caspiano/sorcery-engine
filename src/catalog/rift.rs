use crate::cards::Thresholds;
use crate::ecs::geometry;
use crate::effects::{EffectCtx, HookKind, ScriptRegistry, TraceHit};
use crate::engine::{Action, PullApartSource};
use crate::grid::{ALL_SQUARES_MASK, NUM_SQUARES, Loc, Region, adjacent_area, bit, nearby_mask};
use crate::stackvec::StackVec;
use crate::sites::placement::{Anchor, Spot};
use crate::state::{GameState, PerUnit, Phase, PlayerId, Site, Unit};

pub use crate::grid::CardinalDirection as RiftDirection;

pub(crate) struct RiftShift {
    sites: StackVec<(u8, u8, Site), 4>,
}

impl RiftShift {
    pub(crate) fn plan(state: &GameState, sq: u8, direction: RiftDirection) -> Option<Self> {
        if sq as usize >= NUM_SQUARES {
            return None;
        }
        // A site on the other side of the seam must stay put.
        state.sites[sq as usize]?;
        state.sites[direction.step(sq, -1)? as usize]?;
        let mut sites = StackVec::new();
        let mut from = sq;
        while let Some(site) = state.sites[from as usize] {
            if !crate::movement::site::site_can_move(state, &site) {
                return None;
            }
            let to = direction.step(from, 1)?;
            sites.push((from, to, site));
            from = to;
        }

        // The contiguous run fills its first void, and the source fills the seam.
        let terrain = state.terrain_masks();
        let shift = Self { sites };
        crate::movement::site::preserves_void(state, terrain, terrain.void & !bit(from), |sq| {
            shift.destination_of(sq)
        }).then_some(shift)
    }

    pub(crate) fn destination_of(&self, sq: u8) -> u8 {
        self.sites.iter().find(|(from, _, _)| *from == sq).map_or(sq, |(_, to, _)| *to)
    }

    /// Whether the gap at `sq` is still next to what the site has to be next to, which can slide along.
    fn opens_beside(&self, state: &GameState, anchor: Anchor, sq: u8) -> bool {
        adjacent_area(anchor.after(self), state.edges_connected()) & bit(sq) != 0
    }

    pub(crate) fn apply<const TRACE: bool>(
        self,
        state: &mut GameState,
        actor: PlayerId,
        trace: &mut Vec<TraceHit>,
    ) {
        let changed = self.sites.iter().fold(0, |mask, (from, _, _)| mask | bit(*from));
        let reactions = crate::sites::rules::vindictive_reactions(state, actor, changed);
        let filled = self.sites.last().expect("at least one shifting site").1;
        let mut destinations = [None; NUM_SQUARES];
        for &(from, to, _) in &self.sites {
            destinations[from as usize] = Some(to);
            state.sites[from as usize] = None;
        }
        for &(from, to, mut site) in &self.sites {
            site.sq = to;
            state.sites[to as usize] = Some(site);
            if TRACE {
                trace.push(TraceHit {
                    card: site.card,
                    controller: site.controller,
                    hook_kind: HookKind::SiteShift { from, to, actor },
                });
            }
        }
        crate::movement::site::shift_occupants(state, &destinations, Some(filled), None);
        crate::sites::rules::resolve_vindictive::<TRACE>(
            state, actor, &reactions, 3, HookKind::SiteMoved, trace,
        );
    }
}

/// Seams in `allowed` squares whose gap ends up next to `beside`.
pub(crate) fn legal_shifts(
    state: &GameState,
    allowed: u32,
    beside: Option<Anchor>,
) -> impl Iterator<Item = (u8, RiftDirection)> + '_ {
    (0..NUM_SQUARES as u8)
        .filter(move |&sq| allowed & bit(sq) != 0 && state.sites[sq as usize].is_some())
        .flat_map(move |sq| {
            RiftDirection::ALL.into_iter().filter_map(move |direction| {
                RiftShift::plan(state, sq, direction)
                    .filter(|shift| beside.is_none_or(|anchor| shift.opens_beside(state, anchor, sq)))
                    .map(|_| (sq, direction))
            })
        })
}

fn rift_quote(state: &GameState, avatar: &Unit) -> Option<(u16,i16)> {
    let crate::generated_rule_permissions::RiftAction::SplitAndDamageNearRubble {earth, fire, mana, damage} = avatar.card.rift_action()?;
    (state.phase == Phase::Main && !avatar.silenced && !avatar.is_disabled()
        && state.available_mana(avatar.controller) >= mana
        && state.thresholds_of(avatar.controller).meets(Thresholds {air:0,earth,fire,water:0}))
        .then_some((mana,damage))
}

pub(crate) fn offer_activation(state: &GameState, avatar: &Unit, out: &mut Vec<Action>) {
    if rift_quote(state, avatar).is_some() {
        out.extend(legal_shifts(state, ALL_SQUARES_MASK, None).map(|(sq, direction)| {
            Action::PullApart { source: PullApartSource::Avatar, sq, direction }
        }));
    }
}

pub(crate) fn pull_apart<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    player: PlayerId,
    source: PullApartSource,
    sq: u8,
    direction: RiftDirection,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) -> Result<(), &'static str> {
    match source {
        PullApartSource::Avatar =>
            activate::<TRACE, R>(state, player, sq, direction, registry, trace),
        PullApartSource::Site { hand_idx, copy_from } => crate::sites::play::play_avatar_site::<TRACE, R>(
            state, player, hand_idx, Spot { sq, copy_from, direction: Some(direction) }, registry, trace,
        ),
    }
}

fn activate<const TRACE: bool, R: ScriptRegistry>(
    state: &mut GameState,
    player: PlayerId,
    sq: u8,
    direction: RiftDirection,
    registry: &R,
    trace: &mut Vec<TraceHit>,
) -> Result<(), &'static str> {
    let avatar = *state.avatar_of(player).ok_or("no avatar")?;
    let (mana,damage)=rift_quote(state,&avatar).ok_or("avatar cannot pull apart")?;
    let shift = RiftShift::plan(state, sq, direction).ok_or("illegal avatar rift")?;
    state.record_mana_spent(player, mana);
    state.avatar_of_mut(player).expect("validated avatar").interact();
    if TRACE {
        trace.push(TraceHit { card: avatar.card, controller: player, hook_kind: HookKind::Activate });
    }
    shift.apply::<TRACE>(state, player, trace);
    crate::sites::play::create_rubble(state, player, sq);
    state.refresh_ongoing_effects();

    let origin = Loc { sq, region: Region::Surface };
    let area = nearby_mask(sq, state.edges_connected());
    let mut hits: PerUnit<(u16, i16)> = PerUnit::new();
    for unit in &state.units {
        if !unit.is_avatar && geometry::overlaps_area(state, unit, origin, area) {
            hits.push((unit.id, damage));
        }
    }
    let rubble = state.sites[usize::from(sq)].expect("new Rubble");
    let ctx = EffectCtx {
        source_card: rubble.card,
        source_unit: None,
        controller: player,
        sq,
        region: origin.region,
        target_unit: None,
        target_sq: None,
    };
    crate::damage::scripted::start_effect::<TRACE, R>(
        state, ctx, hits.iter().copied(), crate::damage::scripted::Return::Settlement, registry, trace,
    );
    Ok(())
}
