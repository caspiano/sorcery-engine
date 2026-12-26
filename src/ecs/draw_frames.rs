//! Framed choices for declared draws and their Chains interruptions.

use crate::resolution::declared_draw::{Continuation, Stage};
use crate::resolution::draw::DrawFlow;
use crate::ecs::driver::{Driver, DriverIds};
use crate::ecs::frame::FrameId;
use crate::engine::{Action, DeckChoice};
use crate::state::PlayerId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
#[cfg_attr(feature = "ecs-replay", serde(tag = "variant", content = "fields"))]
pub(crate) enum Choice {
    Split(u8),
    Take(DeckChoice),
    Tap(u16),
}

impl Choice {
    pub fn action(self) -> Action {
        match self {
            Self::Split(sites) => Action::DeclareDrawSplit { sites },
            Self::Take(deck) => Action::DrawChoice { deck },
            Self::Tap(unit_id) => Action::ChooseUnit { unit_id },
        }
    }
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
#[cfg_attr(feature = "ecs-replay", serde(tag = "variant", content = "fields"))]
enum Payload {
    Combat(Continuation),
    DeclaredDraw { stage: Stage },
    Chains(Option<DrawFlow>),
}

#[derive(Debug)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) struct DrawFrames {
    driver: Driver<Payload, Choice, ()>,
    root: FrameId,
    chains: Option<FrameId>,
    // Combat adopts its existing frame ID. Other callers have no frame to
    // adopt and are serialized by DeclaredDraw alongside the active stage.
    #[cfg_attr(feature = "ecs-replay", serde(skip))]
    unframed: Option<Continuation>,
    pub resolving_card: bool,
}

impl Clone for DrawFrames {
    fn clone(&self) -> Self {
        let driver = if self.chains.is_some() {
            self.driver.clone()
        } else {
            self.driver.clone_with_child_slot()
        };
        Self {
            driver,
            root: self.root,
            chains: self.chains,
            unframed: self.unframed.clone(),
            resolving_card: self.resolving_card,
        }
    }
}

impl DrawFrames {
    pub fn new(ids: DriverIds, stage: Stage) -> Self {
        let mut driver = Driver::from_ids(ids);
        let root = driver
            .push(None, Payload::DeclaredDraw { stage })
            .expect("new draw root");
        Self {
            driver,
            root,
            chains: None,
            unframed: None,
            resolving_card: false,
        }
    }

    pub fn reuse_root(ids: DriverIds, root: FrameId, stage: Stage) -> Self {
        Self {
            driver: Driver::restore_root(ids, root, Payload::DeclaredDraw { stage }),
            root,
            chains: None,
            unframed: None,
            resolving_card: false,
        }
    }

    pub fn stage(&self) -> Stage {
        match self.driver.payload(self.root) {
            Some(Payload::DeclaredDraw { stage }) => *stage,
            _ => unreachable!("declared draw root is live"),
        }
    }

    pub fn set_stage(&mut self, stage: Stage) {
        let payload = self
            .driver
            .payload_mut(self.root)
            .expect("ready declared draw root");
        *payload = Payload::DeclaredDraw { stage };
    }

    pub fn ids(&self) -> DriverIds {
        self.driver.ids()
    }

    pub fn ask(
        &mut self,
        ids: DriverIds,
        player: PlayerId,
        choices: impl IntoIterator<Item = Choice>,
    ) {
        self.driver.sync_ids(ids);
        self.ask_with_current_ids(player, choices);
    }

    fn ask_with_current_ids(&mut self, player: PlayerId, choices: impl IntoIterator<Item = Choice>) {
        let choices: smallvec::SmallVec<[_; 4]> = choices.into_iter().collect();
        if choices.is_empty() {
            return;
        }
        self.driver
            .ask_choices(
                self.chains.unwrap_or(self.root),
                player.try_into().expect("valid drawing player"),
                choices,
            )
            .expect("ready draw frame with available decision ID");
    }

    pub fn chooser(&self) -> Option<PlayerId> {
        self.driver
            .decision()
            .map(|decision| decision.player().into())
    }

    pub fn offers(&self, player: PlayerId) -> &[Choice] {
        let Ok(player) = player.try_into() else {
            return &[];
        };
        self.driver
            .decision()
            .map_or(&[], |decision| decision.offers(player))
    }

    pub fn respond(&mut self, player: PlayerId, choice: Choice) -> Result<(), &'static str> {
        let id = self
            .driver
            .decision()
            .ok_or("draw decision unavailable")?
            .id();
        self.driver
            .respond(
                id,
                player.try_into().map_err(|_| "invalid drawing player")?,
                &choice,
            )
            .map(|_| ())
            .map_err(|_| "invalid draw frame choice")
    }

    pub fn open_chains(&mut self, ids: DriverIds, player: PlayerId, candidates: &[u16]) {
        self.driver.sync_ids(ids);
        if self.chains.is_none() {
            self.chains = Some(
                self.driver
                    .push(Some(self.root), Payload::Chains(None))
                    .expect("ready draw parent"),
            );
        }
        self.ask_with_current_ids(player, candidates.iter().copied().map(Choice::Tap));
    }

    pub fn chains_draw(&self) -> Option<&DrawFlow> {
        match self.driver.top_payload() {
            Some(Payload::Chains(draw)) => draw.as_ref(),
            _ => None,
        }
    }

    pub fn chains_draw_mut(&mut self) -> Option<&mut DrawFlow> {
        match self.driver.decision_payload_mut()? {
            Payload::Chains(draw) => draw.as_mut(),
            _ => None,
        }
    }

    pub fn park_chains(&mut self, draw: DrawFlow) {
        let Some(Payload::Chains(slot @ None)) = self.driver.decision_payload_mut() else {
            unreachable!("a newly opened Chains choice owns the draw");
        };
        *slot = Some(draw);
    }

    pub fn take_chains(
        &mut self,
        player: PlayerId,
        unit_id: u16,
    ) -> Result<DrawFlow, &'static str> {
        self.respond(player, Choice::Tap(unit_id))
            .map_err(|_| "choose a strongest minion")?;
        let child = self.chains.expect("pending Chains child");
        let Ok(Payload::Chains(slot)) = self.driver.payload_mut(child) else {
            unreachable!("accepted Chains choice");
        };
        Ok(slot.take().expect("parked draw"))
    }

    pub fn finish_card(&mut self) {
        if let Some(child) = self.chains.take() {
            self.driver
                .finish_and_resume(child)
                .expect("resolved Chains choice");
        }
        self.resolving_card = false;
    }

    pub fn suspend(&mut self, continuation: Continuation) {
        assert!(self.caller().is_none(), "declared draw already has a caller");
        if let Some(id) = continuation.suspended_combat_frame() {
            self.driver
                .adopt_caller(id, Payload::Combat(continuation))
                .expect("suspended combat caller");
        } else {
            self.unframed = Some(continuation);
        }
    }

    pub fn caller(&self) -> Option<&Continuation> {
        match self.driver.root_payload() {
            Some(Payload::Combat(continuation)) => Some(continuation),
            _ => self.unframed.as_ref(),
        }
    }

    pub fn finish(mut self) -> Option<Continuation> {
        self.driver
            .finish_and_resume(self.root)
            .expect("completed declared draw");
        let Some(caller) = self.driver.top() else { return self.unframed };
        let (_, Payload::Combat(continuation)) = self
            .driver
            .finish_with_payload(caller, ())
            .expect("completed combat handoff")
        else {
            unreachable!("declared draw combat caller")
        };
        Some(continuation)
    }
}
