use std::{
    collections::{BTreeSet, HashMap},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::Serialize;
use serde_json::Value;
use tauri::State;

use crate::{
    db::KickTrackDatabase,
    kickbase::{
        client::KickbaseClient,
        error::CommandError,
        json::{as_text, integer_value, list_items, nested_integer_value, string_value},
        league::{mark_own_manager, parse_league_managers, LeagueManager},
        validation::api_id,
    },
    state::AppState,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveLineupPlayer {
    pub player_id: String,
    pub name: String,
    pub position: Option<i64>,
    /// Missing until the club page lists the player for this matchday.
    pub points: Option<i64>,
    pub team_id: Option<String>,
    pub status: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveMatchdayResponse {
    pub day_number: Option<i64>,
    pub managers: Vec<LeagueManager>,
    pub own_lineup: Vec<LiveLineupPlayer>,
    pub own_lineup_available: bool,
    pub updated_at_unix: u64,
}

#[tauri::command]
pub async fn live_matchday(
    league_id: String,
    state: State<'_, AppState>,
) -> Result<LiveMatchdayResponse, CommandError> {
    let league_id = api_id(&league_id, "Liga-ID")?;
    let token = state.active_token().await?;
    let managers_payload = state
        .kickbase
        .get_json(
            &token,
            &format!("/v4/leagues/{league_id}/settings/managers"),
        )
        .await?;
    let ranking_payload = state
        .kickbase
        .get_json(&token, &format!("/v4/leagues/{league_id}/ranking"))
        .await?;
    let mut managers = parse_league_managers(&managers_payload, &ranking_payload);
    let own_user = state.own_user(&token).await;
    let stored_own_id = KickTrackDatabase::open_default()?.self_manager_id(&league_id)?;
    mark_own_manager(&mut managers, own_user.as_ref(), stored_own_id.as_deref());
    managers.sort_by(|a, b| {
        b.current_matchday_points
            .unwrap_or(i64::MIN)
            .cmp(&a.current_matchday_points.unwrap_or(i64::MIN))
            .then_with(|| {
                a.place
                    .unwrap_or(i64::MAX)
                    .cmp(&b.place.unwrap_or(i64::MAX))
            })
    });

    let day_number = nested_integer_value(
        &ranking_payload,
        &[
            "day",
            "dn",
            "md",
            "matchday",
            "dayNumber",
            "currentMatchday",
        ],
    );
    let own_id = managers
        .iter()
        .find(|manager| manager.is_self)
        .map(|manager| manager.id.clone());
    let overview = state
        .kickbase
        .get_json(&token, &format!("/v4/leagues/{league_id}/lineup/overview"))
        .await;
    let scored_ids = own_id
        .as_deref()
        .map(|own_id| scored_lineup(&ranking_payload, own_id))
        .unwrap_or_default();
    let own_lineup_available = overview.is_ok() || !scored_ids.is_empty();
    let mut own_lineup = own_lineup(&scored_ids, overview.as_ref().ok());
    {
        let db = KickTrackDatabase::open_default()?;
        for player in own_lineup.iter_mut().filter(|p| p.team_id.is_none()) {
            if let Some(stored) = db.stored_player(&player.player_id)? {
                player.name = stored.display_name;
                player.team_id = stored.team_id;
                player.position = player.position.or(stored.position);
            }
        }
    }
    if let Some(day_number) = day_number.filter(|day| *day > 0) {
        let points = matchday_points(&state, &token, day_number, &own_lineup).await;
        for player in &mut own_lineup {
            player.points = points.get(&player.player_id).copied();
        }
    }
    let updated_at_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);

    Ok(LiveMatchdayResponse {
        day_number,
        managers,
        own_lineup,
        own_lineup_available,
        updated_at_unix,
    })
}

/// Players whose points count for the matchday of the ranking. This can differ
/// from the lineup overview, which already shows the next matchday.
fn scored_lineup(ranking: &Value, own_id: &str) -> Vec<String> {
    ranking
        .get("us")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|manager| string_value(manager, &["i"]).as_deref() == Some(own_id))
        .and_then(|manager| manager.get("lp"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(as_text)
        .collect()
}

/// Master data comes from the lineup overview, which has no matchday points.
/// Without a scored lineup the overview also decides who is listed.
fn own_lineup(scored_ids: &[String], overview: Option<&Value>) -> Vec<LiveLineupPlayer> {
    let known = overview
        .and_then(|payload| payload.get("lp"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|player| {
            let player_id = string_value(player, &["pi", "i"])?;
            Some(LiveLineupPlayer {
                name: string_value(player, &["n", "pn"])
                    .unwrap_or_else(|| format!("Spieler {player_id}")),
                position: integer_value(player, &["pos"]),
                points: None,
                team_id: string_value(player, &["tid"]),
                status: integer_value(player, &["st"]),
                player_id,
            })
        })
        .collect::<Vec<_>>();
    if scored_ids.is_empty() {
        return known;
    }
    scored_ids
        .iter()
        .map(|id| {
            known
                .iter()
                .find(|player| player.player_id == *id)
                .cloned()
                .unwrap_or_else(|| LiveLineupPlayer {
                    player_id: id.clone(),
                    name: format!("Spieler {id}"),
                    position: None,
                    points: None,
                    team_id: None,
                    status: None,
                })
        })
        .collect()
}

/// Points per player, read once per club in the lineup. A club that cannot be
/// loaded only leaves its own players without points.
async fn matchday_points(
    state: &AppState,
    token: &str,
    day_number: i64,
    lineup: &[LiveLineupPlayer],
) -> HashMap<String, i64> {
    let teams = lineup
        .iter()
        .filter_map(|player| api_id(player.team_id.as_deref()?, "Vereins-ID").ok())
        .collect::<BTreeSet<_>>();
    let mut tasks = tokio::task::JoinSet::new();
    for team_id in teams {
        let client: KickbaseClient = state.kickbase.clone();
        let token = token.to_owned();
        let semaphore = state.player_request_limit.clone();
        tasks.spawn(async move {
            let _permit = semaphore.acquire_owned().await.ok()?;
            let path =
                format!("/v4/competitions/1/teams/{team_id}/teamcenter?dayNumber={day_number}");
            client.get_json(&token, &path).await.ok()
        });
    }
    let mut points = HashMap::new();
    while let Some(result) = tasks.join_next().await {
        if let Ok(Some(payload)) = result {
            points.extend(club_points(&payload));
        }
    }
    points
}

fn club_points(payload: &Value) -> Vec<(String, i64)> {
    list_items(payload)
        .iter()
        .filter_map(|player| {
            Some((
                string_value(player, &["i"])?,
                integer_value(player, &["p"])?,
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{club_points, own_lineup, scored_lineup};
    use serde_json::json;

    #[test]
    fn lists_the_scored_lineup_with_the_data_of_the_overview() {
        let ranking = json!({"day": 14, "us": [
            {"i": "1", "mdp": 90, "lp": [55]},
            {"i": "2", "mdp": 80, "lp": [173, "237", null]}
        ]});
        let overview = json!({"lp": [
            {"pi": "173", "n": "Tah", "pos": 2, "tid": "2", "st": 0, "ap": 110},
            {"pi": "999", "n": "Neu", "pos": 4, "tid": "3"}
        ]});
        let ids = scored_lineup(&ranking, "2");
        assert_eq!(ids, ["173", "237"]);

        let lineup = own_lineup(&ids, Some(&overview));
        assert_eq!(lineup.len(), 2);
        assert_eq!(lineup[0].name, "Tah");
        assert_eq!(lineup[0].team_id.as_deref(), Some("2"));
        assert_eq!(
            lineup[0].points, None,
            "`ap` is an average, not live points"
        );
        assert_eq!(lineup[1].name, "Spieler 237");
        assert_eq!(own_lineup(&[], Some(&overview)).len(), 2);
        assert!(own_lineup(&[], None).is_empty());
    }

    #[test]
    fn reads_points_per_player_from_the_club_page() {
        let payload = json!({"tid": "2", "p": 2805, "it": [
            {"i": "173", "n": "Tah", "p": 105}, {"i": "237", "p": -4}, {"i": "300"}
        ]});
        assert_eq!(
            club_points(&payload),
            [("173".to_owned(), 105), ("237".to_owned(), -4)]
        );
    }
}
