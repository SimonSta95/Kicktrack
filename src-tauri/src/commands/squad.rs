use std::{collections::HashMap, fs};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use tauri::State;

use crate::{
    db::{bytes_data_url, file_data_url, KickTrackDatabase, PlayerReference},
    kickbase::{
        error::CommandError,
        json::{integer_value, list_items, string_value},
        player_fields::separate_first_name,
        squad::{parse_squad, parse_team_logos, SquadResponse},
        validation::api_id,
    },
    portraits::sync_portraits_for_player_ids,
    state::AppState,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NextFixture {
    pub match_id: String,
    pub home_team_id: String,
    pub away_team_id: String,
    pub home_team_name: String,
    pub away_team_name: String,
    pub kickoff: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NextMatchdayResponse {
    pub day_number: Option<i64>,
    pub fixtures: Vec<NextFixture>,
    /// First kickoff of every matchday of the season.
    pub matchday_starts: Vec<MatchdayStart>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchdayStart {
    pub day_number: i64,
    pub kickoff: String,
}

#[tauri::command]
pub async fn league_next_matchday(
    league_id: String,
    state: State<'_, AppState>,
) -> Result<NextMatchdayResponse, CommandError> {
    let league_id = api_id(&league_id, "Liga-ID")?;
    let token = state.active_token().await?;
    let payload = state
        .kickbase
        .get_json(&token, "/v4/competitions/1/matchdays")
        .await?;

    let result = parse_next_matchday(&payload);

    #[cfg(debug_assertions)]
    crate::kt_debug!(
        "[KickTrack][DEBUG][fixtures] league={} day={:?} fixtures={}",
        league_id,
        result.day_number,
        result.fixtures.len()
    );

    Ok(result)
}

fn parse_next_matchday(payload: &Value) -> NextMatchdayResponse {
    let days = payload
        .get("it")
        .and_then(Value::as_array)
        .or_else(|| payload.as_array())
        .map(Vec::as_slice)
        .unwrap_or_default();

    // A match that was postponed must not keep its old matchday on screen, so
    // the search starts at the last matchday that is mostly finished. Partially
    // played matchdays stay visible until complete.
    let current = days
        .iter()
        .rposition(|day| {
            let matches = day_matches(day).map(Vec::as_slice).unwrap_or_default();
            let finished = matches
                .iter()
                .filter(|fixture| match_status(fixture) == Some(2))
                .count();
            finished * 2 > matches.len()
        })
        .unwrap_or(0);
    let selected = days[current.min(days.len())..].iter().find(|day| {
        day_matches(day).is_some_and(|matches| {
            matches
                .iter()
                .any(|fixture| match_status(fixture) != Some(2))
        })
    });

    NextMatchdayResponse {
        day_number: selected.and_then(matchday_number),
        fixtures: selected
            .and_then(day_matches)
            .into_iter()
            .flatten()
            .filter_map(parse_fixture)
            .collect(),
        matchday_starts: days
            .iter()
            .filter_map(|day| {
                Some(MatchdayStart {
                    day_number: matchday_number(day)?,
                    // Kickbase sends UTC times in one format, so they sort as text.
                    kickoff: day_matches(day)?.iter().filter_map(match_kickoff).min()?,
                })
            })
            .collect(),
    }
}

fn matchday_number(day: &Value) -> Option<i64> {
    integer_value(day, &["day", "dn", "dayNumber"])
}

fn match_kickoff(fixture: &Value) -> Option<String> {
    string_value(fixture, &["dt", "md", "date", "kickoff"])
}

fn day_matches(day: &Value) -> Option<&Vec<Value>> {
    day.get("it")
        .and_then(Value::as_array)
        .or_else(|| day.get("ms").and_then(Value::as_array))
        .or_else(|| day.get("matches").and_then(Value::as_array))
}

fn match_status(fixture: &Value) -> Option<i64> {
    integer_value(fixture, &["st", "status"])
}

fn parse_fixture(fixture: &Value) -> Option<NextFixture> {
    let home_team_id = string_value(fixture, &["t1", "t1i", "homeTeamId", "home_team_id"])?;
    let away_team_id = string_value(fixture, &["t2", "t2i", "awayTeamId", "away_team_id"])?;

    Some(NextFixture {
        match_id: string_value(fixture, &["mi", "id", "matchId"]).unwrap_or_default(),
        home_team_id,
        away_team_id,
        home_team_name: string_value(fixture, &["t1sy", "t1n", "homeTeamName", "home_team_name"])
            .unwrap_or_else(|| "Heimteam".to_string()),
        away_team_name: string_value(fixture, &["t2sy", "t2n", "awayTeamName", "away_team_name"])
            .unwrap_or_else(|| "Auswärtsteam".to_string()),
        kickoff: match_kickoff(fixture),
    })
}

#[tauri::command]
pub async fn league_squad(
    league_id: String,
    state: State<'_, AppState>,
) -> Result<SquadResponse, CommandError> {
    let league_id = api_id(&league_id, "Liga-ID")?;
    let token = state.active_token().await?;
    let payload = state
        .kickbase
        .get_json(&token, &format!("/v4/leagues/{league_id}/squad"))
        .await?;

    let mut squad = parse_squad(&payload)?;

    // Logo mapping is additive. If Kickbase changes this auxiliary endpoint,
    // the squad itself still loads and falls back to already cached logo data.
    if let Ok(team_payload) = state
        .kickbase
        .get_json(&token, &format!("/v4/leagues/{league_id}/lineup/teams"))
        .await
    {
        let logo_map = parse_team_logos(&team_payload);
        if !logo_map.is_empty() {
            if let Err(error) = KickTrackDatabase::open_default()?.upsert_team_logos(&logo_map) {
                #[cfg(debug_assertions)]
                crate::kt_debug!(
                    "[KickTrack][DEBUG][squad:logos] cache metadata write failed: {:?}",
                    error
                );
            }
        }
    }

    // Live Kickbase payloads are authoritative for player existence. Register
    // every currently seen player before enrichment, so post-transfer-window
    // arrivals are not limited to the historical DB snapshot.
    let portrait_ids = squad
        .players
        .iter()
        .map(|player| player.id.clone())
        .collect::<Vec<_>>();
    let references = squad
        .players
        .iter()
        .map(|player| {
            PlayerReference::from_live(
                &player.id,
                &player.name,
                player.first_name.as_deref(),
                player.team_id.as_deref(),
                &player.position,
            )
        })
        .collect::<Vec<_>>();
    KickTrackDatabase::open_default()?.upsert_player_references(&references)?;

    // Incremental auto-sync: only newly seen/missing player IDs reach FotMob.
    // Cached, rejected and manual-review mappings are skipped by the DB query.
    match sync_portraits_for_player_ids(&league_id, &portrait_ids, &state).await {
        Ok(summary) =>
        {
            #[cfg(debug_assertions)]
            if summary.requested > 0 {
                crate::kt_debug!(
                    "[KickTrack][DEBUG][portrait:auto] source=squad requested={} cached={} review={} failed={}",
                    summary.requested, summary.cached, summary.review, summary.failed
                );
            }
        }
        Err(error) => {
            #[cfg(debug_assertions)]
            crate::kt_debug!(
                "[KickTrack][DEBUG][portrait:auto] source=squad failed={:?}",
                error
            );
        }
    }

    let db = KickTrackDatabase::open_default()?;
    let mut logo_cache: HashMap<String, Option<String>> = HashMap::new();

    for player in &mut squad.players {
        let enrichment = db.player_enrichment(&player.id, player.team_id.as_deref())?;
        if player.first_name.is_none() {
            player.first_name = separate_first_name(enrichment.first_name.clone(), &player.name);
        } else {
            player.first_name = separate_first_name(player.first_name.take(), &player.name);
        }
        player.club_name = enrichment.club_name;
        player.portrait_data_url = enrichment.portrait_data_url;

        let Some(team_id) = player.team_id.clone() else {
            continue;
        };

        if let Some(cached) = logo_cache.get(&team_id) {
            player.team_logo_data_url = cached.clone();
            continue;
        }

        let local_logo = enrichment
            .team_logo_local_path
            .as_deref()
            .and_then(file_data_url);

        let resolved = if local_logo.is_some() {
            local_logo
        } else if let Some(remote_path) = enrichment.team_logo_remote_path.as_deref() {
            match state.kickbase.get_bytes(&token, remote_path).await {
                Ok(bytes) => {
                    if let Ok(cache_path) = db.team_logo_cache_path(&team_id, remote_path) {
                        match fs::write(&cache_path, &bytes) {
                            Ok(()) => {
                                if let Err(error) =
                                    db.set_team_logo_local_path(&team_id, &cache_path)
                                {
                                    #[cfg(debug_assertions)]
                                    crate::kt_debug!(
                                        "[KickTrack][DEBUG][squad:logos] local path write failed team={}: {:?}",
                                        team_id, error
                                    );
                                }
                            }
                            Err(error) => {
                                #[cfg(debug_assertions)]
                                crate::kt_debug!(
                                    "[KickTrack][DEBUG][squad:logos] cache file write failed team={}: {}",
                                    team_id, error
                                );
                            }
                        }
                    }
                    Some(bytes_data_url(&bytes, remote_path))
                }
                Err(_) => None,
            }
        } else {
            None
        };

        logo_cache.insert(team_id, resolved.clone());
        player.team_logo_data_url = resolved;
    }

    // The compact squad payload omits `fn` for many players. Resolve all missing
    // first names with one competition-catalog request instead of N player-detail
    // requests. This keeps the squad/sales UI complete without a request fan-out.
    if squad
        .players
        .iter()
        .any(|player| player.first_name.is_none())
    {
        if let Ok(catalog) = state
            .kickbase
            .get_json(&token, "/v4/competitions/1/players?position=0&sorting=1")
            .await
        {
            let names = competition_first_names(&catalog);
            for player in &mut squad.players {
                if player.first_name.is_none() {
                    player.first_name = names
                        .get(&player.id)
                        .cloned()
                        .flatten()
                        .and_then(|first| separate_first_name(Some(first), &player.name));
                }
            }
        }
    }

    Ok(squad)
}

fn competition_first_names(payload: &Value) -> HashMap<String, Option<String>> {
    list_items(payload)
        .iter()
        .filter_map(|item| {
            let id = string_value(item, &["i", "pi", "id"])?;
            let display = string_value(item, &["n", "pn", "name"]).unwrap_or_default();
            let first = string_value(item, &["fn", "firstName"]);
            Some((id, separate_first_name(first, &display)))
        })
        .collect()
}

#[cfg(test)]
mod next_matchday_tests {
    use super::parse_next_matchday;
    use serde_json::json;

    #[test]
    fn parses_current_matchday_shape() {
        let payload = json!({
            "it": [
                {
                    "day": 1,
                    "it": [{ "mi": "old", "t1": "2", "t2": "3", "t1sy": "FCB", "t2sy": "BVB", "st": 2, "dt": "2026-08-28T18:30:00Z" }]
                },
                {
                    "day": 2,
                    "it": [{ "mi": "next", "t1": "4", "t2": "5", "t1sy": "B04", "t2sy": "RBL", "st": 0, "dt": "2026-09-11T18:30:00Z" }]
                }
            ]
        });

        let result = parse_next_matchday(&payload);
        assert_eq!(result.day_number, Some(2));
        assert_eq!(result.fixtures.len(), 1);
        assert_eq!(result.fixtures[0].home_team_id, "4");
        assert_eq!(result.fixtures[0].away_team_name, "RBL");
    }

    #[test]
    fn parses_alternative_ms_shape() {
        let payload = json!({
            "it": [{
                "day": 3,
                "ms": [{
                    "mi": "alt",
                    "t1i": "9",
                    "t2i": "11",
                    "t1n": "Frankfurt",
                    "t2n": "Freiburg",
                    "st": 0,
                    "md": "2026-09-18T18:30:00Z"
                }]
            }]
        });

        let result = parse_next_matchday(&payload);
        assert_eq!(result.day_number, Some(3));
        assert_eq!(result.fixtures[0].home_team_name, "Frankfurt");
        assert_eq!(
            result.fixtures[0].kickoff.as_deref(),
            Some("2026-09-18T18:30:00Z")
        );
    }
}

#[cfg(test)]
mod tests {
    use super::parse_next_matchday;
    use serde_json::{json, Value};

    fn day(number: i64, matches: &[(i64, &str)]) -> Value {
        let matches: Vec<Value> = matches
            .iter()
            .map(|(status, kickoff)| json!({"t1": "2", "t2": "3", "st": status, "dt": kickoff}))
            .collect();
        json!({"day": number, "it": matches})
    }

    #[test]
    fn keeps_a_running_matchday_and_reports_every_start() {
        let result = parse_next_matchday(&json!({"it": [
            day(1, &[(2, "2026-08-28T18:30:00Z")]),
            day(2, &[(0, "2026-09-05T13:30:00Z"), (2, "2026-09-04T18:30:00Z")]),
            day(3, &[(0, "2026-09-11T18:30:00Z")]),
        ]}));
        assert_eq!(result.day_number, Some(2));
        assert_eq!(result.fixtures.len(), 2);
        let starts: Vec<_> = result
            .matchday_starts
            .iter()
            .map(|start| start.kickoff.as_str())
            .collect();
        assert_eq!(
            starts,
            [
                "2026-08-28T18:30:00Z",
                "2026-09-04T18:30:00Z",
                "2026-09-11T18:30:00Z"
            ]
        );
    }

    #[test]
    fn a_postponed_match_does_not_hold_back_the_next_matchday() {
        let played = (2, "2026-09-04T18:30:00Z");
        let result = parse_next_matchday(&json!({"it": [
            day(1, &[(0, "2026-10-20T18:30:00Z"), played, played]),
            day(2, &[played, played]),
            day(3, &[(0, "2026-09-11T18:30:00Z")]),
        ]}));
        assert_eq!(result.day_number, Some(3));
    }

    #[test]
    fn survives_a_season_without_open_matches() {
        assert_eq!(parse_next_matchday(&json!({})).day_number, None);
        let over = json!({"it": [day(34, &[(2, "2027-05-22T13:30:00Z")])]});
        assert_eq!(parse_next_matchday(&over).day_number, None);
    }
}
