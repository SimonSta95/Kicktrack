//! Lenient readers for the untyped Kickbase and FotMob payloads. Fields have
//! several known names, and numbers sometimes arrive as text.

use serde_json::Value;

const MAX_DEPTH: usize = 8;

/// First non-empty text among the keys; numbers are turned into text.
pub fn string_value(value: &Value, keys: &[&str]) -> Option<String> {
    find(value, keys, as_text)
}

pub fn integer_value(value: &Value, keys: &[&str]) -> Option<i64> {
    find(value, keys, as_integer)
}

pub fn number_value(value: &Value, keys: &[&str]) -> Option<f64> {
    find(value, keys, |candidate| match candidate {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    })
}

pub fn bool_value(value: &Value, keys: &[&str]) -> Option<bool> {
    find(value, keys, |candidate| match candidate {
        Value::Bool(flag) => Some(*flag),
        Value::Number(number) => number.as_i64().map(|number| number != 0),
        Value::String(text) => match text.as_str() {
            "true" | "1" => Some(true),
            "false" | "0" => Some(false),
            _ => None,
        },
        _ => None,
    })
}

/// Like `integer_value`, but also looks inside nested objects and lists.
pub fn nested_integer_value(value: &Value, keys: &[&str]) -> Option<i64> {
    fn search(value: &Value, keys: &[&str], depth: usize) -> Option<i64> {
        if depth > MAX_DEPTH {
            return None;
        }
        integer_value(value, keys).or_else(|| match value {
            Value::Object(map) => map
                .values()
                .find_map(|child| search(child, keys, depth + 1)),
            Value::Array(items) => items
                .iter()
                .find_map(|child| search(child, keys, depth + 1)),
            _ => None,
        })
    }
    search(value, keys, 0)
}

/// The rows of a list response: either under `it` or the response itself.
pub fn list_items(payload: &Value) -> &[Value] {
    payload
        .get("it")
        .and_then(Value::as_array)
        .or_else(|| payload.as_array())
        .map(Vec::as_slice)
        .unwrap_or_default()
}

pub fn as_text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) if !text.trim().is_empty() => Some(text.trim().to_owned()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

pub fn as_integer(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number
            .as_i64()
            .or_else(|| number.as_f64().and_then(rounded)),
        Value::String(text) => {
            let text = text.trim();
            text.parse()
                .ok()
                .or_else(|| text.parse().ok().and_then(rounded))
        }
        _ => None,
    }
}

fn rounded(value: f64) -> Option<i64> {
    (value.is_finite() && value.abs() < i64::MAX as f64).then(|| value.round() as i64)
}

fn find<T>(value: &Value, keys: &[&str], read: impl Fn(&Value) -> Option<T>) -> Option<T> {
    keys.iter().find_map(|key| value.get(*key).and_then(&read))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_the_first_usable_key() {
        let value = json!({ "a": " ", "b": " Text ", "c": 7, "d": "12", "e": 2.6, "f": "x" });
        assert_eq!(string_value(&value, &["a", "b"]).as_deref(), Some("Text"));
        assert_eq!(string_value(&value, &["c"]).as_deref(), Some("7"));
        assert_eq!(integer_value(&value, &["f", "d"]), Some(12));
        assert_eq!(integer_value(&value, &["e"]), Some(3));
        assert_eq!(number_value(&value, &["d"]), Some(12.0));
        assert_eq!(bool_value(&json!({ "x": "1" }), &["x"]), Some(true));
    }

    #[test]
    fn rejects_numbers_outside_the_integer_range() {
        assert_eq!(integer_value(&json!({ "a": 1e300 }), &["a"]), None);
        assert_eq!(integer_value(&json!({ "a": "NaN" }), &["a"]), None);
    }

    #[test]
    fn searches_nested_values_only_to_a_limited_depth() {
        assert_eq!(
            nested_integer_value(&json!({ "x": [{ "day": 4 }] }), &["day"]),
            Some(4)
        );
        let mut deep = json!({ "day": 4 });
        for _ in 0..20 {
            deep = json!([deep]);
        }
        assert_eq!(nested_integer_value(&deep, &["day"]), None);
    }

    #[test]
    fn finds_list_rows_in_both_shapes() {
        assert_eq!(list_items(&json!({ "it": [1, 2] })).len(), 2);
        assert_eq!(list_items(&json!([1])).len(), 1);
        assert!(list_items(&json!({})).is_empty());
    }
}
