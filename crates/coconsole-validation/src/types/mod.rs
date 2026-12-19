//! Derivations by primitive subtype.
//!
//! Each subtype exposes `check_*` entry points that delegate to the
//! garde rule of the same name (`range` for numeric bounds, length
//! modes for strings and collections, `simple` for collections) when
//! the `garde` feature is on, plus tests for that subtype. Small
//! subtypes live inline here; text and cross-field rules with more
//! surface area live in their sibling files.
//!
//! Cross-type rules (`required`, `matches`, `inner`) apply by garde's
//! trait (`Required` for `Option`, `Matches` cross-field equality,
//! `Inner` per-element), not by subtype spelling.
//!
//! Macro descriptors for the `#[validate(...)]` grammar live in
//! `coconsole-macros` (one descriptor per rule). Recognized incompatible
//! type spellings are rejected at expansion; unknown or alias types pass
//! through to compiler inference.

/// Integer subtype: ordered bounds via garde `range`.
pub mod int {
    #[cfg(feature = "garde")]
    use crate::error::ValidationError;

    /// Fails when `value` is below `min`.
    #[cfg(feature = "garde")]
    pub fn check_min<T>(value: &T, min: &T, field: &str) -> Result<(), ValidationError>
    where
        T: garde::rules::range::Bounds<Size = T> + Clone,
    {
        garde::rules::range::apply(value, (Some(min.clone()), None))
            .map_err(|error| ValidationError::new(field, error.message()))
    }

    /// Fails when `value` is above `max`.
    #[cfg(feature = "garde")]
    pub fn check_max<T>(value: &T, max: &T, field: &str) -> Result<(), ValidationError>
    where
        T: garde::rules::range::Bounds<Size = T> + Clone,
    {
        garde::rules::range::apply(value, (None, Some(max.clone())))
            .map_err(|error| ValidationError::new(field, error.message()))
    }

    #[cfg(all(test, feature = "garde"))]
    mod tests {
        use super::{check_max, check_min};

        #[test]
        fn integer_checks_pass_in_range_and_fail_out_of_range() {
            type Port = u16;
            assert!(check_min(&8080_u16, &1, "port").is_ok());
            assert!(check_max(&8080_u16, &65535, "port").is_ok());
            assert!(check_min(&Port::default().max(3), &1, "alias_port").is_ok());
            assert!(check_min(&-3_i64, &-5, "offset").is_ok());

            let below = check_min(&0_u16, &1, "port").expect_err("below min");
            assert_eq!(below.field(), "port");
            assert!(below.message().contains("lower than"), "{below}");

            let above = check_max(&70_000_u32, &65535, "port").expect_err("above max");
            assert_eq!(above.field(), "port");
            assert!(above.message().contains("greater than"), "{above}");
        }
    }
}

/// Float subtype: ordered bounds via garde `range` (shared with
/// [`int`]).
pub mod float {
    #[cfg(feature = "garde")]
    pub use super::int::{check_max, check_min};

    #[cfg(all(test, feature = "garde"))]
    mod tests {
        use super::{check_max, check_min};

        #[test]
        fn float_checks_cover_decimals_and_pin_nan_semantics() {
            assert!(check_min(&1.5_f64, &0.5, "ratio").is_ok());
            assert!(check_max(&9.99_f64, &9.99, "ratio").is_ok());
            assert!(check_min(&-1.25_f32, &-2.5, "delta").is_ok());

            let above = check_max(&10.0_f64, &9.99, "ratio").expect_err("above max");
            assert_eq!(above.field(), "ratio");
            assert!(above.message().contains("greater than"), "{above}");

            // NaN comparisons are false, so ordered bounds pass NaN
            // today. Pinned semantics: refusing non-finite values is
            // a custom validator's job, not a bound's.
            assert!(check_min(&f64::NAN, &0.5, "ratio").is_ok());
            assert!(check_max(&f64::NAN, &9.99, "ratio").is_ok());
        }
    }
}

/// Collections subtype: `Vec<T>` and arrays measure items,
/// through garde's `simple` length mode.
pub mod collections {
    /// Fails when the item count of `value` is below `min`.
    #[cfg(feature = "garde")]
    pub fn check_min_length<T: garde::rules::length::simple::Simple>(
        value: &T,
        min: usize,
        field: &str,
    ) -> Result<(), crate::error::ValidationError> {
        garde::rules::length::simple::apply(value, (min, usize::MAX))
            .map_err(|error| crate::error::ValidationError::new(field, error.message()))
    }

