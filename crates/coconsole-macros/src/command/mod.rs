//! Wires the analyzed signature and typed descriptor behind the public attribute.

mod activation;
mod expand;
mod options;
mod registration;

pub(crate) use expand::expand;
pub(crate) use registration::expand_registration;
