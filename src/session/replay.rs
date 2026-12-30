use super::*;
use serde::{Deserialize, Serialize};

/// Privileged log of accepted replies. The host must pin the engine revision,
/// catalogue and built-in registry together in the build identifier.
#[derive(Serialize, Deserialize)]
pub struct Replay {
    schema: u32,
    build: String,
    #[serde(flatten)]
    deal: Deal,
    pub(super) steps: Vec<Step>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    concession: Option<Concession>,
}
/// The configuration as a log writes it, with any event rules beside `config`.
/// Builds that predate [GameConfig::tournament] read them only from there and
/// would ignore the same field inside `config`.
struct Deal(GameConfig);

impl Serialize for Deal {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Wire<'a> {
            config: std::borrow::Cow<'a, GameConfig>,
            #[serde(skip_serializing_if = "TournamentRules::is_standard")]
            tournament: TournamentRules,
        }
        let tournament = self.0.tournament;
        let config = if tournament.is_standard() {
            std::borrow::Cow::Borrowed(&self.0)
        } else {
            std::borrow::Cow::Owned(self.0.clone().tournament(TournamentRules::default()))
        };
        Wire { config, tournament }.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Deal {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Wire {
            config: Config,
            tournament: Option<TournamentRules>,
        }
        // Tells rules stated inside `config` from absent ones.
        #[derive(Deserialize)]
        struct Config {
            tournament: Option<TournamentRules>,
            #[serde(flatten)]
            rest: GameConfig,
        }
        let Wire { config: Config { tournament: inner, rest }, tournament: outer } =
            Wire::deserialize(deserializer)?;
        if let (Some(inner), Some(outer)) = (inner, outer)
            && inner != outer
        {
            return Err(serde::de::Error::custom("the log states two different sets of tournament rules"));
        }
        Ok(Self(rest.tournament(outer.or(inner).unwrap_or_default())))
    }
}

#[derive(Serialize, Deserialize)]
pub(super) struct Step {
    pub(super) revision: u64,
    pub(super) viewer: u8,
    pub(super) choice: Choice,
}
/// Ends the match after every step, without answering a decision.
#[derive(Serialize, Deserialize)]
struct Concession {
    revision: u64,
    seat: u8,
}

/// Every reply answers a decision.
const REPLIES: u32 = 1;
/// A concession follows the replies. Builds that only know the first schema
/// skip the unknown field, so the number is what makes them refuse the log.
const CONCEDED: u32 = 2;

#[derive(Debug, PartialEq, Eq)]
/// Recovery or recording could not start or continue.
#[non_exhaustive]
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
        if build.trim().is_empty() {
            return Err(ReplayError::Incompatible);
        }
        let mut session = Self::new(config.clone()).map_err(ReplayError::Setup)?;
        session.log = Some(Replay {
            schema: REPLIES,
            build: build.into(),
            deal: Deal(config),
            steps: Vec::new(),
            concession: None,
        });
        Ok(session)
    }
    /// Borrow the privileged log when recording was enabled at setup.
    pub fn replay(&self) -> Option<&Replay> {
        self.log.as_ref()
    }
}

impl Replay {
    pub(super) fn concede(&mut self, revision: u64, seat: Player) {
        self.schema = CONCEDED;
        self.concession = Some(Concession { revision, seat: seat.into() });
    }

    /// Rebuild choices from pinned rules and continue recording. The caller
    /// authenticates stored logs and supplies the independently trusted build ID.
    pub fn restore(self, build: &str) -> Result<Session, ReplayError> {
        let schema = if self.concession.is_some() { CONCEDED } else { REPLIES };
        if self.schema != schema || self.build != build || build.trim().is_empty() {
            return Err(ReplayError::Incompatible);
        }
        let mut session = Session::new(self.deal.0.clone()).map_err(ReplayError::Setup)?;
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
        if let Some(end) = &self.concession {
            let bad = || ReplayError::InvalidStep(session.revision());
            if end.revision != session.revision() {
                return Err(bad());
            }
            let seat = Player::try_from(end.seat).map_err(|_| bad())?;
            session
                .concede(seat)
                .map_err(|_| ReplayError::InvalidStep(end.revision))?;
        }
        session.log = Some(self);
        Ok(session)
    }
}
