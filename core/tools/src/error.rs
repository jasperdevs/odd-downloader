use std::{fmt, io};

/// What can go wrong here. Each kind is told to the person in another way.
#[derive(Debug)]
pub enum Error {
    /// Somebody stopped it. `OperationCanceledException` in C#.
    Stopped,
    /// The web did not give it. `HttpRequestException` in C#.
    Web(String),
    /// A helper that could not be fetched or did not pass its check. The message is for the log.
    /// `ToolException` in C#.
    Tool { message: String, inner: Option<String> },
    /// A program did not start: it is gone, or a virus scanner took it away. `Win32Exception` in C#.
    Start(io::Error),
    /// A file or a disk. A package that can't be read has the kind `InvalidData`.
    Io(io::Error),
}

impl Error {
    pub fn tool(message: impl Into<String>) -> Self {
        Self::Tool { message: message.into(), inner: None }
    }

    pub fn is_stopped(&self) -> bool {
        matches!(self, Self::Stopped)
    }

    /// What was behind it, when something was.
    pub fn inner(&self) -> Option<&str> {
        match self {
            Self::Tool { inner, .. } => inner.as_deref(),
            _ => None,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stopped => to.write_str("The operation was canceled."),
            Self::Web(message) | Self::Tool { message, .. } => to.write_str(message),
            Self::Start(e) | Self::Io(e) => e.fmt(to),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Start(e) | Self::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}
