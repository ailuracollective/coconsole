//! One composition pipeline for every registry surface: it starts empty,
//! runs the explicit registration closure, validates, then seals. Each
//! registry (`Commands`, `Hooks`) keeps its discoverable associated
//! `compose` entry point; the implementation lives here once.

pub(crate) trait Composable: Sized {
    type Output;
    type Error;

    fn empty() -> Self;
    fn validate(&self) -> Result<(), Self::Error>;
    fn into_output(self) -> Self::Output;
}

/// Uniform registration surface used by the generated `register_all`
/// functions: every registry (`Commands`, `Hooks`, `Services`) stages a
/// generated descriptor through this trait and reports staging failures
/// as `Result`, so macro-generated registration code has one shape for
/// all three. When a failure surfaces still depends on the registry:
/// `Services` validates candidate names and the invoker contract at
/// registration time, `Hooks` reports a duplicate `(kind, name)` at
/// registration time, and `Commands` stages unconditionally and
/// validates the whole scope tree at composition time.
#[doc(hidden)]
pub trait RegisterDescriptor<Descriptor> {
    /// Registration failure reported by this registry.
    type Error;

    /// Stages one generated descriptor.
    fn register_descriptor(&mut self, descriptor: Descriptor) -> Result<(), Self::Error>;
}

pub(crate) fn compose_registry<T>(register: impl FnOnce(&mut T)) -> Result<T::Output, T::Error>
where
    T: Composable,
{
    let mut registry = T::empty();
    register(&mut registry);
    registry.validate()?;
    Ok(registry.into_output())
}
