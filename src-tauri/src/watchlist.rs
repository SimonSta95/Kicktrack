use std::{
    collections::HashMap,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::Serialize;
use tauri::{State, UserAttentionType, WebviewWindow};

use crate::{
    db::{KickTrackDatabase, WatchAlert, WatchAlertDraft, WatchState},
    kickbase::{
        error::CommandError,
        market::parse_market,
        player::parse_player_detail,
        squad::{parse_position, PlayerPosition},
        validation::api_id,
    },
    state::AppState,
};

/// Players that are not listed need one request each, so the list stays bounded.
const MAX_WATCHED_PLAYERS: usize = 30;
const EXPIRY_ALERT_SECONDS: i64 = 60 * 60;
/// Expiry times of one listing vary by a few seconds between responses.
const SAME_LISTING_TOLERANCE_SECONDS: i64 = 30 * 60;
const MIN_VALUE_JUMP: i64 = 100_000;
const LARGE_VALUE_JUMP: i64 = 500_000;
const VALUE_JUMP_PERCENT: f64 = 8.0;

const STATUS_LABELS: [(i64, &str); 9] = [
    (1, "Verletzt"),
    (2, "Angeschlagen"),
    (4, "Aufbautraining"),
    (8, "Rot gesperrt"),
    (16, "Gelb-Rot gesperrt"),
    (32, "Gelb gesperrt"),
    (64, "Nicht im Kader"),
    (128, "Nicht in Liga"),
    (256, "Abwesend"),
];

#[derive(Debug, Clone, Default)]
struct Observation {
    status_codes: Option<Vec<i64>>,
    market_value: Option<i64>,
    listed: bool,
    listing_expires_at: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchlistPlayer {
    pub player_id: String,
    pub name: String,
    pub first_name: Option<String>,
    pub team_id: Option<String>,
    pub portrait_data_url: Option<String>,
    pub position: PlayerPosition,
    pub market_value: Option<i64>,
    pub market_value_change_24h: Option<i64>,
    pub average_points: Option<f64>,
    pub status: Option<i64>,
    pub status_list: Vec<i64>,
    pub status_text: Option<String>,
    pub listed: bool,
    pub price: Option<i64>,
    /// Unix seconds.
    pub listing_expires_at: Option<i64>,
    /// False if Kickbase did not deliver current data for this player.
    pub available: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchlistResponse {
    pub players: Vec<WatchlistPlayer>,
    pub alerts: Vec<WatchAlert>,
}

#[tauri::command]
pub fn watchlist_player_ids(league_id: String) -> Result<Vec<String>, CommandError> {
    let league_id = api_id(&league_id, "Liga-ID")?;
    Ok(KickTrackDatabase::open_default()?
        .watched_players(&league_id)?
        .into_iter()
        .map(|player| player.player_id)
        .collect())
}

#[tauri::command]
pub fn watchlist_add(
    league_id: String,
    player_id: String,
    player_name: String,
) -> Result<(), CommandError> {
    let league_id = api_id(&league_id, "Liga-ID")?;
    let player_id = api_id(&player_id, "Spieler-ID")?;
    let player_name = player_name.trim().chars().take(80).collect::<String>();
    if player_name.is_empty() {
        return Err(CommandError::http(400, "Der Spielername fehlt."));
    }
    let db = KickTrackDatabase::open_default()?;
    let watched = db.watched_players(&league_id)?;
    if watched.len() >= MAX_WATCHED_PLAYERS
        && !watched.iter().any(|player| player.player_id == player_id)
    {
        return Err(CommandError::http(
            400,
            format!("Die Merkliste ist mit {MAX_WATCHED_PLAYERS} Spielern voll."),
        ));
    }
    db.add_watched_player(&league_id, &player_id, &player_name)
}

#[tauri::command]
pub fn watchlist_remove(league_id: String, player_id: String) -> Result<(), CommandError> {
    let league_id = api_id(&league_id, "Liga-ID")?;
    let player_id = api_id(&player_id, "Spieler-ID")?;
    KickTrackDatabase::open_default()?.remove_watched_player(&league_id, &player_id)
}

#[tauri::command]
pub fn watchlist_mark_read(league_id: String, last_alert_id: i64) -> Result<(), CommandError> {
    let league_id = api_id(&league_id, "Liga-ID")?;
    KickTrackDatabase::open_default()?.mark_watch_alerts_read(&league_id, last_alert_id)
}

/// Loads current data for all watched players and records new alerts.
#[tauri::command]
pub async fn watchlist(
    league_id: String,
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<WatchlistResponse, CommandError> {
    let league_id = api_id(&league_id, "Liga-ID")?;
    let watched = KickTrackDatabase::open_default()?.watched_players(&league_id)?;
    if watched.is_empty() {
        return Ok(WatchlistResponse {
            players: Vec::new(),
            alerts: Vec::new(),
        });
    }

    let token = state.active_token().await?;
    let market = parse_market(
        &state
            .kickbase
            .get_json(&token, &format!("/v4/leagues/{league_id}/market"))
            .await?,
    )?;
    let now = unix_now();
    let mut by_id = HashMap::<String, WatchlistPlayer>::new();
    for entry in market.entries {
        if !watched
            .iter()
            .any(|player| player.player_id == entry.player_id)
        {
            continue;
        }
        by_id.insert(
            entry.player_id.clone(),
            WatchlistPlayer {
                player_id: entry.player_id,
                name: entry.name,
                first_name: entry.first_name,
                team_id: entry.team_id,
                portrait_data_url: None,
                position: entry.position,
                market_value: entry.market_value,
                market_value_change_24h: entry.market_value_change_24h,
                average_points: entry.average_points,
                status: entry.status,
                status_list: entry.status_list,
                status_text: entry.status_text,
                listed: true,
                price: entry.price,
                listing_expires_at: entry
                    .expires_in_seconds
                    .filter(|seconds| *seconds >= 0)
                    .map(|seconds| now.saturating_add(seconds)),
                available: true,
            },
        );
    }

    let mut tasks = tokio::task::JoinSet::new();
    for player in &watched {
        if by_id.contains_key(&player.player_id) {
            continue;
        }
        let player_id = api_id(&player.player_id, "Spieler-ID")?;
        let client = state.kickbase.clone();
        let limit = state.player_request_limit.clone();
        let token = token.clone();
        let league_id = league_id.clone();
        tasks.spawn(async move {
            let _permit = limit.acquire_owned().await.ok()?;
            let payload = client
                .get_json(
                    &token,
                    &format!("/v4/leagues/{league_id}/players/{player_id}"),
                )
                .await
                .ok()?;
            let detail = parse_player_detail(&payload, &player_id).ok()?;
            Some(WatchlistPlayer {
                player_id,
                name: detail.name,
                first_name: detail.first_name,
                team_id: detail.team_id,
                portrait_data_url: None,
                position: parse_position(detail.position),
                market_value: detail.market_value,
                market_value_change_24h: detail.market_value_change_24h,
                average_points: detail.average_points,
                status: detail.status,
                status_list: detail.status_list,
                status_text: detail.status_text,
                listed: false,
                price: None,
                listing_expires_at: None,
                available: true,
            })
        });
    }
    while let Some(result) = tasks.join_next().await {
        if let Ok(Some(player)) = result {
            by_id.insert(player.player_id.clone(), player);
        }
    }

    let observations = by_id
        .values()
        .map(|player| {
            (
                player.player_id.clone(),
                Observation {
                    status_codes: player
                        .status
                        .map(|status| active_status_codes(status, &player.status_list)),
                    market_value: player.market_value,
                    listed: player.listed,
                    listing_expires_at: player.listing_expires_at,
                },
            )
        })
        .collect::<Vec<_>>();

    let mut db = KickTrackDatabase::open_default()?;
    let created =
        db.apply_watch_observations(&league_id, &observations, now, |previous, current| {
            evaluate(previous, current, now)
        })?;
    if created > 0 {
        // Flashes the taskbar entry while KickTrack is in the background.
        let _ = window.request_user_attention(Some(UserAttentionType::Informational));
    }

    let mut players = Vec::with_capacity(watched.len());
    for entry in watched {
        let mut player = by_id
            .remove(&entry.player_id)
            .unwrap_or_else(|| WatchlistPlayer {
                player_id: entry.player_id,
                name: entry.player_name,
                first_name: None,
                team_id: None,
                portrait_data_url: None,
                position: PlayerPosition::Unknown,
                market_value: None,
                market_value_change_24h: None,
                average_points: None,
                status: None,
                status_list: Vec::new(),
                status_text: None,
                listed: false,
                price: None,
                listing_expires_at: None,
                available: false,
            });
        let enrichment = db.player_enrichment(&player.player_id, player.team_id.as_deref())?;
        player.portrait_data_url = enrichment.portrait_data_url;
        player.team_id = player.team_id.or(enrichment.team_id);
        players.push(player);
    }
    Ok(WatchlistResponse {
        players,
        alerts: db.watch_alerts(&league_id)?,
    })
}

/// Derives alerts from the difference between two observations. The first
/// observation is only the baseline and never produces an alert.
fn evaluate(
    previous: &WatchState,
    current: &Observation,
    now: i64,
) -> (WatchState, Vec<WatchAlertDraft>) {
    let status_codes = current.status_codes.as_ref().map(|codes| {
        codes
            .iter()
            .map(i64::to_string)
            .collect::<Vec<_>>()
            .join(",")
    });
    let expires_soon = current
        .listing_expires_at
        .is_some_and(|expires| expires - now <= EXPIRY_ALERT_SECONDS);
    let new_listing = current.listed
        && (!previous.listed
            || matches!(
                (previous.listing_expires_at, current.listing_expires_at),
                (Some(old), Some(new)) if (new - old).abs() > SAME_LISTING_TOLERANCE_SECONDS
            ));
    let mut next = WatchState {
        observed: true,
        status_codes: status_codes
            .clone()
            .or_else(|| previous.status_codes.clone()),
        market_value: current.market_value.or(previous.market_value),
        listed: current.listed,
        listing_expires_at: current.listing_expires_at,
        expiry_alerted: current.listed && !new_listing && previous.expiry_alerted,
    };
    if !previous.observed {
        next.expiry_alerted = current.listed && expires_soon;
        return (next, Vec::new());
    }

    let mut alerts = Vec::new();
    if new_listing {
        alerts.push(WatchAlertDraft {
            kind: "LISTED",
            message: "Steht jetzt auf dem Transfermarkt.".into(),
        });
    }
    if current.listed && expires_soon && !next.expiry_alerted {
        next.expiry_alerted = true;
        let minutes = current
            .listing_expires_at
            .map_or(0, |expires| ((expires - now).max(0) + 59) / 60);
        alerts.push(WatchAlertDraft {
            kind: "EXPIRING",
            message: format!("Angebot läuft in {minutes} Min. ab."),
        });
    }
    if let (Some(old), Some(new)) = (previous.status_codes.as_deref(), status_codes.as_deref()) {
        if old != new {
            let labels = STATUS_LABELS
                .iter()
                .filter(|(code, _)| {
                    current
                        .status_codes
                        .as_ref()
                        .is_some_and(|codes| codes.contains(code))
                })
                .map(|(_, label)| *label)
                .collect::<Vec<_>>();
            alerts.push(WatchAlertDraft {
                kind: "STATUS",
                message: if new.is_empty() {
                    "Wieder ohne Einschränkung.".into()
                } else if labels.is_empty() {
                    "Der Status hat sich geändert.".into()
                } else {
                    format!("Neuer Status: {}.", labels.join(", "))
                },
            });
        }
    }
    if let (Some(old), Some(new)) = (previous.market_value, current.market_value) {
        let change = new - old;
        let percent = if old > 0 {
            change as f64 / old as f64 * 100.0
        } else {
            0.0
        };
        if change.abs() >= MIN_VALUE_JUMP
            && (percent.abs() >= VALUE_JUMP_PERCENT || change.abs() >= LARGE_VALUE_JUMP)
        {
            let sign = if change > 0 { "+" } else { "−" };
            alerts.push(WatchAlertDraft {
                kind: "VALUE",
                message: format!(
                    "Marktwert {sign}{} € ({sign}{} %) seit der letzten Prüfung.",
                    group_thousands(change.abs()),
                    format!("{:.1}", percent.abs()).replace('.', ",")
                ),
            });
        }
    }
    (next, alerts)
}

/// Kickbase sends either a list of codes or one combined bit mask.
fn active_status_codes(status: i64, status_list: &[i64]) -> Vec<i64> {
    let mut codes = status_list
        .iter()
        .copied()
        .filter(|code| *code > 0)
        .collect::<Vec<_>>();
    if codes.is_empty() && status > 0 {
        codes = STATUS_LABELS
            .iter()
            .map(|(code, _)| *code)
            .filter(|code| status & code == *code)
            .collect();
    }
    codes.sort_unstable();
    codes.dedup();
    codes
}

fn group_thousands(value: i64) -> String {
    let digits = value.to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push('.');
        }
        grouped.push(digit);
    }
    grouped
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;

    fn observation(expires_in: Option<i64>) -> Observation {
        Observation {
            status_codes: Some(Vec::new()),
            market_value: Some(5_000_000),
            listed: expires_in.is_some(),
            listing_expires_at: expires_in.map(|seconds| NOW + seconds),
        }
    }

    fn baseline(current: &Observation) -> WatchState {
        let (state, alerts) = evaluate(&WatchState::default(), current, NOW);
        assert!(
            alerts.is_empty(),
            "the first observation is only a baseline"
        );
        state
    }

    fn kinds(alerts: &[WatchAlertDraft]) -> Vec<&'static str> {
        alerts.iter().map(|alert| alert.kind).collect()
    }

    #[test]
    fn reports_listing_and_expiry_once() {
        let state = baseline(&observation(None));
        let (state, alerts) = evaluate(&state, &observation(Some(7_200)), NOW);
        assert_eq!(kinds(&alerts), ["LISTED"]);
        let (state, alerts) = evaluate(&state, &observation(Some(7_200)), NOW + 5_400);
        assert_eq!(kinds(&alerts), ["EXPIRING"]);
        assert_eq!(alerts[0].message, "Angebot läuft in 30 Min. ab.");
        let (state, alerts) = evaluate(&state, &observation(Some(7_210)), NOW + 5_700);
        assert!(alerts.is_empty());
        let (_, alerts) = evaluate(&state, &observation(Some(90_000)), NOW + 8_000);
        assert_eq!(
            kinds(&alerts),
            ["LISTED"],
            "a later expiry is a new listing"
        );
    }

    #[test]
    fn reports_status_changes_with_labels() {
        let state = baseline(&observation(None));
        let mut current = observation(None);
        current.status_codes = Some(vec![1]);
        let (state, alerts) = evaluate(&state, &current, NOW);
        assert_eq!(alerts[0].message, "Neuer Status: Verletzt.");

        current.status_codes = None;
        let (state, alerts) = evaluate(&state, &current, NOW);
        assert!(alerts.is_empty(), "a missing status is not a recovery");

        let (_, alerts) = evaluate(&state, &observation(None), NOW);
        assert_eq!(alerts[0].message, "Wieder ohne Einschränkung.");
    }

    #[test]
    fn reports_only_relevant_value_changes() {
        let state = baseline(&observation(None));
        let change = |value| {
            let mut current = observation(None);
            current.market_value = Some(value);
            evaluate(&state, &current, NOW).1
        };
        assert!(change(5_390_000).is_empty());
        assert_eq!(
            change(5_400_000)[0].message,
            "Marktwert +400.000 € (+8,0 %) seit der letzten Prüfung."
        );
        assert_eq!(
            change(4_500_000)[0].message,
            "Marktwert −500.000 € (−10,0 %) seit der letzten Prüfung."
        );
    }

    #[test]
    fn decodes_status_lists_and_masks() {
        assert_eq!(active_status_codes(0, &[0]), Vec::<i64>::new());
        assert_eq!(active_status_codes(5, &[]), [1, 4]);
        assert_eq!(active_status_codes(1, &[8, 2, 8]), [2, 8]);
    }
}
