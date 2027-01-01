//! Persistent frame ownership for the ordered start and end of a turn.

use crate::ecs::driver::Driver;
use crate::ecs::frame::FrameId;
use crate::engine::Action;
use crate::state::{GameState, PlayerId};
use smallvec::SmallVec;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "variant", content = "fields"))]
pub(crate) enum Choice {
    Reply(Action),
    Start(u16),
    StartSite(u8),
    StartArtifact(u16),
    StartAura(u16),
    StartTarget { source_id: u16, target_id: u16 },
    End(u16),
    EndSite(u8),
    EndAura { aura_id: u16, artifact_id: u16 },
    AuraStep(Option<crate::grid::Loc>),
    Discard(usize),
}

impl Choice {
    pub fn action(self) -> Action {
        match self {
            Self::Reply(action) => action,
            Self::Start(unit_id) => Action::OrderStartTrigger { unit_id },
            Self::StartSite(sq) => Action::OrderStartSiteTrigger { sq },
            Self::StartArtifact(artifact_id) => Action::OrderStartArtifactTrigger { artifact_id },
            Self::StartAura(aura_id) => Action::OrderStartAuraTrigger { aura_id },
            Self::StartTarget { source_id, target_id } => {
                Action::OrderStartTargetedTrigger { source_id, target_id }
            }
            Self::End(source_id) => Action::OrderEndTrigger { source_id },
            Self::EndSite(sq) => Action::OrderEndSiteTrigger { sq },
            Self::EndAura { aura_id, artifact_id } => Action::OrderEndAuraTrigger { aura_id, artifact_id },
            Self::AuraStep(dest) => Action::ChooseStep { dest },
            Self::Discard(hand_idx) => Action::discard(hand_idx),
        }
    }
}

use crate::ecs::interrupt::Window;

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "variant", content = "fields"))]
enum Payload<P> {
    Turn(P),
    Response(Window),
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub(crate) struct TurnFrame<P> {
    driver: Driver<Payload<P>, Choice, ()>,
    root: FrameId,
}

#[derive(Clone, Debug)]
pub(crate) enum TurnProgress<P> {
    Detached(P),
    Ready { root: FrameId, payload: P },
    Framed(Box<TurnFrame<P>>),
}

impl<P> TurnProgress<P> {
    /// Hand a ready turn to settlement. The payload keeps its serialized form
    /// while the settlement stack owns the frame ID.
    pub fn detach(self) -> (FrameId, Self) {
        match self {
            Self::Detached(_) => unreachable!("turn is already detached"),
            Self::Ready { root, payload } => (root, Self::Detached(payload)),
            Self::Framed(mut frame) => {
                let (_, Payload::Turn(payload)) = frame
                    .driver
                    .finish_with_payload(frame.root, ())
                    .expect("ready turn can enter settlement")
                else {
                    unreachable!("turn root payload")
                };
                (frame.root, Self::Detached(payload))
            }
        }
    }

    pub fn restore(self, root: FrameId) -> Self {
        let Self::Detached(payload) = self else {
            unreachable!("detached turn payload")
        };
        Self::Ready { root, payload }
    }

    pub fn new(state: &mut GameState, payload: P) -> Self {
        let root = state.frame_ids.allocate_frame().expect("new turn frame");
        Self::Ready { root, payload }
    }

    pub fn payload(&self) -> &P {
        match self {
            Self::Detached(payload) | Self::Ready { payload, .. } => payload,
            Self::Framed(frame) => match frame.driver.root_payload() {
                Some(Payload::Turn(payload)) => payload,
                _ => unreachable!("live turn frame"),
            },
        }
    }

    pub fn payload_mut(&mut self) -> &mut P {
        match self {
            Self::Detached(payload) | Self::Ready { payload, .. } => payload,
            Self::Framed(frame) => match frame.driver.payload_mut(frame.root) {
                Ok(Payload::Turn(payload)) => payload,
                _ => unreachable!("ready turn frame"),
            },
        }
    }

    pub fn chooser(&self) -> Option<PlayerId> {
        match self {
            Self::Detached(_) | Self::Ready { .. } => None,
            Self::Framed(frame) => frame
                .driver
                .decision()
                .map(|decision| decision.player().into()),
        }
    }

