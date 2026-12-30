//! Explicit per-response random input for replay and differential execution.

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RandomDraw {
    pub seed_before: u32,
    pub seed_after: u32,
    pub sample: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TapeMode {
    /// Check all recorded values against the seeded engine.
    Verify,
    /// Replay recorded samples at matching RNG transitions.
    Supply,
}

pub struct RandomTape {
    mode: TapeMode,
    entries: Vec<RandomDraw>,
}

impl RandomTape {
    pub fn new(mode: TapeMode, entries: Vec<RandomDraw>) -> Self {
        Self { mode, entries }
    }

    pub(crate) fn consume(
        &self,
        index: usize,
        actual: RandomDraw,
    ) -> Result<RandomDraw, TapeError> {
        let Some(&expected) = self.entries.get(index) else {
            return Err(TapeError::ExtraDraw { index, actual });
        };
        let field = if expected.seed_before != actual.seed_before {
            Some("seed_before")
        } else if expected.seed_after != actual.seed_after {
            Some("seed_after")
        } else if self.mode == TapeMode::Verify && expected.sample != actual.sample {
            Some("sample")
        } else {
            None
        };
        if let Some(field) = field {
            Err(TapeError::Mismatch {
                index,
                field,
                expected,
                actual,
            })
        } else {
            Ok(expected)
        }
    }

    pub(crate) fn finish(&self, consumed: usize) -> Result<(), TapeError> {
        if let Some(&expected) = self.entries.get(consumed) {
            Err(TapeError::UnusedDraw {
                index: consumed,
                expected,
            })
        } else {
            Ok(())
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum TapeError {
    Mismatch {
        index: usize,
        field: &'static str,
        expected: RandomDraw,
        actual: RandomDraw,
    },
    ExtraDraw {
        index: usize,
        actual: RandomDraw,
    },
    UnusedDraw {
        index: usize,
        expected: RandomDraw,
    },
}

impl std::fmt::Display for TapeError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Mismatch {
                index,
                field,
                expected,
                actual,
            } => write!(
                out,
                "random tape /random/{index}/{field}: expected {expected:?}, actual {actual:?}"
            ),
            Self::ExtraDraw { index, actual } => write!(
                out,
                "random tape /random/{index}: unexpected draw {actual:?}"
            ),
            Self::UnusedDraw { index, expected } => {
                write!(out, "random tape /random/{index}: unused draw {expected:?}")
            }
        }
    }
}

impl std::error::Error for TapeError {}
