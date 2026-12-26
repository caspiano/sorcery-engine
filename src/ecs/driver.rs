//! Small-step frame and decision ownership for ECS rule drivers.

use crate::ecs::frame::{DecisionId, Frame, FrameId, ReturnSlot};
use crate::ecs::world::Player;
use smallvec::SmallVec;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DriverError {
    CounterExhausted,
    WrongFrame,
    Blocked,
    OutstandingDecision,
    EmptyDomain,
    StaleDecision,
    WrongPlayer,
    IllegalChoice,
    ReturnPending,
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub struct Decision<A> {
    id: DecisionId,
    owner: FrameId,
    player: Player,
    choices: SmallVec<[A; 4]>,
}

impl<A> Decision<A> {
    pub fn id(&self) -> DecisionId {
        self.id
    }

    pub fn player(&self) -> Player {
        self.player
    }

    pub fn offers(&self, player: Player) -> &[A] {
        if self.player == player {
            &self.choices
        } else {
            &[]
        }
    }

    pub(crate) fn into_choices(self) -> SmallVec<[A; 4]> {
        self.choices
    }
}

impl<A: PartialEq> Decision<A> {
    pub(crate) fn validate(
        &self,
        id: DecisionId,
        player: Player,
        choice: &A,
    ) -> Result<(), DriverError> {
        if self.id != id {
            return Err(DriverError::StaleDecision);
        }
        if self.player != player {
            return Err(DriverError::WrongPlayer);
        }
        if !self.choices.contains(choice) {
            return Err(DriverError::IllegalChoice);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) struct DriverIds {
    #[cfg_attr(
        feature = "ecs-replay",
        serde(with = "crate::ecs::snapshot::decimal_u64")
    )]
    next_frame: u64,
    #[cfg_attr(
        feature = "ecs-replay",
        serde(with = "crate::ecs::snapshot::decimal_u64")
    )]
    next_decision: u64,
}

impl Default for DriverIds {
    fn default() -> Self {
        Self {
            next_frame: 1,
            next_decision: 1,
        }
    }
}

impl DriverIds {
    pub(crate) fn allocate_frame(&mut self) -> Result<FrameId, DriverError> {
        let id = FrameId(self.next_frame);
        self.next_frame = self
            .next_frame
            .checked_add(1)
            .ok_or(DriverError::CounterExhausted)?;
        Ok(id)
    }

    pub(crate) fn ask<A>(
        &mut self,
        owner: FrameId,
        player: Player,
        choices: Vec<A>,
    ) -> Result<Decision<A>, DriverError> {
        self.ask_choices(owner, player, choices.into())
    }

    pub(crate) fn ask_choices<A>(
        &mut self,
        owner: FrameId,
        player: Player,
        choices: SmallVec<[A; 4]>,
    ) -> Result<Decision<A>, DriverError> {
        if choices.is_empty() {
            return Err(DriverError::EmptyDomain);
        }
        let id = self.allocate_decision()?;
        Ok(Decision {
            id,
            owner,
            player,
            choices,
        })
    }

    pub(crate) fn allocate_decision(&mut self) -> Result<DecisionId, DriverError> {
        let id = DecisionId(self.next_decision);
        self.next_decision = self
            .next_decision
            .checked_add(1)
            .ok_or(DriverError::CounterExhausted)?;
        Ok(id)
    }

    pub(crate) fn merge(&mut self, other: Self) {
        self.next_frame = self.next_frame.max(other.next_frame);
        self.next_decision = self.next_decision.max(other.next_decision);
    }
}

/// The rule owns payload stages and interprets completed choices. The driver
/// owns stack order, input ownership, and consumption of child results.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub struct Driver<P, A, R> {
    stack: Vec<Frame<P, R>>,
    decision: Option<Decision<A>>,
    ids: DriverIds,
}

impl<P, A: PartialEq, R> Default for Driver<P, A, R> {
    fn default() -> Self {
        Self::from_ids(DriverIds::default())
    }
}

