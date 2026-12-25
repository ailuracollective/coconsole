//! Integer subtype: ordered bounds via garde `range`.

use crate::error::ValidationError;

fn check_bound<T>(
    value: &T,
    lower: Option<T>,
    upper: Option<T>,
    field: &str,
) -> Result<(), ValidationError>
where
    T: garde::rules::range::Bounds<Size = T> + Clone,
{
    crate::error::map_garde(field, garde::rules::range::apply(value, (lower, upper)))
}

/// Fails when `value` is below `min`.
pub fn check_min<T>(value: &T, min: &T, field: &str) -> Result<(), ValidationError>
where
    T: garde::rules::range::Bounds<Size = T> + Clone,
{
    check_bound(value, Some(min.clone()), None, field)
}

/// Fails when `value` is above `max`.
pub fn check_max<T>(value: &T, max: &T, field: &str) -> Result<(), ValidationError>
where
    T: garde::rules::range::Bounds<Size = T> + Clone,
{
    check_bound(value, None, Some(max.clone()), field)
}

#[cfg(test)]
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