    pub fn offers(&self, player: PlayerId) -> Option<&[Choice]> {
        match self {
            Self::Detached(_) | Self::Ready { .. } => None,
            Self::Framed(frame) => Some(
                player
                    .try_into()
                    .ok()
                    .and_then(|player| {
                        frame
                            .driver
                            .decision()
                            .map(|decision| decision.offers(player))
                    })
                    .unwrap_or(&[]),
            ),
        }
    }

    pub fn ask(
        self,
        state: &mut GameState,
        player: PlayerId,
        choices: SmallVec<[Choice; 4]>,
    ) -> Self {
        self.park(state, |frame| {
            frame
                .driver
                .ask_choices(
                    frame.root,
                    player.try_into().expect("valid turn chooser"),
                    choices,
                )
                .expect("ready turn frame with available decision ID");
        })
    }

    /// A rejected answer leaves the suspended continuation parked.
    pub fn accept_and_resume(&mut self, player: PlayerId, choice: Choice) -> bool {
        if !self.accept(player, choice) {
            return false;
        }
        self.resume();
        true
    }

    pub fn accept(&mut self, player: PlayerId, choice: Choice) -> bool {
        match self {
            Self::Detached(_) | Self::Ready { .. } => false,
            Self::Framed(frame) => {
                let Some(decision) = frame.driver.decision() else {
                    return false;
                };
                let Ok(player) = player.try_into() else {
                    return false;
                };
                frame.driver.respond(decision.id(), player, &choice).is_ok()
            }
        }
    }

    pub fn suspend(self, state: &mut GameState, window: Window) -> Self {
        let player = state.action_seat();
        let choices = crate::actions::expand_actions_without_hooks(state, state.action_player());
        self.park(state, |frame| {
            let child = frame
                .driver
                .push(Some(frame.root), Payload::Response(window))
                .expect("ready turn parent");
            frame
                .driver
                .ask(
                    child,
                    player.try_into().unwrap(),
                    choices.into_iter().map(Choice::Reply).collect(),
                )
                .expect("turn child choices");
        })
    }

    pub fn validate_reply(&self, window: Window, player: PlayerId, action: Action) -> bool {
        match self {
            Self::Detached(_) | Self::Ready { .. } => false,
            Self::Framed(frame) => {
                matches!(frame.driver.top_payload(), Some(Payload::Response(w)) if *w == window)
                    && self
                        .offers(player)
                        .is_some_and(|offers| offers.contains(&Choice::Reply(action)))
            }
        }
    }

    /// Allocate a persistent driver only if the root needs to wait.
    fn park(self, state: &mut GameState, wait: impl FnOnce(&mut TurnFrame<P>)) -> Self {
        let ids = state.frame_ids;
        let mut frame = match self {
            Self::Detached(_) => unreachable!("detached turn must be restored before waiting"),
            Self::Ready { root, payload } => Box::new(TurnFrame {
                driver: Driver::restore_root(ids, root, Payload::Turn(payload)),
                root,
            }),
            Self::Framed(mut frame) => {
                frame.driver.sync_ids(ids);
                frame
            }
        };
        wait(&mut frame);
        state.frame_ids = frame.driver.ids();
        Self::Framed(frame)
    }

    pub fn resume(&mut self) {
        if let Self::Framed(frame) = self {
            let child = frame.driver.top().expect("live turn stack");
            if child != frame.root {
                frame
                    .driver
                    .finish(child, ())
                    .expect("completed turn interrupt");
                frame
                    .driver
                    .take_return(frame.root)
                    .expect("ready turn parent")
                    .expect("child return");
            }
        }
    }

    pub fn finish(self) {
        if let Self::Framed(mut frame) = self {
            frame
                .driver
                .finish(frame.root, ())
                .expect("completed turn frame");
        }
    }
}

#[cfg(feature = "serde")]
impl<P: serde::Serialize> serde::Serialize for TurnProgress<P> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(serde::Serialize)]
        struct Snapshot<'a, P> {
            #[serde(flatten)]
            payload: &'a P,
            #[serde(skip_serializing_if = "Option::is_none")]
            frames: Option<&'a TurnFrame<P>>,
        }

        Snapshot {
            payload: self.payload(),
            frames: match self {
                Self::Detached(_) | Self::Ready { .. } => None,
                Self::Framed(frame) => Some(frame),
            },
        }
        .serialize(serializer)
    }
}