impl<P, A: PartialEq, R> Driver<P, A, R> {
    pub(crate) fn from_ids(ids: DriverIds) -> Self {
        Self {
            stack: Vec::new(),
            decision: None,
            ids,
        }
    }

    pub(crate) fn restore_root(ids: DriverIds, id: FrameId, payload: P) -> Self {
        assert!(
            id.0 != 0 && id.0 < ids.next_frame,
            "root identity already allocated"
        );
        Self {
            stack: vec![Frame {
                id,
                parent: None,
                payload,
                slot: ReturnSlot::Empty,
            }],
            decision: None,
            ids,
        }
    }

    pub(crate) fn ids(&self) -> DriverIds {
        self.ids
    }

    /// Clone a live stack that is expected to open another child.
    pub(crate) fn clone_with_child_slot(&self) -> Self
    where
        P: Clone,
        A: Clone,
        R: Clone,
    {
        let mut stack = Vec::with_capacity(self.stack.len() + 1);
        stack.extend_from_slice(&self.stack);
        Self {
            stack,
            decision: self.decision.clone(),
            ids: self.ids,
        }
    }

    pub(crate) fn sync_ids(&mut self, latest: DriverIds) {
        self.ids.merge(latest);
    }

    pub(crate) fn top(&self) -> Option<FrameId> {
        self.stack.last().map(|frame| frame.id)
    }

    pub fn decision(&self) -> Option<&Decision<A>> {
        self.decision.as_ref()
    }

    /// The owner can queue follow-up work independently of its frozen domain.
    pub(crate) fn decision_payload_mut(&mut self) -> Option<&mut P> {
        let owner = self.decision.as_ref()?.owner;
        self.stack
            .last_mut()
            .filter(|frame| frame.id == owner)
            .map(|frame| &mut frame.payload)
    }

    fn require_top(&self, id: FrameId) -> Result<&Frame<P, R>, DriverError> {
        self.stack
            .last()
            .filter(|frame| frame.id == id)
            .ok_or(DriverError::WrongFrame)
    }

    fn require_ready(&self, id: FrameId) -> Result<&Frame<P, R>, DriverError> {
        let frame = self.require_top(id)?;
        if self.decision.is_some() {
            return Err(DriverError::OutstandingDecision);
        }
        if matches!(frame.slot, ReturnSlot::Waiting(_)) {
            return Err(DriverError::Blocked);
        }
        Ok(frame)
    }

    pub(crate) fn root_payload(&self) -> Option<&P> {
        self.stack.first().map(|frame| &frame.payload)
    }

    pub(crate) fn top_payload(&self) -> Option<&P> {
        self.stack.last().map(|frame| &frame.payload)
    }

    pub(crate) fn nearest_frame(&self, matches: impl Fn(&P) -> bool) -> Option<FrameId> {
        self.stack.iter().rev().find(|frame| matches(&frame.payload)).map(|frame| frame.id)
    }

    pub(crate) fn payload(&self, id: FrameId) -> Option<&P> {
        self.stack
            .iter()
            .find(|frame| frame.id == id)
            .map(|frame| &frame.payload)
    }

    /// Transfer an already allocated, suspended caller into this stack.
    /// The current top frame and its outstanding decision keep their IDs.
    pub(crate) fn adopt_caller(&mut self, id: FrameId, payload: P) -> Result<(), DriverError> {
        let child = self.stack.first().ok_or(DriverError::WrongFrame)?.id;
        if id.0 == 0 || id.0 >= self.ids.next_frame || self.payload(id).is_some() {
            return Err(DriverError::WrongFrame);
        }
        self.stack[0].parent = Some(id);
        self.stack.insert(
            0,
            Frame {
                id,
                parent: None,
                payload,
                slot: ReturnSlot::Waiting(child),
            },
        );
        Ok(())
    }

    pub fn payload_mut(&mut self, id: FrameId) -> Result<&mut P, DriverError> {
        self.require_ready(id)?;
        Ok(&mut self.stack.last_mut().unwrap().payload)
    }

