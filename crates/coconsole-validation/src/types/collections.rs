//! Collections subtype: `Vec<T>` and arrays measure items,
//! through garde's `simple` length mode.

fn check_length<T: garde::rules::length::simple::Simple>(
    value: &T,
    min: usize,
    max: usize,
    field: &str,
) -> Result<(), crate::error::ValidationError> {
    crate::error::map_garde(
        field,
        garde::rules::length::simple::apply(value, (min, max)),
    )
}

/// Fails when the item count of `value` is below `min`.
pub fn check_min_length<T: garde::rules::length::simple::Simple>(
    value: &T,
    min: usize,
    field: &str,
) -> Result<(), crate::error::ValidationError> {
    check_length(value, min, usize::MAX, field)
}

/// Fails when the item count of `value` is above `max`.
pub fn check_max_length<T: garde::rules::length::simple::Simple>(
    value: &T,
    max: usize,
    field: &str,
) -> Result<(), crate::error::ValidationError> {
    check_length(value, 0, max, field)
}

#[cfg(test)]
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
