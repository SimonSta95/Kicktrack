//! Player fields that several Kickbase resources share.

use serde_json::Value;

use super::json::{as_integer, integer_value, string_value};

/// Drops a first name that the display name already starts with.
pub fn separate_first_name(first_name: Option<String>, display_name: &str) -> Option<String> {
    let first = first_name?.trim().to_owned();
    if first.is_empty() {
        return None;
    }
    let display = display_name.trim().to_lowercase();
    let lower = first.to_lowercase();
    if display == lower || display.starts_with(&format!("{lower} ")) {
        return None;
    }
    Some(first)
}

/// All status codes, for example several cards at once.
pub fn status_codes(value: &Value) -> Vec<i64> {
    ["stl", "statusList"]
        .iter()
        .find_map(|key| value.get(*key).and_then(Value::as_array))
        .map(|items| {
            items
                .iter()
                .filter_map(|candidate| {
                    as_integer(candidate)
                        .or_else(|| integer_value(candidate, &["st", "status", "i", "id"]))
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn status_text(value: &Value) -> Option<String> {
    string_value(value, &["stxt", "statusText", "status_text"]).or_else(|| {
        let texts: Vec<String> = value
            .get("stl")?
            .as_array()?
            .iter()
            .filter_map(|candidate| {
                string_value(candidate, &["stxt", "txt", "text", "label", "name"])
            })
            .collect();
        (!texts.is_empty()).then(|| texts.join(" · "))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn keeps_only_first_names_that_add_something() {
        let first = |name: &str, display| separate_first_name(Some(name.into()), display);
        assert_eq!(first(" Tim ", "Kleindienst").as_deref(), Some("Tim"));
        assert_eq!(first("Tim", "tim Kleindienst"), None);
        assert_eq!(first("Raphinha", "Raphinha"), None);
        assert_eq!(first("Tim", "Timber").as_deref(), Some("Tim"));
    }

    #[test]
    fn reads_status_lists_in_all_known_shapes() {
        let value = json!({ "stl": [1, "2", { "st": 8, "txt": "Gesperrt" }] });
        assert_eq!(status_codes(&value), [1, 2, 8]);
        assert_eq!(status_text(&value).as_deref(), Some("Gesperrt"));
    }
}
