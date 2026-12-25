//! Return-shape contracts: machine capability and the native-value
//! preservation seam generated adapters compile-check against.

use std::process::ExitCode;

use crate::commands::command_output::CommandOutput;
use crate::core_contracts::error::CommandError;

use super::preserved::PreservedNative;

/// A native success value that can be preserved to the output layer.
///
/// Implemented by the facade for `()`, `String` and `ExitCode`, and
/// automatically for every public [`CommandOutput`] value. That blanket
/// implementation preserves the text and optional JSON renderings and
/// honours `CommandOutput::CONTAINS_SECRET`, so a derived or hand-written
/// custom output is a handler return without touching this seam.
#[doc(hidden)]
pub trait NativeValue {
    /// Whether this value carries a typed secret: the internal
    /// detection marker the pipeline reads at normalization, before
    /// any rendering is captured. `Secret<T>` sets it; a custom
    /// output type carrying a `Secret` declares it on its own manual
    /// `NativeValue` implementation. Unmarked wrappers that leak a
    /// secret through their own rendering are the documented bypass
    /// (see `Secret`).
    const CONTAINS_SECRET: bool = false;

    /// Whether machine mode may select this return type; custom values
    /// delegate to their public [`CommandOutput::JSON_CAPABLE`].
    const JSON_CAPABLE: bool = false;

    /// Preserves this value without stringification.
    fn preserved_value(self) -> PreservedNative;

    /// Mode-aware preservation: `want_json` mirrors the resolved
    /// output mode, so a JSON-capable value renders its JSON payload
    /// only when machine rendering selected it. The default delegates
    /// to [`NativeValue::preserved_value`], keeping existing manual
    /// implementations working unchanged; implementations that render
    /// through `normalize_command_output_preserved_for` override this
    /// to skip the payload the resolved mode will not select.
    fn preserved_value_for(self, _want_json: bool) -> PreservedNative
    where
        Self: Sized,
    {
        self.preserved_value()
    }
}

/// A compatible handler return: a native value, or
/// `Result<T, CommandError>` where `T` is a native value. No other
/// error type is compatible.
#[doc(hidden)]
pub trait NativeReturn {
    /// Whether this return carries a typed secret, propagated
    /// from the success value's [`NativeValue::CONTAINS_SECRET`].
    const CONTAINS_SECRET: bool;

    /// Whether machine mode may select this return, propagated from
    /// the success value's [`NativeValue::JSON_CAPABLE`].
    const JSON_CAPABLE: bool;

    /// Preserves this return without stringification.
    fn preserved(self) -> PreservedNative;

    /// Mode-aware preservation: `want_json` mirrors the resolved
    /// output mode (see [`NativeValue::preserved_value_for`]). The
    /// default delegates to [`NativeReturn::preserved`].
    fn preserved_for(self, _want_json: bool) -> PreservedNative
    where
        Self: Sized,
    {
        self.preserved()
    }
}

impl<T: NativeValue> NativeReturn for T {
    const CONTAINS_SECRET: bool = T::CONTAINS_SECRET;
    const JSON_CAPABLE: bool = T::JSON_CAPABLE;

    fn preserved(self) -> PreservedNative {
        self.preserved_value()
    }

    fn preserved_for(self, want_json: bool) -> PreservedNative {
        self.preserved_value_for(want_json)
    }
}

impl<V: NativeValue> NativeReturn for Result<V, CommandError> {
    const CONTAINS_SECRET: bool = V::CONTAINS_SECRET;
    const JSON_CAPABLE: bool = V::JSON_CAPABLE;

    fn preserved(self) -> PreservedNative {
        match self {
            Ok(value) => value.preserved_value(),
            Err(error) => PreservedNative::Failure(error),
        }
    }

    fn preserved_for(self, want_json: bool) -> PreservedNative {
        match self {
            Ok(value) => value.preserved_value_for(want_json),
            Err(error) => PreservedNative::Failure(error),
        }
    }
}

impl<T: CommandOutput> NativeValue for T {
    const CONTAINS_SECRET: bool = T::CONTAINS_SECRET;
    const JSON_CAPABLE: bool = T::JSON_CAPABLE;

    fn preserved_value(self) -> PreservedNative {
        if T::CONTAINS_SECRET {
            PreservedNative::Failure(crate::input::secret::secret_failure())
        } else {
            super::preserved::normalize_command_output_preserved(self)
        }
    }

    fn preserved_value_for(self, want_json: bool) -> PreservedNative {
        if T::CONTAINS_SECRET {
            PreservedNative::Failure(crate::input::secret::secret_failure())
        } else {
            super::preserved::normalize_command_output_preserved_for(self, want_json)
        }
    }
}

impl NativeValue for () {
    const JSON_CAPABLE: bool = true;

    fn preserved_value(self) -> PreservedNative {
        PreservedNative::Silent
    }
}

impl NativeValue for String {
    const JSON_CAPABLE: bool = true;

    fn preserved_value(self) -> PreservedNative {
        // An empty String writes nothing in text mode, like ().
        if self.is_empty() {
            PreservedNative::Silent
        } else {
            PreservedNative::Text(self)
        }
    }
}

impl NativeValue for ExitCode {
    const JSON_CAPABLE: bool = true;

    fn preserved_value(self) -> PreservedNative {
        PreservedNative::Status(self)
    }
}