    /// Fails when the item count of `value` is above `max`.
    #[cfg(feature = "garde")]
    pub fn check_max_length<T: garde::rules::length::simple::Simple>(
        value: &T,
        max: usize,
        field: &str,
    ) -> Result<(), crate::error::ValidationError> {
        garde::rules::length::simple::apply(value, (0, max))
            .map_err(|error| crate::error::ValidationError::new(field, error.message()))
    }

    #[cfg(all(test, feature = "garde"))]
    mod tests {
        use super::{check_max_length, check_min_length};

        #[test]
        fn collections_measure_items() {
            assert!(check_min_length(&vec![1, 2, 3], 3, "tags").is_ok());
            assert!(check_max_length(&vec![1, 2, 3], 3, "tags").is_ok());
            assert!(check_min_length(&[0_u8; 4], 5, "bytes").is_err());

            type TagList = Vec<String>;
            assert!(check_min_length(&TagList::new(), 1, "tags").is_err());
        }
    }
}

/// Cross-type rule: presence, via garde `required`.
/// Applies to `Option<T>` (garde's only `Required` impl):
/// `None` fails, `Some(_)` passes regardless of the inner
/// value — pair with the subtype rules to check both.
pub mod required {
    /// Fails when `value` is not set (`None`).
    #[cfg(feature = "garde")]
    pub fn check_required<T: garde::rules::required::Required>(
        value: &T,
        field: &str,
    ) -> Result<(), crate::error::ValidationError> {
        garde::rules::required::apply(value, ())
            .map_err(|error| crate::error::ValidationError::new(field, error.message()))
    }

    #[cfg(all(test, feature = "garde"))]
    mod tests {
        use super::check_required;

        #[test]
        fn required_rejects_none_and_passes_some() {
            assert!(check_required(&Some(8080_u16), "port").is_ok());
            let error = check_required(&None::<u16>, "port").expect_err("None rejected");
            assert_eq!(error.field(), "port");
            assert!(error.message().contains("not set"), "{error}");
        }
    }
}

/// Cross-type rule: per-element validation, via garde
/// `inner`. Elements are addressed as `field[index]` in
/// failures, mirroring garde's indexed paths; the first
/// failure wins, like every other entry point here.
pub mod inner {
    /// Fails with the first element failure of `validator` over
    /// the elements of `value` (`Vec<T>`/arrays, garde
    /// `Inner<U, Key = usize>`), re-pathed under `field[index]`.
    #[cfg(feature = "garde")]
    pub fn check_inner<T, U>(
        value: &T,
        validator: &dyn crate::validator::Validator<U>,
        field: &str,
    ) -> Result<(), crate::error::ValidationError>
    where
        T: garde::rules::inner::Inner<U, Key = usize>,
    {
        let mut failure: Option<crate::error::ValidationError> = None;
        value.validate_inner(|item, index| {
            if failure.is_none()
                && let Err(error) = validator.validate(item, &format!("{field}[{index}]"))
            {
                failure = Some(error);
            }
        });
        match failure {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    #[cfg(all(test, feature = "garde"))]
    mod tests {
        use super::check_inner;
        use crate::error::ValidationError;

        struct Even;

        impl crate::validator::Validator<u16> for Even {
            fn validate(&self, value: &u16, field: &str) -> Result<(), ValidationError> {
                if value.is_multiple_of(2) {
                    Ok(())
                } else {
                    Err(ValidationError::new(field, "must be even"))
                }
            }
        }

        #[test]
        fn inner_validates_each_element_with_indexed_paths() {
            assert!(check_inner(&vec![2_u16, 4], &Even, "ports").is_ok());
            assert!(check_inner(&Vec::<u16>::new(), &Even, "ports").is_ok());
            assert!(check_inner(&[2_u16, 4], &Even, "ports").is_ok());

            let error = check_inner(&vec![2_u16, 3, 5], &Even, "ports").expect_err("odd element");
            assert_eq!(error.field(), "ports[1]");
            assert!(error.message().contains("even"), "{error}");
        }
    }
}

pub mod matches;
pub mod string;
