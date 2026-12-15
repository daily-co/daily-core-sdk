/// An error from a [`CallClient`](crate::CallClient) request or method.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// Daily Core rejected or failed the request. The message comes from
    /// Daily Core.
    #[error("{0}")]
    Request(String),

    /// The call client was released, before or while the request ran.
    #[error("the call client has been released")]
    Released,

    /// An argument can't be passed to Daily Core, e.g. a string with a NUL
    /// byte.
    #[error("invalid argument: {0}")]
    InvalidArgument(String),

    /// Daily Core returned something unexpected.
    #[error("unexpected response from Daily Core: {0}")]
    InvalidResponse(String),

    /// [`init()`](crate::init) was called after Daily was initialized.
    #[error("Daily is already initialized")]
    AlreadyInitialized,
}

/// A `Result` with [`Error`].
pub type Result<T, E = Error> = std::result::Result<T, E>;
