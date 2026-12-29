use odd_base::failures::{Failure, FailureKind, Remedy};
use odd_base::{Named, Wrong};
use odd_tools::Error;
use std::fmt;

/// Why there is nothing to download, or no file.
#[derive(Debug)]
pub enum FetchError {
    /// Somebody stopped it.
    Stopped,
    /// The link did not work, with the reason. `FetchException` in C#.
    Failed(Failure),
    /// Everything else that can break.
    Other(Error),
}

impl FetchError {
    pub(crate) fn failed(kind: FailureKind, remedy: Remedy, detail: impl Into<String>) -> Self {
        Self::Failed(Failure { kind, remedy, detail: detail.into() })
    }

    pub fn is_stopped(&self) -> bool {
        matches!(self, Self::Stopped)
    }

    /// The reason to show, or None when somebody stopped it.
    pub fn failure(&self) -> Option<Failure> {
        match self {
            Self::Stopped => None,
            Self::Failed(failure) => Some(failure.clone()),
            Self::Other(e) => {
                Some(Failure { kind: FailureKind::Unknown, remedy: Remedy::TryAgain, detail: e.to_string() })
            }
        }
    }
}

impl fmt::Display for FetchError {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stopped => Error::Stopped.fmt(to),
            Self::Failed(failure) => write!(to, "{}: {}", failure.kind.name(), failure.detail),
            Self::Other(e) => e.fmt(to),
        }
    }
}

impl std::error::Error for FetchError {}

impl From<Error> for FetchError {
    fn from(e: Error) -> Self {
        if e.is_stopped() { Self::Stopped } else { Self::Other(e) }
    }
}

impl From<std::io::Error> for FetchError {
    fn from(e: std::io::Error) -> Self {
        Self::Other(e.into())
    }
}

impl From<Wrong> for FetchError {
    fn from(e: Wrong) -> Self {
        Self::Other(Error::tool(e.0))
    }
}
