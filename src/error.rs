//! Error types for MCP Manager.

/// Errors that can occur during process management.
#[derive(Debug, thiserror::Error)]
pub enum ProcessError {
    #[error("Server '{0}' is already managed")]
    AlreadyManaged(String),

    #[error("Server '{0}' is not managed")]
    NotManaged(String),

    #[error("Server '{0}' is not running")]
    NotRunning(String),

    #[error("Validation failed: {0}")]
    ValidationFailed(String),

    #[error("Failed to spawn process: {0}")]
    SpawnFailed(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Convenience alias.
pub type ProcessResult<T> = Result<T, ProcessError>;
