//! Kernel error type. Python maps these to `ValueError`/`RuntimeError`.

use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JefscadError {
    /// Bad dimensions, open path, wrong winding, unsupported combination.
    InvalidInput(String),
    /// A valid design feature that this tier does not implement.
    Unsupported(String),
    /// A degeneracy could not be resolved after all retries.
    Degenerate(String),
    /// An invariant would be violated.
    Topology(String),
    /// Export/import failure.
    Io(String),
}

impl fmt::Display for JefscadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput(m) => write!(f, "invalid input: {m}"),
            Self::Unsupported(m) => write!(f, "unsupported: {m}"),
            Self::Degenerate(m) => write!(f, "degenerate: {m}"),
            Self::Topology(m) => write!(f, "topology: {m}"),
            Self::Io(m) => write!(f, "io: {m}"),
        }
    }
}

impl std::error::Error for JefscadError {}

pub type Result<T> = std::result::Result<T, JefscadError>;

pub fn invalid<T>(msg: impl Into<String>) -> Result<T> {
    Err(JefscadError::InvalidInput(msg.into()))
}

pub fn unsupported<T>(msg: impl Into<String>) -> Result<T> {
    Err(JefscadError::Unsupported(msg.into()))
}

pub fn topology<T>(msg: impl Into<String>) -> Result<T> {
    Err(JefscadError::Topology(msg.into()))
}

pub fn degenerate<T>(msg: impl Into<String>) -> Result<T> {
    Err(JefscadError::Degenerate(msg.into()))
}