    pub fn push(&mut self, parent: Option<FrameId>, payload: P) -> Result<FrameId, DriverError> {
        match parent {
            Some(id) => {
                if !matches!(self.require_ready(id)?.slot, ReturnSlot::Empty) {
                    return Err(DriverError::ReturnPending);
                }
            }
            None if !self.stack.is_empty() => return Err(DriverError::WrongFrame),
            None => {}
        }
        let id = self.ids.allocate_frame()?;
        if let Some(frame) = self.stack.last_mut() {
            frame.slot = ReturnSlot::Waiting(id);
        }
        self.stack.push(Frame {
            id,
            parent,
            payload,
            slot: ReturnSlot::Empty,
        });
        Ok(id)
    }

    pub fn ask(
        &mut self,
        owner: FrameId,
        player: Player,
        choices: Vec<A>,
    ) -> Result<DecisionId, DriverError> {
        self.ask_choices(owner, player, choices.into())
    }

    pub(crate) fn ask_choices(
        &mut self,
        owner: FrameId,
        player: Player,
        choices: SmallVec<[A; 4]>,
    ) -> Result<DecisionId, DriverError> {
        if !matches!(self.require_ready(owner)?.slot, ReturnSlot::Empty) {
            return Err(DriverError::ReturnPending);
        }
        let decision = self.ids.ask_choices(owner, player, choices)?;
        let id = decision.id();
        self.decision = Some(decision);
        Ok(id)
    }

    pub fn respond(
        &mut self,
        id: DecisionId,
        player: Player,
        choice: &A,
    ) -> Result<FrameId, DriverError> {
        let decision = self.decision.as_ref().ok_or(DriverError::StaleDecision)?;
        decision.validate(id, player, choice)?;
        let owner = self.require_top(decision.owner)?.id;
        self.decision = None;
        Ok(owner)
    }

    /// Finish a child and publish exactly one result to its parent. Finishing
    /// a root instead returns the result to the caller.
    pub fn finish(&mut self, id: FrameId, result: R) -> Result<Option<R>, DriverError> {
        let has_parent = self.finishing_child(id)?;
        self.stack.truncate(self.stack.len() - 1);
        Ok(self.publish_return(has_parent, result))
    }

    pub(crate) fn finish_with_payload(
        &mut self,
        id: FrameId,
        result: R,
    ) -> Result<(Option<R>, P), DriverError> {
        let has_parent = self.finishing_child(id)?;
        let payload = self.stack.pop().unwrap().payload;
        Ok((self.publish_return(has_parent, result), payload))
    }

    fn finishing_child(&self, id: FrameId) -> Result<bool, DriverError> {
        let frame = self.require_ready(id)?;
        if !matches!(frame.slot, ReturnSlot::Empty) {
            return Err(DriverError::ReturnPending);
        }
        let parent = frame.parent;
        if let Some(parent) = parent {
            let below = &self.stack[self.stack.len() - 2];
            if below.id != parent
                || !matches!(below.slot, ReturnSlot::Waiting(child) if child == id)
            {
                return Err(DriverError::WrongFrame);
            }
        }
        Ok(parent.is_some())
    }

    fn publish_return(&mut self, has_parent: bool, result: R) -> Option<R> {
        if has_parent {
            self.stack.last_mut().unwrap().slot = ReturnSlot::Ready(result);
            None
        } else {
            Some(result)
        }
    }

    pub fn take_return(&mut self, owner: FrameId) -> Result<Option<R>, DriverError> {
        self.require_ready(owner)?;
        let slot = &mut self.stack.last_mut().unwrap().slot;
        match std::mem::replace(slot, ReturnSlot::Empty) {
            ReturnSlot::Ready(value) => Ok(Some(value)),
            ReturnSlot::Empty => Ok(None),
            ReturnSlot::Waiting(_) => unreachable!("ready frame cannot be waiting for a child"),
        }
    }

