// SPDX-FileCopyrightText: 2026 Kevin Monaghan
// SPDX-License-Identifier: MIT-0

use super::*;

#[test]
fn one_oversized_query_value_is_rejected_before_insertion() {
    let mut pairs = Vec::new();
    let value = "x".repeat(MAX_QUERY_SOURCE_BYTES + 1);
    let result = push_query_value(&mut pairs, "name", &value);
    assert!(matches!(result, Err(crate::Error::InvalidRequest { .. })));
    assert_eq!(pairs, [] as [(&str, String); 0]);
}

#[test]
fn aggregate_query_size_is_bounded() {
    let mut pairs = Vec::new();
    assert!(push_query_value(&mut pairs, "name", &"x".repeat(10_000)).is_ok());
    assert!(push_query_value(&mut pairs, "name", &"y".repeat(10_000)).is_ok());
    assert!(push_query_value(&mut pairs, "name", &"z".repeat(1_000)).is_err());
    assert_eq!(
        pairs,
        [(
            "name",
            format!("{},{}", "x".repeat(10_000), "y".repeat(10_000))
        )]
    );
}

#[test]
fn values_of_one_key_share_it_and_stay_bounded_in_number() {
    let mut pairs = Vec::new();
    for id in [11, 12] {
        assert!(push_query_value(&mut pairs, "masterids", &id).is_ok());
    }
    assert!(push_query_value(&mut pairs, "count", &5).is_ok());
    assert_eq!(
        pairs,
        [("masterids", "11,12".to_owned()), ("count", "5".to_owned())]
    );

    let mut full = Vec::new();
    for id in 0..MAX_QUERY_VALUES {
        assert!(push_query_value(&mut full, "ids", &id).is_ok());
    }
    assert!(push_query_value(&mut full, "ids", &1).is_err());
}
