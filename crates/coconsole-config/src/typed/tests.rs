use super::{DeserializeError, from_value, to_value};
use crate::value::Value;

#[test]
fn integer_overflow_error_names_expected_type_without_digits() {
    let error = from_value::<u16>(Value::Int(70_000)).expect_err("u16 overflow");
    let shown = error.to_string();
    assert!(shown.contains("u16"), "error was: {shown}");
    assert!(!shown.contains("70000"), "error leaked digits: {shown}");
}

#[test]
fn serialize_side_integer_beyond_i64_is_rejected_not_truncated() {
    // A `u64` field reaches the checked narrowing in the
    // serializer (`serialize_u64` stores the full value), so
    // this fails if the narrowing ever degrades to truncation.
    let too_big = i64::MAX as u64 + 1;
    let error = to_value(&too_big).expect_err("u64 beyond i64::MAX");
    assert!(
        !error.to_string().contains(&too_big.to_string()),
        "error leaked the value: {error}"
    );
    assert_eq!(
        to_value(&(i64::MAX as u64)).expect("i64::MAX as u64 fits"),
        Value::Int(i64::MAX)
    );
}

#[test]
fn non_string_map_keys_are_rejected() {
    use std::collections::BTreeMap;

    assert!(to_value(&BTreeMap::from([(1_u32, "x")])).is_err());
    assert_eq!(
        to_value(&BTreeMap::from([("a.b".to_owned(), 1_u32)])).expect("string key"),
        Value::Table(BTreeMap::from([("a.b".to_owned(), Value::Int(1))]))
    );
}

#[test]
fn deserialize_error_is_a_std_error_without_a_value_source() {
    fn assert_error<T: std::error::Error>() {}
    assert_error::<DeserializeError>();
    let error = from_value::<u16>(Value::String("secret".to_owned())).expect_err("type");
    assert!(std::error::Error::source(&error).is_none());
    assert!(
        !format!("{error:?}").contains("secret"),
        "error was: {error:?}"
    );
}
