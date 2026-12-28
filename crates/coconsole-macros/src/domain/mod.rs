//! Domain layer: coconsole vocabulary and signature/dependency
//! analysis. Depends on `kernel` only; `inputs`, `validate` and
//! `components` build on top of this layer.

pub(crate) mod dependency;
pub(crate) mod descriptor;
pub(crate) mod signature;
pub(crate) mod support;
pub(crate) mod type_check;
pub(crate) mod type_shapes;