    /// Terminal cleanup discards suspended work without reusing identifiers.
    pub fn clear(&mut self) {
        self.stack.clear();
        self.decision = None;
    }
}

impl<P, A: PartialEq> Driver<P, A, ()> {
    /// Close a child whose caller consumes the unit result in the same step.
    pub(crate) fn finish_and_resume(&mut self, id: FrameId) -> Result<(), DriverError> {
        let has_parent = self.finishing_child(id)?;
        self.stack.truncate(self.stack.len() - 1);
        if has_parent {
            self.stack.last_mut().unwrap().slot = ReturnSlot::Empty;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn immediate_unit_return_requires_a_ready_child_and_unblocks_once() {
        let mut driver = Driver::<(), u8, ()>::default();
        let player = 0.try_into().unwrap();
        let root = driver.push(None, ()).unwrap();
        let child = driver.push(Some(root), ()).unwrap();
        let decision = driver.ask_choices(child, player, (0..8).collect()).unwrap();
        assert_eq!(driver.finish_and_resume(root), Err(DriverError::WrongFrame));
        assert_eq!(
            driver.finish_and_resume(child),
            Err(DriverError::OutstandingDecision)
        );
        assert_eq!(driver.respond(decision, player, &7), Ok(child));
        assert_eq!(driver.finish_and_resume(child), Ok(()));
        assert_eq!(
            driver.finish_and_resume(child),
            Err(DriverError::WrongFrame)
        );
        assert_eq!(driver.take_return(root), Ok(None));
        assert!(driver.push(Some(root), ()).is_ok());
    }

    #[test]
    fn child_response_and_return_are_local_to_each_clone() {
        let mut driver = Driver::<&str, u8, u8>::default();
        let first = 0.try_into().unwrap();
        let second = 1.try_into().unwrap();
        let root = driver.push(None, "root").unwrap();
        let child = driver.push(Some(root), "child").unwrap();
        assert_eq!(driver.payload_mut(root), Err(DriverError::WrongFrame));
        let id = driver.ask(child, second, vec![3, 5]).unwrap();
        let mut branch = driver.clone();
        assert!(branch.decision().unwrap().offers(first).is_empty());
        assert_eq!(branch.respond(id, first, &3), Err(DriverError::WrongPlayer));
        assert_eq!(
            branch.respond(id, second, &4),
            Err(DriverError::IllegalChoice)
        );
        assert_eq!(
            branch.finish(child, 0),
            Err(DriverError::OutstandingDecision)
        );
        assert_eq!(branch.respond(id, second, &3), Ok(child));
        assert_eq!(
            branch.respond(id, second, &5),
            Err(DriverError::StaleDecision)
        );
        assert_eq!(branch.finish(child, 3), Ok(None));
        assert_eq!(branch.finish(root, 3), Err(DriverError::ReturnPending));
        assert_eq!(branch.take_return(root), Ok(Some(3)));
        assert_eq!(branch.take_return(root), Ok(None));
        assert_eq!(branch.finish(root, 3), Ok(Some(3)));
        assert_eq!(driver.decision().unwrap().offers(second), &[3, 5]);
        assert_eq!(driver.respond(id, second, &5), Ok(child));
        assert_eq!(driver.finish(child, 5), Ok(None));
        assert_eq!(driver.take_return(root), Ok(Some(5)));
    }

    #[test]
    fn terminal_cleanup_invalidates_old_decisions() {
        let mut driver = Driver::<(), u8, ()>::default();
        let player = 0.try_into().unwrap();
        let frame = driver.push(None, ()).unwrap();
        let id = driver.ask(frame, player, vec![3]).unwrap();
        driver.clear();
        let frame = driver.push(None, ()).unwrap();
        let next = driver.ask(frame, player, vec![3]).unwrap();
        assert_ne!(id, next);
        assert_eq!(
            driver.respond(id, player, &3),
            Err(DriverError::StaleDecision)
        );
        assert_eq!(driver.respond(next, player, &3), Ok(frame));
    }
}
