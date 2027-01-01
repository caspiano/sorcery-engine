//! Compact alternatives to the exhaustive local cargo actions.
use super::{Action, Picks, artifact_choices, unit_cargo_choices};
use crate::ecs::attachment::UnitTransport;
use crate::state::{GameState, Unit};
use smallvec::SmallVec;

/// Ordinary offers in engine order and the cargo groups available alongside them.
/// Only use these with the original position. Hosted replies still use session indices.
#[derive(Default)]
pub struct GroupedActions<'a> {
    /// All non-cargo actions, including unrelated abilities on carriers.
    pub actions: Vec<Action>,
    /// At most one pickup and one drop group per carrier.
    pub cargo: Vec<CargoGroup<'a>>,
}

/// Live IDs in the order in which the realm stores the cards.
pub(crate) type Cargo = SmallVec<[u16; 8]>;

/// One simultaneous selection from a borrowed position, by live ID.
pub struct CargoGroup<'a> {
    state: &'a GameState,
    carrier: u16,
    pickup: bool,
    artifacts: Cargo,
    passengers: Cargo,
    single: bool,
}

impl<'a> CargoGroup<'a> {
    /// Everything that this unit can now pick up or drop.
    pub(crate) fn of(state: &'a GameState, unit: &Unit, pickup: bool) -> Option<Self> {
        groups(state, unit, true).find(|group| group.pickup == pickup)
    }

    /// The cargo that can join a load of these cards, if any.
    pub(crate) fn without(mut self, chosen: &[u16]) -> Option<Self> {
        if self.single && self.passengers.iter().any(|id| chosen.contains(id)) {
            self.passengers.clear();
        }
        for cargo in [&mut self.artifacts, &mut self.passengers] {
            cargo.retain(|id| !chosen.contains(id));
        }
        (!self.artifacts.is_empty() || !self.passengers.is_empty()).then_some(self)
    }

    /// Whether these distinct cards can move together.
    pub(crate) fn check(&self, cargo: &[u16]) -> Result<(), &'static str> {
        let mut riders = 0;
        for id in cargo {
            if self.passengers.contains(id) {
                riders += 1;
            } else if !self.artifacts.contains(id) {
                return Err(if self.state.unit_index(*id).is_some() {
                    "cannot move the selected passengers"
                } else {
                    "cannot move the selected artifacts"
                });
            }
        }
        if riders > self.passenger_limit() { Err("cannot move the selected passengers") } else { Ok(()) }
    }

    /// Number of distinct nonempty legal loads, without enumerating them, or
    /// [u64::MAX] if there are more.
    pub fn combination_count(&self) -> u64 {
        let subsets = |cards: &[u16]| 1u64.checked_shl(cards.len() as u32).unwrap_or(u64::MAX);
        let riders = if self.single {
            1 + self.passengers.len() as u64
        } else {
            subsets(&self.passengers)
        };
        riders.saturating_mul(subsets(&self.artifacts)).saturating_sub(1)
    }

    pub(crate) fn policy_candidates(&self, out: &mut Vec<Action>) {
        out.extend(self.artifacts.iter().map(|&id| self.action(&[id])));
        for &rider in &self.passengers {
            out.push(self.action(&[rider]));
            if self.single && !self.artifacts.is_empty() {
                out.push(self.most_of([rider].into_iter().chain(self.artifacts())));
            }
        }
        if self.artifacts.len() > 1 {
            out.push(self.most_of(self.artifacts()));
        }
        if !self.single
            && !self.passengers.is_empty()
            && (self.passengers.len() > 1 || !self.artifacts.is_empty())
        {
            out.push(self.most_of(self.passengers().chain(self.artifacts())));
        }
    }

    /// As much of this cargo as one action can name. The load stays open for the rest.
    fn most_of(&self, cargo: impl Iterator<Item = u16>) -> Action {
        self.action(&cargo.take(Picks::CAPACITY).collect::<Cargo>())
    }

    /// Live ID of the carrier.
    pub fn carrier(&self) -> u16 {
        self.carrier
    }

    /// True for pickup, false for drop.
    pub fn is_pickup(&self) -> bool {
        self.pickup
    }

    /// Maximum number of eligible passengers selectable together.
    pub fn passenger_limit(&self) -> usize {
        if self.single { 1 } else { self.passengers.len() }
    }

    /// Eligible artifact IDs in board storage order.
    pub fn artifacts(&self) -> impl Iterator<Item = u16> + '_ {
        self.artifacts.iter().copied()
    }

    /// Eligible passenger IDs in board storage order.
    pub fn passengers(&self) -> impl Iterator<Item = u16> + '_ {
        self.passengers.iter().copied()
    }

    /// Build one offered action without enumerating subsets. Rejects empty,
    /// duplicate and ineligible selections, and more than [Picks::CAPACITY]
    /// cards, which [crate::state::GameState::apply_cargo] accepts. Apply immediately
    /// to the position that issued this group, as with other local offers.
    pub fn select(&self, artifacts: &[u16], passengers: &[u16]) -> Option<Action> {
        let cargo: Cargo = artifacts.iter().chain(passengers).copied().collect();
        Picks::new(&cargo).filter(|cargo| !cargo.is_empty())?;
        self.accepts(artifacts, passengers).then(|| self.action(&cargo))
    }

    /// Whether the cards are of the right kind and can move together.
    pub(crate) fn accepts(&self, artifacts: &[u16], passengers: &[u16]) -> bool {
        artifacts.iter().all(|id| self.artifacts.contains(id))
            && passengers.iter().all(|id| self.passengers.contains(id))
            && passengers.len() <= self.passenger_limit()
    }

    /// The action for distinct eligible cards that fit in it.
    pub(crate) fn action(&self, cargo: &[u16]) -> Action {
        let unit_id = self.carrier;
        match *cargo {
            [artifact_id] if self.artifacts.contains(&artifact_id) => if self.pickup {
                Action::PickUp { unit_id, artifact_id }
            } else {
                Action::Drop { unit_id, artifact_id }
            },
            _ => {
                let cargo = Picks::new(cargo).expect("distinct cargo that fits in one action");
                if self.pickup {
                    Action::PickUpCargo { unit_id, cargo }
                } else {
                    Action::DropCargo { unit_id, cargo }
                }
            }
        }
    }

    // Preserve the historical order of subsets, including ascending singleton riders.
    pub(super) fn expand_passengers(&self, out: &mut Vec<Action>) {
        let mut load = Cargo::new();
        let mut add_artifacts = |load: &mut Cargo| {
            subsets(&self.artifacts, load, &mut |load| out.push(self.action(load)));
        };
        if self.single {
            for &rider in &self.passengers {
                load.push(rider);
                add_artifacts(&mut load);
                load.pop();
            }
        } else {
            subsets(&self.passengers, &mut load, &mut |load| {
                if !load.is_empty() {
                    add_artifacts(load);
                }
            });
        }
    }

    pub(super) fn expand_artifacts(&self, out: &mut Vec<Action>) {
        subsets(&self.artifacts, &mut Cargo::new(), &mut |load| {
            if !load.is_empty() {
                out.push(self.action(load));
            }
        });
    }
}

