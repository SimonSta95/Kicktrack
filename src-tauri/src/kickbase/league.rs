use std::collections::HashMap;

use serde::Serialize;
use serde_json::Value;

use super::json::*;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeagueManager {
    pub id: String,
    pub name: String,
    pub profile_image_path: Option<String>,
    pub is_self: bool,
    pub team_value: Option<i64>,
    pub profit: Option<i64>,
    pub points: Option<i64>,
    pub current_matchday_points: Option<i64>,
    pub average_points: Option<f64>,
    pub matchday_wins: Option<i64>,
    pub place: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeagueOverviewResponse {
    pub managers: Vec<LeagueManager>,
}

pub fn parse_league_managers(
    managers_payload: &Value,
    ranking_payload: &Value,
) -> Vec<LeagueManager> {
    let mut by_id: HashMap<String, LeagueManager> = HashMap::new();

    for value in items(managers_payload) {
        absorb_manager(&mut by_id, value);
    }
    for value in items(ranking_payload) {
        absorb_manager(&mut by_id, value);
    }

    let mut managers = by_id.into_values().collect::<Vec<_>>();
    managers.sort_by(|a, b| {
        a.place
            .unwrap_or(i64::MAX)
            .cmp(&b.place.unwrap_or(i64::MAX))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    managers
}

/// Account of the current session, used to find "me" among the league managers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnUser {
    pub id: Option<String>,
    pub name: Option<String>,
}

/// Flags the manager of the signed-in account. Kickbase does not reliably mark it
/// in the league payloads, so the user ID decides, then an unambiguous user name.
/// The stored manager only counts while the account is unknown: after an account
/// switch it may belong to somebody else.
pub fn mark_own_manager(
    managers: &mut [LeagueManager],
    own_user: Option<&OwnUser>,
    stored_id: Option<&str>,
) {
    let own_id = match own_user {
        Some(user) => managers
            .iter()
            .find(|manager| user.id.as_deref() == Some(manager.id.as_str()))
            .or_else(|| {
                let mut same_name = managers
                    .iter()
                    .filter(|manager| user.name.as_deref() == Some(manager.name.as_str()));
                same_name.next().filter(|_| same_name.next().is_none())
            }),
        None => managers
            .iter()
            .find(|manager| stored_id == Some(manager.id.as_str())),
    }
    .map(|manager| manager.id.clone());
    if let Some(own_id) = own_id {
        for manager in managers.iter_mut() {
            manager.is_self = manager.id == own_id;
        }
    }
}

fn absorb_manager(by_id: &mut HashMap<String, LeagueManager>, value: &Value) {
    let Some(id) = string_value(value, &["i", "u", "ui", "id", "managerId", "userId"]) else {
        return;
    };

    let fallback_name = format!("Manager {id}");
    let entry = by_id.entry(id.clone()).or_insert_with(|| LeagueManager {
        id,
        name: fallback_name,
        profile_image_path: None,
        is_self: false,
        team_value: None,
        profit: None,
        points: None,
        current_matchday_points: None,
        average_points: None,
        matchday_wins: None,
        place: None,
    });

    if let Some(name) = string_value(value, &["unm", "n", "name", "username"]) {
        entry.name = name;
    }
    entry.profile_image_path = string_value(value, &["uim", "im", "profileImage", "profile"])
        .or_else(|| entry.profile_image_path.clone());
    entry.is_self = bool_value(value, &["isu", "isUser", "is_user", "me"]).unwrap_or(entry.is_self);
    entry.team_value = integer_value(value, &["tv", "teamValue"]).or(entry.team_value);
    entry.profit = integer_value(value, &["prft", "profit"]).or(entry.profit);
    // `sp` and `spl` are the season points and the season place of the ranking.
    entry.points =
        integer_value(value, &["tp", "sp", "p", "points", "totalPoints"]).or(entry.points);
    entry.current_matchday_points =
        current_matchday_points(value).or(entry.current_matchday_points);
    entry.average_points = number_value(value, &["ap", "averagePoints"]).or(entry.average_points);
    entry.matchday_wins = integer_value(value, &["mdw", "matchdayWins"]).or(entry.matchday_wins);
    entry.place = integer_value(value, &["pl", "spl", "place", "rank", "ranking"]).or(entry.place);
}

pub fn merge_manager_dashboard(manager: &mut LeagueManager, payload: &Value) {
    if let Some(name) = string_value(payload, &["unm", "n", "name", "username"]) {
        manager.name = name;
    }
    manager.profile_image_path = string_value(payload, &["uim", "im", "profileImage", "profile"])
        .or_else(|| manager.profile_image_path.clone());

    // Dashboard is the most specific live manager resource. If a field is
    // present here, it wins over the compact settings/ranking payload.
    if let Some(value) = integer_value(payload, &["tv", "teamValue"]) {
        manager.team_value = Some(value);
    }
    if let Some(value) = integer_value(payload, &["prft", "profit"]) {
        manager.profit = Some(value);
    }
    if let Some(value) = integer_value(payload, &["tp", "p", "points", "totalPoints"]) {
        manager.points = Some(value);
    }
    if let Some(value) = current_matchday_points(payload) {
        manager.current_matchday_points = Some(value);
    }
    if let Some(value) = number_value(payload, &["ap", "averagePoints"]) {
        manager.average_points = Some(value);
    }
    if let Some(value) = integer_value(payload, &["mdw", "matchdayWins"]) {
        manager.matchday_wins = Some(value);
    }
    if let Some(value) = integer_value(payload, &["pl", "place", "rank", "ranking"]) {
        manager.place = Some(value);
    }
}

fn current_matchday_points(value: &Value) -> Option<i64> {
    // Live matchday points are exposed directly by the league ranking as `mdp`.
    // `ph` on the manager dashboard is historical matchday data and must never
    // overwrite the live value: during an active matchday its last entry can
    // still be the previous completed gameweek.
    integer_value(
        value,
        &[
            "mdp",
            "currentMatchdayPoints",
            "matchdayPoints",
            "currentPoints",
        ],
    )
}

fn items(value: &Value) -> Vec<&Value> {
    if let Some(array) = value.as_array() {
        return array.iter().collect();
    }

    for key in ["it", "us", "users", "managers", "ranking"] {
        if let Some(array) = value.get(key).and_then(Value::as_array) {
            return array.iter().collect();
        }
    }

    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::{current_matchday_points, mark_own_manager, parse_league_managers, OwnUser};
    use serde_json::json;

    #[test]
    fn own_manager_follows_the_signed_in_account() {
        let payload = json!({"us": [
            {"i": "1", "unm": "Anna"}, {"i": 2, "unm": "Ben"},
            {"i": "3", "unm": "Doppelt"}, {"i": "4", "unm": "Doppelt"}
        ]});
        let own = |id: Option<&str>, name: Option<&str>| {
            let user = OwnUser {
                id: id.map(str::to_owned),
                name: name.map(str::to_owned),
            };
            let mut managers = parse_league_managers(&payload, &json!(null));
            mark_own_manager(&mut managers, Some(&user), Some("1"));
            managers
                .into_iter()
                .filter(|manager| manager.is_self)
                .map(|manager| manager.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(own(Some("2"), Some("Anna")), ["2"]);
        assert_eq!(own(Some("99"), Some("Ben")), ["2"]);
        assert!(own(None, Some("Doppelt")).is_empty());
        assert!(
            own(Some("99"), None).is_empty(),
            "the stored manager must not replace a known account"
        );

        let mut managers = parse_league_managers(&payload, &json!(null));
        mark_own_manager(&mut managers, None, Some("1"));
        assert!(managers.iter().all(|m| m.is_self == (m.id == "1")));
    }

    #[test]
    fn reads_season_points_and_place_from_the_ranking() {
        let ranking = json!({"day": 14, "us": [
            {"i": "7", "n": "Anna", "sp": 15400, "mdp": 1441, "tv": 141787431, "spl": 1, "mdpl": 3}
        ]});
        let managers = parse_league_managers(&json!(null), &ranking);
        assert_eq!(managers[0].points, Some(15400));
        assert_eq!(managers[0].place, Some(1));
        assert_eq!(managers[0].current_matchday_points, Some(1441));
    }

    #[test]
    fn reads_live_matchday_points_from_ranking_field() {
        assert_eq!(current_matchday_points(&json!({"mdp": 228})), Some(228));
    }

    #[test]
    fn ignores_manager_points_history_for_live_points() {
        assert_eq!(
            current_matchday_points(&json!({"ph": [1241, 650, 587]})),
            None
        );
    }

    #[test]
    fn explicit_live_field_wins_even_when_history_exists() {
        assert_eq!(
            current_matchday_points(&json!({"mdp": 228, "ph": [1241]})),
            Some(228)
        );
    }
}
