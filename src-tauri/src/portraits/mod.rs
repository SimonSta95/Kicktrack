//! Player portraits: Kickbase has none, so they come from FotMob and are kept in
//! the local cache.

use serde::Serialize;
use serde_json::Value;
use tauri::State;

use crate::{
    db::{KickTrackDatabase, PlayerReference, PortraitPlayer, PortraitReviewItem},
    kickbase::{
        error::CommandError,
        json::{integer_value, list_items, string_value},
        validation::api_id,
    },
    state::AppState,
};

mod fotmob;

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortraitSyncSummary {
    pub requested: usize,
    pub cached: usize,
    pub review: usize,
    pub failed: usize,
    pub skipped: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortraitManagerState {
    pub cached: i64,
    pub review: i64,
    pub failed: i64,
    pub rejected: i64,
    pub missing: i64,
    pub review_items: Vec<PortraitReviewItem>,
}

#[tauri::command]
pub fn portrait_manager_state() -> Result<PortraitManagerState, CommandError> {
    let db = KickTrackDatabase::open_default()?;
    let repaired = db.revalidate_portrait_cache()?;
    #[cfg(debug_assertions)]
    if repaired > 0 {
        crate::kt_debug!(
            "[KickTrack][DEBUG][portrait] {} fehlende Cache-Dateien zurück auf MISSING gesetzt",
            repaired
        );
    }
    let review_items = db.portrait_review_items()?;
    let counts = db.portrait_state_counts()?;
    Ok(PortraitManagerState {
        cached: *counts.get("CACHED").unwrap_or(&0),
        review: *counts.get("NEEDS_REVIEW").unwrap_or(&0),
        failed: *counts.get("FAILED").unwrap_or(&0),
        rejected: *counts.get("REJECTED").unwrap_or(&0),
        missing: *counts.get("MISSING").unwrap_or(&0),
        review_items,
    })
}

#[tauri::command]
pub async fn sync_missing_portraits(
    league_id: String,
    limit: Option<usize>,
    retry_failed: Option<bool>,
    state: State<'_, AppState>,
) -> Result<PortraitSyncSummary, CommandError> {
    let league_id = api_id(&league_id, "Liga-ID")?;
    let token = state.active_token().await?;
    {
        let db = KickTrackDatabase::open_default()?;
        db.revalidate_portrait_cache()?;
    }

    // Never keep rusqlite across an await. Fetch first, then open the DB only for
    // the short synchronous write. This keeps Tauri command futures Send.
    if let Ok(catalog) = state
        .kickbase
        .get_json(&token, "/v4/competitions/1/players?position=0&sorting=1")
        .await
    {
        let mut db = KickTrackDatabase::open_default()?;
        seed_player_catalog(&mut db, &catalog)?;
    }

    let candidates = {
        let db = KickTrackDatabase::open_default()?;
        db.portrait_candidates(
            limit.unwrap_or(1000).clamp(1, 1000),
            retry_failed.unwrap_or(false),
        )?
    };
    sync_all(&league_id, &token, candidates, &state).await
}

/// Incrementally resolve portraits for players that were just seen in a live
/// Kickbase resource. Existing cached/rejected/review mappings are untouched;
/// FAILED mappings are not retried automatically on every page load.
pub async fn sync_portraits_for_player_ids(
    league_id: &str,
    player_ids: &[String],
    state: &State<'_, AppState>,
) -> Result<PortraitSyncSummary, CommandError> {
    if player_ids.is_empty() {
        return Ok(PortraitSyncSummary::default());
    }
    let league_id = api_id(league_id, "Liga-ID")?;
    let candidates =
        KickTrackDatabase::open_default()?.portrait_candidates_for_ids(player_ids, false)?;
    if candidates.is_empty() {
        return Ok(PortraitSyncSummary::default());
    }
    let token = state.active_token().await?;
    sync_all(&league_id, &token, candidates, state).await
}

async fn sync_all(
    league_id: &str,
    token: &str,
    players: Vec<PortraitPlayer>,
    state: &State<'_, AppState>,
) -> Result<PortraitSyncSummary, CommandError> {
    let client = fotmob::client()?;
    let mut summary = PortraitSyncSummary {
        requested: players.len(),
        ..Default::default()
    };
    for mut player in players {
        if is_cached(&player) {
            summary.skipped += 1;
            continue;
        }
        if fotmob::needs_full_name(&player) {
            let player_id = api_id(&player.player_id, "Spieler-ID")?;
            let path = format!("/v4/competitions/1/players/{player_id}?leagueId={league_id}");
            if let Ok(payload) = state.kickbase.get_json(token, &path).await {
                player.full_name = extract_full_name(&payload).or(player.full_name);
            }
        }

        let result = match fotmob::resolve(&client, player.clone()).await {
            Ok(result) => result,
            Err(reason) => PortraitPlayer {
                portrait_state: "FAILED".into(),
                portrait_path: None,
                portrait_reason: Some(reason.chars().take(240).collect()),
                ..player
            },
        };

        #[cfg(debug_assertions)]
        crate::kt_debug!(
            "[KickTrack][DEBUG][portrait] player={} state={} confidence={:?} reason={:?}",
            result.player_id,
            result.portrait_state,
            result.portrait_confidence,
            result.portrait_reason
        );

        KickTrackDatabase::open_default()?.save_portrait_mapping(&result)?;
        match result.portrait_state.as_str() {
            "CACHED" => summary.cached += 1,
            "NEEDS_REVIEW" => summary.review += 1,
            "FAILED" => summary.failed += 1,
            _ => summary.skipped += 1,
        }
    }
    Ok(summary)
}

fn is_cached(player: &PortraitPlayer) -> bool {
    player.portrait_state == "CACHED"
        && player
            .portrait_path
            .as_deref()
            .is_some_and(|path| std::path::Path::new(path).exists())
}

#[tauri::command]
pub async fn accept_portrait_candidate(player_id: String) -> Result<bool, CommandError> {
    let player_id = api_id(&player_id, "Spieler-ID")?;
    let player = {
        let db = KickTrackDatabase::open_default()?;
        let mut player = db
            .portrait_candidates(1000, true)?
            .into_iter()
            .find(|row| row.player_id == player_id);

        if player.is_none() {
            player = db
                .portrait_review_items()?
                .into_iter()
                .find(|row| row.player_id == player_id)
                .map(|row| PortraitPlayer {
                    player_id: row.player_id,
                    display_name: row.player_name.clone(),
                    full_name: Some(row.player_name),
                    club_name: row.club_name,
                    fotmob_id: row.fotmob_id,
                    portrait_url: row.portrait_url,
                    portrait_path: None,
                    portrait_state: "NEEDS_REVIEW".into(),
                    portrait_confidence: row.confidence,
                    portrait_reason: row.reason,
                    candidate_name: row.candidate_name,
                    candidate_team: row.candidate_team,
                    candidate_position: row.candidate_position,
                    candidate_shirt_number: row.candidate_shirt_number,
                });
        }

        player
            .ok_or_else(|| CommandError::http(404, "Der Portrait-Prüffall wurde nicht gefunden."))?
    };

    let fotmob_id = player.fotmob_id.clone().ok_or_else(|| {
        CommandError::http(400, "Für diesen Prüffall ist keine FotMob-ID gespeichert.")
    })?;
    let client = fotmob::client()?;
    let result = fotmob::download(&client, player, &fotmob_id)
        .await
        .map_err(CommandError::internal)?;

    {
        let db = KickTrackDatabase::open_default()?;
        db.save_portrait_mapping(&result)?;
    }

    Ok(result.portrait_state == "CACHED")
}

#[tauri::command]
pub fn reject_portrait_candidate(player_id: String) -> Result<bool, CommandError> {
    let player_id = api_id(&player_id, "Spieler-ID")?;
    let db = KickTrackDatabase::open_default()?;
    db.reject_portrait(&player_id)?;
    Ok(true)
}

fn extract_full_name(payload: &Value) -> Option<String> {
    for key in ["fullName", "full_name", "fnm", "pn", "n"] {
        if let Some(value) = payload
            .get(key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| value.split_whitespace().count() >= 2)
        {
            return Some(value.to_string());
        }
    }
    if let (Some(first), Some(last)) = (
        payload.get("fn").and_then(Value::as_str),
        payload.get("ln").and_then(Value::as_str),
    ) {
        let combined = format!("{} {}", first.trim(), last.trim())
            .trim()
            .to_string();
        if !combined.is_empty() {
            return Some(combined);
        }
    }
    None
}

fn seed_player_catalog(db: &mut KickTrackDatabase, payload: &Value) -> Result<(), CommandError> {
    let items = list_items(payload);
    let mut references = Vec::with_capacity(items.len());
    for item in items {
        let id = string_value(item, &["i", "pi", "id"]);
        let display_name = string_value(item, &["n", "pn", "name"]);
        let (Some(id), Some(display_name)) = (id, display_name) else {
            continue;
        };
        let first = string_value(item, &["fn"]);
        let last = string_value(item, &["ln"]);
        let full_name = match (first, last) {
            (Some(first), Some(last)) => Some(format!("{first} {last}")),
            (Some(first), None) if !display_name.starts_with(&first) => {
                Some(format!("{first} {display_name}"))
            }
            _ => None,
        };
        let team_id = string_value(item, &["tid"]);
        let position = integer_value(item, &["pos"]).map(|pos| match pos {
            1 => "TW",
            2 => "ABW",
            3 => "MF",
            4 => "ST",
            _ => "UNKNOWN",
        });
        references.push(PlayerReference {
            player_id: id,
            display_name,
            full_name,
            team_id,
            position,
        });
    }
    db.upsert_player_references(&references)
}