/// Add every subset of the cards that still fits in one action, in descending
/// order of the number whose bits are the chosen cards.
fn subsets(cards: &[u16], load: &mut Cargo, emit: &mut impl FnMut(&mut Cargo)) {
    let Some((&last, rest)) = cards.split_last() else { return emit(load) };
    if load.len() < Picks::CAPACITY {
        load.push(last);
        subsets(rest, load, emit);
        load.pop();
    }
    subsets(rest, load, emit);
}

pub(super) fn groups<'a>(
    state: &'a GameState,
    unit: &Unit,
    include_artifact_only: bool,
) -> impl Iterator<Item = CargoGroup<'a>> + use<'a> {
    let (take, drop) = unit_cargo_choices(state, unit);
    // Exhaustive expansion emits artifact-only subsets later in the action order.
    let (take_items, drop_items) = if include_artifact_only || !take.is_empty() || !drop.is_empty() {
        artifact_choices(state, unit)
    } else {
        Default::default()
    };
    let single =
        !take.is_empty() && UnitTransport::of(state, unit).is_some_and(|rule| !rule.has_room(state, unit, 2));
    let carrier = unit.id;
    [(take, take_items, true), (drop, drop_items, false)]
        .into_iter()
        .filter_map(move |(passengers, artifacts, pickup)| {
            (!passengers.is_empty() || (include_artifact_only && !artifacts.is_empty())).then_some(CargoGroup {
                state,
                carrier,
                pickup,
                artifacts,
                passengers,
                single: pickup && single,
            })
        })
}

/// The groups of artifacts alone, which the action order lists after every other ability.
pub(super) fn artifact_groups<'a>(
    state: &'a GameState, unit: &Unit,
) -> impl Iterator<Item = CargoGroup<'a>> + use<'a> {
    let (take, drop) = artifact_choices(state, unit);
    let carrier = unit.id;
    [(take, true), (drop, false)].into_iter().map(move |(artifacts, pickup)| CargoGroup {
        state, carrier, pickup, artifacts, passengers: Cargo::new(), single: false,
    })
}
