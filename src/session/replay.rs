use super::*;
use serde::{Deserialize, Serialize};

/// Privileged log of accepted replies. The host must pin the engine revision,
/// catalogue and built-in registry together in the build identifier.
#[derive(Serialize, Deserialize)]
pub struct Replay {
    schema: u32,
    build: String,
    config: GameConfig,
    #[serde(default, skip_serializing_if = "TournamentRules::is_standard")]
    tournament: TournamentRules,
    pub(super) steps: Vec<Step>,
}
#[derive(Serialize, Deserialize)]
pub(super) struct Step {
    pub(super) revision: u64,
    pub(super) viewer: u8,
    pub(super) choice: Choice,
}

#[derive(Debug, PartialEq, Eq)]
/// Recovery or recording could not start or continue.
pub enum ReplayError {
    /// Unknown schema, empty build ID or mismatched build.
    Incompatible,
    /// Invalid stored deal.
    Setup(SetupError),
    /// First rejected zero-based reply number.
    InvalidStep(u64),
}

impl std::fmt::Display for ReplayError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "session replay failed ({self:?})")
    }
}
impl std::error::Error for ReplayError {}

impl Session {
    /// Enable recording from the initial deal.
    pub fn recording(config: GameConfig, build: &str) -> Result<Self, ReplayError> {
        Self::recording_with_rules(config, TournamentRules::default(), build)
    }

    /// Record a match including its optional event rules for recovery.
    pub fn recording_with_rules(
        config: GameConfig,
        tournament: TournamentRules,
        build: &str,
    ) -> Result<Self, ReplayError> {
        if build.trim().is_empty() {
            return Err(ReplayError::Incompatible);
        }
        let mut session = Self::new_with_rules(config.clone(), tournament).map_err(ReplayError::Setup)?;
        session.log = Some(Replay {
            schema: 1,
            build: build.into(),
            config,
            tournament,
            steps: Vec::new(),
        });
        Ok(session)
    }
    /// Borrow the privileged log when recording was enabled at setup.
    pub fn replay(&self) -> Option<&Replay> {
        self.log.as_ref()
    }
}

impl Replay {
    /// Rebuild choices from pinned rules and continue recording. The caller
    /// authenticates stored logs and supplies the independently trusted build ID.
    pub fn restore(self, build: &str) -> Result<Session, ReplayError> {
        if self.schema != 1 || self.build != build || build.trim().is_empty() {
            return Err(ReplayError::Incompatible);
        }
        let mut session = Session::new_with_rules(self.config.clone(), self.tournament)
            .map_err(ReplayError::Setup)?;
        for step in &self.steps {
            let bad = || ReplayError::InvalidStep(session.revision());
            if step.revision != session.revision() {
                return Err(bad());
            }
            let viewer = Player::try_from(step.viewer).map_err(|_| bad())?;
            let decision = session.decision(viewer).ok_or_else(bad)?;
            session
                .submit(viewer, &decision, step.choice)
                .map_err(|_| ReplayError::InvalidStep(step.revision))?;
        }
        session.log = Some(self);
        Ok(session)
    }
}
