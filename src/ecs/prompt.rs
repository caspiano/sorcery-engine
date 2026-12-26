//! A single framed prompt with an owned continuation.

use crate::ecs::driver::{Decision, DriverError, DriverIds};
use crate::ecs::frame::FrameId;
use crate::state::{GameState, PlayerId};
use smallvec::SmallVec;

#[derive(Clone, Debug)]
pub(crate) struct PromptFrame<P, A> {
    root: FrameId,
    continuation: P,
    decision: Option<Decision<A>>,
    ids: DriverIds,
    branch_scoped: bool,
}

impl<P, A: PartialEq> PromptFrame<P, A> {
    pub fn new(
        mut ids: DriverIds,
        player: PlayerId,
        continuation: P,
        choices: impl Into<SmallVec<[A; 4]>>,
    ) -> Self {
        let root = ids.allocate_frame().expect("new prompt frame");
        let decision = ids
            .ask_choices(
                root,
                player.try_into().expect("valid prompt chooser"),
                choices.into(),
            )
            .expect("available prompt decision with a nonempty domain");
        Self {
            root,
            continuation,
            decision: Some(decision),
            ids,
            branch_scoped: true,
        }
    }

    pub fn local(player: PlayerId, continuation: P, choices: impl Into<SmallVec<[A; 4]>>) -> Self {
        Self {
            branch_scoped: false,
            ..Self::new(DriverIds::default(), player, continuation, choices)
        }
    }

    /// Open a prompt with IDs from the game's current branch.
    pub fn open(
        state: &mut GameState,
        player: PlayerId,
        continuation: P,
        choices: impl Into<SmallVec<[A; 4]>>,
    ) -> Self {
        let frame = Self::new(state.frame_ids, player, continuation, choices);
        state.frame_ids = frame.ids();
        frame
    }

    pub fn is_local(&self) -> bool {
        !self.branch_scoped
    }

    /// Move an unanswered local domain to its enclosing settlement driver.
    pub fn into_local_domain(self) -> (PlayerId, P, SmallVec<[A; 4]>) {
        assert!(self.is_local(), "settlement adopts a local prompt");
        let decision = self.decision.expect("unanswered local prompt");
        (
            decision.player().into(),
            self.continuation,
            decision.into_choices(),
        )
    }

    #[cfg(feature = "ecs-replay")]
    pub fn archived(&self) -> Option<&Self> {
        self.branch_scoped.then_some(self)
    }

    pub fn ids(&self) -> DriverIds {
        self.ids
    }

    pub fn chooser(&self) -> PlayerId {
        self.decision
            .as_ref()
            .expect("pending framed decision")
            .player()
            .into()
    }

    pub fn choices(&self, player: PlayerId) -> &[A] {
        let Ok(player) = player.try_into() else {
            return &[];
        };
        self.decision
            .as_ref()
            .expect("pending framed decision")
            .offers(player)
    }

    pub fn continuation_ref(&self) -> &P {
        &self.continuation
    }

    pub fn continuation(&self) -> P where P: Copy {
        self.continuation
    }

    pub fn accept(&mut self, player: PlayerId, choice: &A) -> Result<(), DriverError> {
        let player = player.try_into().map_err(|_| DriverError::WrongPlayer)?;
        let decision = self.decision.as_ref().ok_or(DriverError::StaleDecision)?;
        decision.validate(decision.id(), player, choice)?;
        self.decision = None;
        Ok(())
    }

    pub fn finish(self) -> P {
        self.finish_with_id().1
    }

    pub fn finish_with_id(self) -> (FrameId, P) {
        assert!(self.decision.is_none(), "accepted framed decision");
        (self.root, self.continuation)
    }
}

#[cfg(feature = "ecs-replay")]
impl<P: serde::Serialize, A: serde::Serialize> serde::Serialize for PromptFrame<P, A> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use crate::ecs::frame::{Frame, ReturnSlot};

        #[derive(serde::Serialize)]
        struct Snapshot<'a, P, A> {
            driver: Stack<'a, P, A>,
        }

        #[derive(serde::Serialize)]
        struct Stack<'a, P, A> {
            stack: [Frame<&'a P, ()>; 1],
            decision: &'a Option<Decision<A>>,
            ids: DriverIds,
        }

        // Retain the historical one-element Driver representation.
        Snapshot {
            driver: Stack {
                stack: [Frame {
                    id: self.root,
                    parent: None,
                    payload: &self.continuation,
                    slot: ReturnSlot::Empty,
                }],
                decision: &self.decision,
                ids: self.ids,
            },
        }
        .serialize(serializer)
    }
}
