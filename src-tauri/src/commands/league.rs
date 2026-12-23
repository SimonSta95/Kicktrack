use tauri::State;

use crate::{
    db::{file_data_url, KickTrackDatabase, PlayerReference},
    kickbase::{
        error::CommandError,
        league::{
            mark_own_manager, merge_manager_dashboard, parse_league_managers,
            LeagueOverviewResponse,
        },
        squad::{parse_squad, SquadResponse},
        validation::api_id,
    },
    portraits::sync_portraits_for_player_ids,
    state::AppState,
};

#[tauri::command]
pub async fn league_overview(
    league_id: String,
    state: State<'_, AppState>,
) -> Result<LeagueOverviewResponse, CommandError> {
    let league_id = api_id(&league_id, "Liga-ID")?;
    let token = state.active_token().await?;

    let managers_payload = state
        .kickbase
        .get_json(
            &token,
            &format!("/v4/leagues/{league_id}/settings/managers"),
        )
        .await?;

    let ranking_payload = match state
        .kickbase
        .get_json(&token, &format!("/v4/leagues/{league_id}/ranking"))
        .await
    {
        Ok(payload) => payload,
        Err(error) => {
            #[cfg(debug_assertions)]
            crate::kt_debug!(
                "[KickTrack][DEBUG][league:ranking] optional ranking fetch failed: {:?}",
                error
            );
            serde_json::Value::Null
        }
    };

    #[cfg(debug_assertions)]
    crate::kt_debug!(
        "[KickTrack][DEBUG][league] manager_settings_loaded=true ranking_loaded={}",
        !ranking_payload.is_null()
    );

    let mut live = parse_league_managers(&managers_payload, &ranking_payload);

    // settings/managers and ranking are compact resources and can lag or omit
    // values. Resolve each manager dashboard before touching the DB so stored
    // snapshots are fallback-only, never the source of apparently "fresh" data.
    let mut tasks = tokio::task::JoinSet::new();
    for (index, manager) in live.iter().enumerate() {
        let Ok(manager_id) = api_id(&manager.id, "Manager-ID") else {
            continue;
        };
        let client = state.kickbase.clone();
        let token = token.clone();
        let limit = state.player_request_limit.clone();
        let path = format!("/v4/leagues/{league_id}/managers/{manager_id}/dashboard");
        tasks.spawn(async move {
            let _permit = limit.acquire_owned().await.ok()?;
            let payload = client.get_json(&token, &path).await.ok()?;
            Some((index, payload))
        });
    }
    while let Some(result) = tasks.join_next().await {
        // A missing dashboard is filled from the stored snapshot below.
        if let Ok(Some((index, payload))) = result {
            merge_manager_dashboard(&mut live[index], &payload);
        }
    }

    #[cfg(debug_assertions)]
    crate::kt_debug!(
        "[KickTrack][DEBUG][league:resolved] managers={}",
        live.len()
    );

    let own_user = state.own_user(&token).await;
    let mut db = KickTrackDatabase::open_default()?;
    let stored = db.league_managers(&league_id)?;
    mark_own_manager(
        &mut live,
        own_user.as_ref(),
        db.self_manager_id(&league_id)?.as_deref(),
    );

    // The API is context-dependent and may omit some metrics. Preserve live
    // values, but fill missing fields from the latest stored snapshot.
    for manager in &mut live {
        if let Some(previous) = stored.iter().find(|candidate| candidate.id == manager.id) {
            if manager.name.starts_with("Manager ") {
                manager.name = previous.name.clone();
            }
            manager.profile_image_path = manager
                .profile_image_path
                .clone()
                .or_else(|| previous.profile_image_path.clone());
            manager.team_value = manager.team_value.or(previous.team_value);
            manager.profit = manager.profit.or(previous.profit);
            manager.points = manager.points.or(previous.points);
            manager.average_points = manager.average_points.or(previous.average_points);
            manager.matchday_wins = manager.matchday_wins.or(previous.matchday_wins);
            manager.place = manager.place.or(previous.place);
        }
    }

    if live.is_empty() {
        live = stored;
    } else {
        db.upsert_league_managers(&league_id, &live)?;
    }

    live.sort_by(|a, b| {
        a.place
            .unwrap_or(i64::MAX)
            .cmp(&b.place.unwrap_or(i64::MAX))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    Ok(LeagueOverviewResponse { managers: live })
}

#[tauri::command]
pub async fn manager_squad(
    league_id: String,
    manager_id: String,
    state: State<'_, AppState>,
) -> Result<SquadResponse, CommandError> {
    let league_id = api_id(&league_id, "Liga-ID")?;
    let manager_id = api_id(&manager_id, "Manager-ID")?;
    let token = state.active_token().await?;
    let payload = state
        .kickbase
        .get_json(
            &token,
            &format!("/v4/leagues/{league_id}/managers/{manager_id}/squad"),
        )
        .await?;

    let mut squad = parse_squad(&payload)?;

    // Manager squads can be the first place where a newly transferred player
    // appears. Persist these live references as well, then resolve only missing
    // portraits so the league view is not tied to the historical DB snapshot.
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

    match sync_portraits_for_player_ids(&league_id, &portrait_ids, &state).await {
        Ok(summary) =>
        {
            #[cfg(debug_assertions)]
            if summary.requested > 0 {
                crate::kt_debug!(
                    "[KickTrack][DEBUG][portrait:auto] source=manager-squad manager={} requested={} cached={} review={} failed={}",
                    manager_id, summary.requested, summary.cached, summary.review, summary.failed
                );
            }
        }
        Err(error) => {
            #[cfg(debug_assertions)]
            crate::kt_debug!(
                "[KickTrack][DEBUG][portrait:auto] source=manager-squad manager={} failed={:?}",
                manager_id,
                error
            );
        }
    }

    let db = KickTrackDatabase::open_default()?;

    // Manager squads use the same canonical player/asset enrichment as the
    // own squad. Existing legacy data remains read-only source material here.
    for player in &mut squad.players {
        let enrichment = db.player_enrichment(&player.id, player.team_id.as_deref())?;
        player.club_name = enrichment.club_name;
        player.portrait_data_url = enrichment.portrait_data_url;
        player.team_logo_data_url = enrichment
            .team_logo_local_path
            .as_deref()
            .and_then(file_data_url);
    }

    Ok(squad)
}
