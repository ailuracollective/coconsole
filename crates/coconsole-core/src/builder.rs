//! Generic builder contract.
//!
//! A reusable trait that any builder in the application can implement.
//! Concrete builders (identity, lifecycle, ...) provide their own
//! configuration steps and implement [`Builder::build`].

/// Contract for a builder.
///
/// `Self::Output` is the value produced and `Self::Error` the failure
/// type returned by [`build`](Builder::build). Implementing this trait
/// lets builders be used uniformly across crates.
pub trait Builder {
    /// The type produced by the builder.
    type Output;
    /// The error type returned when building fails.
    type Error;

    /// Consumes the builder and produces the configured value.
    ///
    /// # Errors
    ///
    /// Implementations return their `Error` type when the
    /// configured value cannot be produced.
    fn build(self) -> Result<Self::Output, Self::Error>;
}
