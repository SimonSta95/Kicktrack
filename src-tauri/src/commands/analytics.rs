use std::collections::HashMap;

use serde::Serialize;
use serde_json::Value;
use tauri::State;

use crate::{
    db::KickTrackDatabase,
    kickbase::{
        error::CommandError,
        json::{integer_value, list_items, string_value},
        league::{mark_own_manager, parse_league_managers, LeagueManager},
        market::{parse_market, MarketEntry},
        squad::{parse_squad, PlayerPosition, SquadResponse},
        validation::api_id,
    },
    state::AppState,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FairValueDatasetPlayer {
    pub player_id: String,
    pub name: String,
    pub first_name: Option<String>,
    pub position: i64,
    pub market_value: i64,
    pub average_points: f64,
    pub total_points: i64,
    pub status: i64,
    pub owner_id: Option<String>,
    pub owner_name: Option<String>,
    pub owner_is_self: bool,
    pub on_market: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FairValueDatasetResponse {
    pub players: Vec<FairValueDatasetPlayer>,
    pub manager_count: usize,
    pub loaded_manager_count: usize,
    pub unavailable_manager_count: usize,
}

#[tauri::command]
pub async fn fair_value_dataset(
    league_id: String,
    state: State<'_, AppState>,
) -> Result<FairValueDatasetResponse, CommandError> {
    let league_id = api_id(&league_id, "Liga-ID")?;
    let token = state.active_token().await?;
    let managers_payload = state
        .kickbase
        .get_json(
            &token,
            &format!("/v4/leagues/{league_id}/settings/managers"),
        )
        .await?;
    let market_payload = state
        .kickbase
        .get_json(&token, &format!("/v4/leagues/{league_id}/market"))
        .await?;
    let mut managers = parse_league_managers(&managers_payload, &Value::Null);
    let own_user = state.own_user(&token).await;
    let stored_own_id = KickTrackDatabase::open_default()?.self_manager_id(&league_id)?;
    mark_own_manager(&mut managers, own_user.as_ref(), stored_own_id.as_deref());
    let manager_count = managers.len();
    let manager_meta = managers
        .iter()
        .map(|manager| (manager.id.clone(), (manager.name.clone(), manager.is_self)))
        .collect::<HashMap<_, _>>();

    let mut by_id = HashMap::<String, FairValueDatasetPlayer>::new();
    let mut loaded_manager_count = 0usize;
    for (manager_id, squad) in load_manager_squads(&state, &token, &league_id, &managers).await {
        loaded_manager_count += 1;
        let (owner_name, owner_is_self) = manager_meta
            .get(&manager_id)
            .cloned()
            .unwrap_or_else(|| (format!("Manager {manager_id}"), false));
        for player in squad.players {
            let Some(position) = position_code(&player.position) else {
                continue;
            };
            let (Some(market_value), Some(average_points), Some(total_points)) = (
                player.market_value,
                player.average_points,
                player.points_total,
            ) else {
                continue;
            };
            if market_value <= 0
                || average_points <= 0.0
                || !average_points.is_finite()
                || total_points <= 0
            {
                continue;
            }
            by_id.insert(
                player.id.clone(),
                FairValueDatasetPlayer {
                    player_id: player.id,
                    name: player.name,
                    first_name: player.first_name,
                    position,
                    market_value,
                    average_points,
                    total_points,
                    status: player.status.unwrap_or(0),
                    owner_id: Some(manager_id.clone()),
                    owner_name: Some(owner_name.clone()),
                    owner_is_self,
                    on_market: false,
                },
            );
        }
    }

    let market = parse_market(&market_payload)?;
    for entry in market.entries {
        let Some(position) = position_code(&entry.position) else {
            continue;
        };
        let (Some(market_value), Some(average_points), Some(total_points)) =
            (entry.market_value, entry.average_points, entry.points_total)
        else {
            continue;
        };
        if market_value <= 0
            || average_points <= 0.0
            || !average_points.is_finite()
            || total_points <= 0
        {
            continue;
        }
        if let Some(player) = by_id.get_mut(&entry.player_id) {
            player.on_market = true;
            player.market_value = market_value;
            player.average_points = average_points;
            player.total_points = total_points;
            player.status = entry.status.unwrap_or(player.status);
        } else {
            let seller_id = entry.seller_id;
            let (owner_name, owner_is_self) = seller_id
                .as_ref()
                .and_then(|id| manager_meta.get(id))
                .cloned()
                .map(|(name, is_self)| (Some(name), is_self))
                .unwrap_or((entry.seller_name, false));
            by_id.insert(
                entry.player_id.clone(),
                FairValueDatasetPlayer {
                    player_id: entry.player_id,
                    name: entry.name,
                    first_name: entry.first_name,
                    position,
                    market_value,
                    average_points,
                    total_points,
                    status: entry.status.unwrap_or(0),
                    owner_id: seller_id,
                    owner_name,
                    owner_is_self,
                    on_market: true,
                },
            );
        }
    }

    let mut players = by_id.into_values().collect::<Vec<_>>();
    players.sort_by(|a, b| {
        a.position
            .cmp(&b.position)
            .then_with(|| b.average_points.total_cmp(&a.average_points))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    let unavailable_manager_count = manager_count.saturating_sub(loaded_manager_count);

    #[cfg(debug_assertions)]
    crate::kt_debug!(
        "[KickTrack][DEBUG][fair-value] players={} managers_loaded={}/{}",
        players.len(),
        loaded_manager_count,
        manager_count
    );

    Ok(FairValueDatasetResponse {
        players,
        manager_count,
        loaded_manager_count,
        unavailable_manager_count,
    })
}

/// Squads of all managers. A manager whose squad fails to load is left out.
async fn load_manager_squads(
    state: &AppState,
    token: &str,
    league_id: &str,
    managers: &[LeagueManager],
) -> Vec<(String, SquadResponse)> {
    let mut tasks = tokio::task::JoinSet::new();
    for manager in managers {
        let Ok(manager_id) = api_id(&manager.id, "Manager-ID") else {
            continue;
        };
        let client = state.kickbase.clone();
        let token = token.to_owned();
        let limit = state.player_request_limit.clone();
        let path = format!("/v4/leagues/{league_id}/managers/{manager_id}/squad");
        tasks.spawn(async move {
            let _permit = limit.acquire_owned().await.ok()?;
            let payload = client.get_json(&token, &path).await.ok()?;
            Some((manager_id, parse_squad(&payload).ok()?))
        });
    }
    let mut squads = Vec::new();
    while let Some(result) = tasks.join_next().await {
        if let Ok(Some(squad)) = result {
            squads.push(squad);
        }
    }
    squads
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyMover {
    pub player_id: String,
    pub name: String,
    pub team_id: Option<String>,
    pub market_value: i64,
    pub change: i64,
    pub owner_name: Option<String>,
    pub owner_is_self: bool,
    pub on_market: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyMoversResponse {
    /// Every known player whose market value moved, largest gain first.
    pub players: Vec<DailyMover>,
    pub manager_count: usize,
    pub loaded_manager_count: usize,
}

/// Market value steps of the last refresh for all squads and the market.
#[tauri::command]
pub async fn daily_movers(
    league_id: String,
    state: State<'_, AppState>,
) -> Result<DailyMoversResponse, CommandError> {
    let league_id = api_id(&league_id, "Liga-ID")?;
    let token = state.active_token().await?;
    let managers_payload = state
        .kickbase
        .get_json(
            &token,
            &format!("/v4/leagues/{league_id}/settings/managers"),
        )
        .await?;
    let market_payload = state
        .kickbase
        .get_json(&token, &format!("/v4/leagues/{league_id}/market"))
        .await?;
    let market = parse_market(&market_payload)?.entries;
    let mut managers = parse_league_managers(&managers_payload, &Value::Null);
    let own_user = state.own_user(&token).await;
    let stored_own_id = KickTrackDatabase::open_default()?.self_manager_id(&league_id)?;
    mark_own_manager(&mut managers, own_user.as_ref(), stored_own_id.as_deref());

    let squads = load_manager_squads(&state, &token, &league_id, &managers).await;
    Ok(DailyMoversResponse {
        manager_count: managers.len(),
        loaded_manager_count: squads.len(),
        players: collect_daily_movers(&managers, squads, market),
    })
}

fn collect_daily_movers(
    managers: &[LeagueManager],
    squads: Vec<(String, SquadResponse)>,
    market: Vec<MarketEntry>,
) -> Vec<DailyMover> {
    let mut by_id = HashMap::<String, DailyMover>::new();
    for (manager_id, squad) in squads {
        let owner = managers.iter().find(|manager| manager.id == manager_id);
        for player in squad.players {
            let (Some(market_value), Some(change)) =
                (player.market_value, player.market_value_change_24h)
            else {
                continue;
            };
            by_id.insert(
                player.id.clone(),
                DailyMover {
                    player_id: player.id,
                    name: player.name,
                    team_id: player.team_id,
                    market_value,
                    change,
                    owner_name: owner.map(|manager| manager.name.clone()),
                    owner_is_self: owner.is_some_and(|manager| manager.is_self),
                    on_market: false,
                },
            );
        }
    }
    for entry in market {
        if let Some(player) = by_id.get_mut(&entry.player_id) {
            player.on_market = true;
            continue;
        }
        let (Some(market_value), Some(change)) =
            (entry.market_value, entry.market_value_change_24h)
        else {
            continue;
        };
        by_id.insert(
            entry.player_id.clone(),
            DailyMover {
                player_id: entry.player_id,
                name: entry.name,
                team_id: entry.team_id,
                market_value,
                change,
                owner_name: entry.seller_name,
                owner_is_self: false,
                on_market: true,
            },
        );
    }

    let mut players: Vec<_> = by_id
        .into_values()
        .filter(|player| player.market_value > 0 && player.change != 0)
        .collect();
    players.sort_by(|a, b| b.change.cmp(&a.change).then_with(|| a.name.cmp(&b.name)));
    players
}

fn position_code(position: &PlayerPosition) -> Option<i64> {
    match position {
        PlayerPosition::Goalkeeper => Some(1),
        PlayerPosition::Defender => Some(2),
        PlayerPosition::Midfielder => Some(3),
        PlayerPosition::Forward => Some(4),
        PlayerPosition::Unknown => None,
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FixtureOutlookItem {
    pub day_number: i64,
    pub match_id: String,
    pub team_id: String,
    pub opponent_id: String,
    pub opponent_name: String,
    pub is_home: bool,
    pub kickoff: Option<String>,
    pub opponent_attack_index: f64,
    pub opponent_defense_index: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FixtureOutlookResponse {
    pub fixtures_by_team: HashMap<String, Vec<FixtureOutlookItem>>,
    pub completed_matches: usize,
    pub data_quality: String,
}

#[derive(Default, Debug, Clone)]
struct TeamStats {
    games: i64,
    goals_for: i64,
    goals_against: i64,
}

#[derive(Debug, Clone)]
struct RawFixture {
    day: i64,
    match_id: String,
    home_id: String,
    away_id: String,
    home_name: String,
    away_name: String,
    kickoff: Option<String>,
    status: Option<i64>,
    home_goals: Option<i64>,
    away_goals: Option<i64>,
}

#[tauri::command]
pub async fn fixture_outlook(
    state: State<'_, AppState>,
) -> Result<FixtureOutlookResponse, CommandError> {
    let token = state.active_token().await?;
    let payload = state
        .kickbase
        .get_json(&token, "/v4/competitions/1/matchdays")
        .await?;
    let fixtures = parse_all_fixtures(&payload);

    let mut stats: HashMap<String, TeamStats> = HashMap::new();
    let mut completed_matches = 0usize;
    for fixture in &fixtures {
        let Some(home_goals) = fixture.home_goals else {
            continue;
        };
        let Some(away_goals) = fixture.away_goals else {
            continue;
        };
        if fixture.status != Some(2) {
            continue;
        }
        completed_matches += 1;
        let home = stats.entry(fixture.home_id.clone()).or_default();
        home.games += 1;
        home.goals_for += home_goals;
        home.goals_against += away_goals;
        let away = stats.entry(fixture.away_id.clone()).or_default();
        away.games += 1;
        away.goals_for += away_goals;
        away.goals_against += home_goals;
    }

    let total_goals: i64 = stats.values().map(|s| s.goals_for).sum();
    let total_games: i64 = stats.values().map(|s| s.games).sum();
    let league_goal_rate = if total_games > 0 {
        total_goals as f64 / total_games as f64
    } else {
        1.5
    };
    let prior_games = 3.0; // early-season shrinkage keeps one wild result from dominating.

    let mut strengths: HashMap<String, (f64, f64)> = HashMap::new();
    let mut all_team_ids = Vec::<String>::new();
    for fixture in &fixtures {
        if !all_team_ids.contains(&fixture.home_id) {
            all_team_ids.push(fixture.home_id.clone());
        }
        if !all_team_ids.contains(&fixture.away_id) {
            all_team_ids.push(fixture.away_id.clone());
        }
    }
    for team_id in all_team_ids {
        let s = stats.get(&team_id).cloned().unwrap_or_default();
        let games = s.games as f64;
        let attack = (s.goals_for as f64 + prior_games * league_goal_rate)
            / (games + prior_games)
            / league_goal_rate.max(0.2);
        // >1 means the opponent concedes more than league average = easier to score against.
        let defense = (s.goals_against as f64 + prior_games * league_goal_rate)
            / (games + prior_games)
            / league_goal_rate.max(0.2);
        strengths.insert(team_id, (attack, defense));
    }

    let mut fixtures_by_team: HashMap<String, Vec<FixtureOutlookItem>> = HashMap::new();
    for fixture in fixtures.iter().filter(|f| f.status != Some(2)) {
        let (away_attack, away_defense) = strengths
            .get(&fixture.away_id)
            .copied()
            .unwrap_or((1.0, 1.0));
        fixtures_by_team
            .entry(fixture.home_id.clone())
            .or_default()
            .push(FixtureOutlookItem {
                day_number: fixture.day,
                match_id: fixture.match_id.clone(),
                team_id: fixture.home_id.clone(),
                opponent_id: fixture.away_id.clone(),
                opponent_name: fixture.away_name.clone(),
                is_home: true,
                kickoff: fixture.kickoff.clone(),
                opponent_attack_index: away_attack,
                opponent_defense_index: away_defense,
            });
        let (home_attack, home_defense) = strengths
            .get(&fixture.home_id)
            .copied()
            .unwrap_or((1.0, 1.0));
        fixtures_by_team
            .entry(fixture.away_id.clone())
            .or_default()
            .push(FixtureOutlookItem {
                day_number: fixture.day,
                match_id: fixture.match_id.clone(),
                team_id: fixture.away_id.clone(),
                opponent_id: fixture.home_id.clone(),
                opponent_name: fixture.home_name.clone(),
                is_home: false,
                kickoff: fixture.kickoff.clone(),
                opponent_attack_index: home_attack,
                opponent_defense_index: home_defense,
            });
    }
    for list in fixtures_by_team.values_mut() {
        list.sort_by_key(|item| item.day_number);
        // Clients show five matchdays. A few more keep postponed matches from
        // shortening that range.
        list.truncate(8);
    }

    let data_quality = if completed_matches >= 45 {
        "HIGH"
    } else if completed_matches >= 18 {
        "MEDIUM"
    } else {
        "LOW"
    }
    .to_string();
    Ok(FixtureOutlookResponse {
        fixtures_by_team,
        completed_matches,
        data_quality,
    })
}

fn parse_all_fixtures(payload: &Value) -> Vec<RawFixture> {
    let mut out = Vec::new();
    for day in list_items(payload) {
        let day_number = integer_value(day, &["day", "dn", "dayNumber"]).unwrap_or(0);
        let matches = day
            .get("it")
            .and_then(Value::as_array)
            .or_else(|| day.get("ms").and_then(Value::as_array))
            .or_else(|| day.get("matches").and_then(Value::as_array));
        let Some(matches) = matches else {
            continue;
        };
        for value in matches {
            let Some(home_id) = string_value(value, &["t1", "t1i", "homeTeamId"]) else {
                continue;
            };
            let Some(away_id) = string_value(value, &["t2", "t2i", "awayTeamId"]) else {
                continue;
            };
            out.push(RawFixture {
                day: day_number,
                match_id: string_value(value, &["mi", "i", "id", "matchId"]).unwrap_or_default(),
                home_id,
                away_id,
                home_name: string_value(value, &["t1sy", "t1n", "homeTeamName"])
                    .unwrap_or_else(|| "Heimteam".into()),
                away_name: string_value(value, &["t2sy", "t2n", "awayTeamName"])
                    .unwrap_or_else(|| "Auswärtsteam".into()),
                kickoff: string_value(value, &["dt", "md", "date", "kickoff"]),
                status: integer_value(value, &["st", "status"]),
                home_goals: integer_value(value, &["t1g", "t1go", "hg", "homeGoals", "homeScore"]),
                away_goals: integer_value(value, &["t2g", "t2go", "ag", "awayGoals", "awayScore"]),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{collect_daily_movers, parse_all_fixtures};
    use crate::kickbase::{
        league::parse_league_managers, market::parse_market, squad::parse_squad,
    };
    use serde_json::json;

    #[test]
    fn parses_fixture_scores() {
        let rows = parse_all_fixtures(
            &json!({"it":[{"day":2,"it":[{"mi":"m","t1":"2","t2":"3","t1sy":"A","t2sy":"B","st":2,"t1g":2,"t2g":1}]}]}),
        );
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].home_goals, Some(2));
    }

    #[test]
    fn movers_combine_squads_and_market_without_duplicates() {
        let managers =
            parse_league_managers(&json!({"us": [{"i": "7", "unm": "Anna"}]}), &json!(null));
        let squad = parse_squad(&json!({"it": [
            {"pi": "1", "pn": "Auf", "mv": 5_000_000, "tfhmvt": 300_000},
            {"pi": "2", "pn": "Ab", "mv": 4_000_000, "tfhmvt": -200_000},
            {"pi": "3", "pn": "Gleich", "mv": 4_000_000, "tfhmvt": 0},
        ]}))
        .expect("squad");
        let market = parse_market(&json!({"it": [
            {"i": "1", "n": "Auf", "mv": 5_000_000, "tfhmvt": 300_000},
            {"i": "9", "n": "Frei", "mv": 1_000_000, "tfhmvt": 100_000},
        ]}))
        .expect("market");

        let movers = collect_daily_movers(&managers, vec![("7".into(), squad)], market.entries);
        let order: Vec<_> = movers
            .iter()
            .map(|player| player.player_id.as_str())
            .collect();
        assert_eq!(order, ["1", "9", "2"]);
        assert_eq!(movers[0].owner_name.as_deref(), Some("Anna"));
        assert!(movers[0].on_market);
        assert_eq!(movers[1].owner_name.as_deref(), Some("Kickbase"));
    }
}
