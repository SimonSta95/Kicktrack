use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

use crate::{
    clock::BerlinTime,
    kickbase::{error::CommandError, league::LeagueManager, squad::PlayerPosition},
};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

static MIGRATED: AtomicBool = AtomicBool::new(false);

const DB_FILE_NAME: &str = "kicktrack.db";
const APP_DIR_NAME: &str = "KickTrack";

mod migrations;
mod portraits;
mod predictions;
mod transfers;
mod watchlist;

pub use predictions::{ChangeHistory, PredictionKind};
pub use watchlist::{WatchAlert, WatchAlertDraft, WatchState};

#[derive(Debug, Clone)]
pub struct PlayerEnrichment {
    pub first_name: Option<String>,
    pub team_id: Option<String>,
    pub club_name: Option<String>,
    pub portrait_data_url: Option<String>,
    pub team_logo_remote_path: Option<String>,
    pub team_logo_local_path: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PortraitPlayer {
    pub player_id: String,
    pub display_name: String,
    pub full_name: Option<String>,
    pub club_name: Option<String>,
    pub fotmob_id: Option<String>,
    pub portrait_url: Option<String>,
    pub portrait_path: Option<String>,
    pub portrait_state: String,
    pub portrait_confidence: Option<i64>,
    pub portrait_reason: Option<String>,
    pub candidate_name: Option<String>,
    pub candidate_team: Option<String>,
    pub candidate_position: Option<String>,
    pub candidate_shirt_number: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortraitReviewItem {
    pub player_id: String,
    pub player_name: String,
    pub club_name: Option<String>,
    pub fotmob_id: Option<String>,
    pub portrait_url: Option<String>,
    pub confidence: Option<i64>,
    pub reason: Option<String>,
    pub candidate_name: Option<String>,
    pub candidate_team: Option<String>,
    pub candidate_position: Option<String>,
    pub candidate_shirt_number: Option<String>,
}

#[derive(Debug, Clone)]
pub struct TransferEventRow {
    pub league_id: String,
    pub manager_id: String,
    pub player_id: String,
    pub player_name: String,
    pub team_id: Option<String>,
    pub club_name: Option<String>,
    pub transfer_type: String,
    pub price: i64,
    pub transferred_at: String,
}

/// Live player data that keeps the local reference table current.
#[derive(Debug, Clone)]
pub struct PlayerReference {
    pub player_id: String,
    pub display_name: String,
    pub full_name: Option<String>,
    pub team_id: Option<String>,
    pub position: Option<&'static str>,
}

/// Locally stored master data of a player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredPlayer {
    pub display_name: String,
    pub team_id: Option<String>,
    /// Kickbase position code, 1 (goalkeeper) to 4 (forward).
    pub position: Option<i64>,
}

impl PlayerReference {
    pub fn from_live(
        player_id: &str,
        name: &str,
        first_name: Option<&str>,
        team_id: Option<&str>,
        position: &PlayerPosition,
    ) -> Self {
        let full_name = first_name.map(str::trim).map(|first| {
            let prefix = format!("{} ", first.to_lowercase());
            if first.is_empty() || name.to_lowercase().starts_with(&prefix) {
                name.to_owned()
            } else {
                format!("{first} {name}")
            }
        });
        Self {
            player_id: player_id.to_owned(),
            display_name: name.to_owned(),
            full_name,
            team_id: team_id.map(str::to_owned),
            position: Some(match position {
                PlayerPosition::Goalkeeper => "TW",
                PlayerPosition::Defender => "ABW",
                PlayerPosition::Midfielder => "MF",
                PlayerPosition::Forward => "ST",
                PlayerPosition::Unknown => "UNKNOWN",
            }),
        }
    }
}

pub struct KickTrackDatabase {
    conn: Connection,
    app_dir: PathBuf,
}

impl KickTrackDatabase {
    pub fn open_default() -> Result<Self, CommandError> {
        let base = dirs::data_dir().ok_or_else(|| {
            CommandError::internal("Der Windows AppData-Ordner konnte nicht ermittelt werden.")
        })?;
        let mut db = Self::open_in(base.join(APP_DIR_NAME))?;
        // The database is opened for almost every command. Checking the schema once
        // per app start is enough because only this process migrates it.
        if !MIGRATED.load(Ordering::Acquire) {
            db.back_up_before_migration()?;
            db.run_migrations()?;
            MIGRATED.store(true, Ordering::Release);
        }
        Ok(db)
    }

    fn open_in(app_dir: PathBuf) -> Result<Self, CommandError> {
        fs::create_dir_all(&app_dir).map_err(|_| {
            CommandError::internal("Der KickTrack-Datenordner konnte nicht geöffnet werden.")
        })?;

        let db_path = app_dir.join(DB_FILE_NAME);
        let conn = Connection::open(&db_path).map_err(|_| {
            CommandError::internal(
                "Die bestehende KickTrack-Datenbank konnte nicht geöffnet werden.",
            )
        })?;
        conn.pragma_update(None, "foreign_keys", "ON")
            .map_err(|_| CommandError::internal("SQLite konnte nicht initialisiert werden."))?;
        conn.busy_timeout(std::time::Duration::from_secs(5))
            .map_err(|_| CommandError::internal("SQLite konnte nicht initialisiert werden."))?;

        Ok(Self { conn, app_dir })
    }

    pub fn league_managers(&self, league_id: &str) -> Result<Vec<LeagueManager>, CommandError> {
        let mut stmt = self.conn.prepare(
            "SELECT m.id, m.name, m.profile_image_remote_path, m.is_self,\n                    s.team_value, s.profit, s.points, s.average_points, s.matchday_wins, s.place\n             FROM vnext_managers m\n             LEFT JOIN vnext_manager_snapshots s\n               ON s.league_id = m.league_id AND s.manager_id = m.id\n              AND s.snapshot_date = (\n                SELECT MAX(s2.snapshot_date) FROM vnext_manager_snapshots s2\n                WHERE s2.league_id = m.league_id AND s2.manager_id = m.id\n              )\n             WHERE m.league_id = ?1\n             ORDER BY COALESCE(s.place, 999999), lower(m.name)"
        ).map_err(|_| CommandError::internal("Liga-Manager konnten nicht aus der Datenbank gelesen werden."))?;

        let rows = stmt
            .query_map([league_id], |row| {
                Ok(LeagueManager {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    profile_image_path: row.get(2)?,
                    is_self: row.get::<_, i64>(3)? != 0,
                    team_value: row.get(4)?,
                    profit: row.get(5)?,
                    points: row.get(6)?,
                    current_matchday_points: None,
                    average_points: row.get(7)?,
                    matchday_wins: row.get(8)?,
                    place: row.get(9)?,
                })
            })
            .map_err(|_| {
                CommandError::internal(
                    "Liga-Manager konnten nicht aus der Datenbank gelesen werden.",
                )
            })?;

        rows.collect::<Result<Vec<_>, _>>().map_err(|_| {
            CommandError::internal("Liga-Manager konnten nicht aus der Datenbank gelesen werden.")
        })
    }

    pub fn upsert_league_managers(
        &mut self,
        league_id: &str,
        managers: &[LeagueManager],
    ) -> Result<(), CommandError> {
        let today = BerlinTime::now().today();
        let tx = self
            .conn
            .transaction()
            .map_err(|_| CommandError::internal("Liga-Daten konnten nicht gespeichert werden."))?;

        // Every caller resolves the signed-in manager first, so the batch is
        // authoritative and an older account must not keep its flag.
        if !managers.is_empty() {
            tx.execute(
                "UPDATE vnext_managers SET is_self = 0 WHERE league_id = ?1",
                [league_id],
            )
            .map_err(|_| {
                CommandError::internal("Liga-Manager konnten nicht gespeichert werden.")
            })?;
        }

        for manager in managers {
            tx.execute(
                "INSERT INTO vnext_managers (league_id, id, name, profile_image_remote_path, is_self, updated_at)\n                 VALUES (?1, ?2, ?3, ?4, ?5, datetime('now'))\n                 ON CONFLICT(league_id, id) DO UPDATE SET\n                   name = excluded.name,\n                   profile_image_remote_path = COALESCE(excluded.profile_image_remote_path, vnext_managers.profile_image_remote_path),\n                   is_self = excluded.is_self,\n                   updated_at = datetime('now')",
                params![league_id, manager.id, manager.name, manager.profile_image_path, if manager.is_self { 1 } else { 0 }],
            ).map_err(|_| CommandError::internal("Liga-Manager konnten nicht gespeichert werden."))?;

            tx.execute(
                "INSERT INTO vnext_manager_snapshots\n                   (league_id, manager_id, snapshot_date, team_value, profit, points, average_points, matchday_wins, place, recorded_at)\n                 VALUES (?1, ?2, ?9, ?3, ?4, ?5, ?6, ?7, ?8, datetime('now'))\n                 ON CONFLICT(league_id, manager_id, snapshot_date) DO UPDATE SET\n                   team_value = COALESCE(excluded.team_value, vnext_manager_snapshots.team_value),\n                   profit = COALESCE(excluded.profit, vnext_manager_snapshots.profit),\n                   points = COALESCE(excluded.points, vnext_manager_snapshots.points),\n                   average_points = COALESCE(excluded.average_points, vnext_manager_snapshots.average_points),\n                   matchday_wins = COALESCE(excluded.matchday_wins, vnext_manager_snapshots.matchday_wins),\n                   place = COALESCE(excluded.place, vnext_manager_snapshots.place),\n                   recorded_at = datetime('now')",
                params![league_id, manager.id, manager.team_value, manager.profit, manager.points, manager.average_points, manager.matchday_wins, manager.place, today],
            ).map_err(|_| CommandError::internal("Liga-Snapshots konnten nicht gespeichert werden."))?;
        }

        tx.commit()
            .map_err(|_| CommandError::internal("Liga-Daten konnten nicht gespeichert werden."))?;
        Ok(())
    }

    pub fn upsert_team_logos(
        &mut self,
        logos: &HashMap<String, String>,
    ) -> Result<(), CommandError> {
        let tx = self.conn.transaction().map_err(|_| {
            CommandError::internal("Die Teamdaten konnten nicht aktualisiert werden.")
        })?;

        for (team_id, remote_path) in logos {
            tx.execute(
                "INSERT INTO vnext_teams (id, name, logo_remote_path, updated_at)\n                 VALUES (?1, NULL, ?2, datetime('now'))\n                 ON CONFLICT(id) DO UPDATE SET\n                   logo_remote_path = excluded.logo_remote_path,\n                   updated_at = datetime('now')",
                params![team_id, remote_path],
            )
            .map_err(|_| CommandError::internal("Die Teamlogos konnten nicht gespeichert werden."))?;
        }

        tx.commit().map_err(|_| {
            CommandError::internal("Die Teamlogos konnten nicht gespeichert werden.")
        })?;
        Ok(())
    }

    pub fn set_team_logo_local_path(
        &self,
        team_id: &str,
        local_path: &Path,
    ) -> Result<(), CommandError> {
        self.conn.execute(
            "UPDATE vnext_teams SET logo_local_path = ?2, updated_at = datetime('now') WHERE id = ?1",
            params![team_id, local_path.to_string_lossy().to_string()],
        )
        .map_err(|_| CommandError::internal("Der lokale Teamlogo-Pfad konnte nicht gespeichert werden."))?;
        Ok(())
    }

    pub fn player_enrichment(
        &self,
        player_id: &str,
        live_team_id: Option<&str>,
    ) -> Result<PlayerEnrichment, CommandError> {
        let player = self.conn
            .query_row(
                "SELECT p.display_name, p.full_name, p.team_id, COALESCE(pm.portrait_path, p.portrait_path)
                 FROM vnext_players p
                 LEFT JOIN vnext_portrait_mappings pm ON pm.player_id = p.id
                 WHERE p.id = ?1",
                [player_id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?, row.get::<_, Option<String>>(2)?, row.get::<_, Option<String>>(3)?)),
            )
            .optional()
            .map_err(|_| CommandError::internal("Spieler-Stammdaten konnten nicht gelesen werden."))?;

        let (display_name, full_name, stored_team_id, portrait_path) =
            player.unwrap_or_else(|| (String::new(), None, None, None));
        let first_name = infer_first_name(full_name.as_deref(), &display_name);
        let team_id = live_team_id.map(str::to_owned).or(stored_team_id);

        let team = if let Some(ref team_id) = team_id {
            self.conn
                .query_row(
                    "SELECT name, logo_remote_path, logo_local_path FROM vnext_teams WHERE id = ?1",
                    [team_id],
                    |row| {
                        Ok((
                            row.get::<_, Option<String>>(0)?,
                            row.get::<_, Option<String>>(1)?,
                            row.get::<_, Option<String>>(2)?,
                        ))
                    },
                )
                .optional()
                .map_err(|_| {
                    CommandError::internal("Team-Stammdaten konnten nicht gelesen werden.")
                })?
        } else {
            None
        };

        let (club_name, team_logo_remote_path, team_logo_local_path) =
            team.unwrap_or((None, None, None));

        Ok(PlayerEnrichment {
            first_name,
            team_id,
            club_name,
            portrait_data_url: portrait_path.as_deref().and_then(file_data_url),
            team_logo_remote_path,
            team_logo_local_path,
        })
    }

    pub fn market_value_history(
        &self,
        player_id: &str,
    ) -> Result<Vec<(String, i64)>, CommandError> {
        if !self.table_exists("market_values")? {
            return Ok(Vec::new());
        }
        let mut stmt = self.conn.prepare(
            "SELECT snapshot_date, value
             FROM (
               SELECT snapshot_date, value,
                      ROW_NUMBER() OVER (
                        PARTITION BY snapshot_date
                        ORDER BY CASE WHEN source = 'kickbase_history' THEN 1 ELSE 0 END DESC,
                                 CASE WHEN length(recorded_at) >= 19 THEN recorded_at ELSE '' END DESC,
                                 id DESC
                      ) AS row_number
               FROM market_values
               WHERE player_id = ?1 AND snapshot_date IS NOT NULL AND value > 0
             ) WHERE row_number = 1
             ORDER BY snapshot_date ASC"
        ).map_err(|_| CommandError::internal("Marktwert-Historie konnte nicht gelesen werden."))?;
        let rows = stmt
            .query_map([player_id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(|_| {
                CommandError::internal("Marktwert-Historie konnte nicht gelesen werden.")
            })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|_| CommandError::internal("Marktwert-Historie konnte nicht gelesen werden."))
    }

    pub fn market_value_history_needs_refresh(
        &self,
        player_id: &str,
    ) -> Result<bool, CommandError> {
        if !self.table_exists("market_values")? {
            return Ok(true);
        }
        self.conn
            .query_row(
                "SELECT CASE
                   WHEN COUNT(DISTINCT CASE
                          WHEN source = 'kickbase_history' THEN snapshot_date
                        END) = 0 THEN 1
                   WHEN MAX(CASE
                          WHEN source = 'kickbase_history' THEN snapshot_date
                        END) < ?2 THEN 1
                   ELSE 0
                 END
                 FROM market_values
                 WHERE player_id = ?1 AND snapshot_date IS NOT NULL AND value > 0",
                params![player_id, BerlinTime::now().day(-2)],
                |row| row.get::<_, i64>(0),
            )
            .map(|value| value != 0)
            .map_err(|_| {
                CommandError::internal(
                    "Die Aktualität der Marktwert-Historie konnte nicht geprüft werden.",
                )
            })
    }

    pub fn save_remote_market_value_history(
        &mut self,
        player_id: &str,
        points: &[(String, i64)],
    ) -> Result<(), CommandError> {
        self.save_remote_market_value_histories(&[(player_id.to_owned(), points.to_vec())])
    }

    /// Saves the histories of several players in a single transaction.
    pub fn save_remote_market_value_histories(
        &mut self,
        histories: &[(String, Vec<(String, i64)>)],
    ) -> Result<(), CommandError> {
        if histories.iter().all(|(_, points)| points.is_empty())
            || !self.table_exists("market_values")?
        {
            return Ok(());
        }
        let tx = self
            .conn
            .transaction()
            .map_err(|_| CommandError::internal("MW-Historie konnte nicht gespeichert werden."))?;
        let rows = histories
            .iter()
            .flat_map(|(id, points)| points.iter().map(move |(date, value)| (id, date, value)));
        for (player_id, date, value) in rows {
            if *value <= 0 {
                continue;
            }
            let normalized: Option<String> = tx
                .query_row("SELECT date(?1)", [date], |row| row.get(0))
                .map_err(|_| CommandError::internal("Ein Marktwert-Datum war ungültig."))?;
            if normalized.as_deref() != Some(date.as_str()) {
                continue;
            }
            let updated = tx
                .execute(
                    "UPDATE market_values
                 SET value = ?2, recorded_at = ?3 || ' 22:00:00', source = 'kickbase_history'
                 WHERE player_id = ?1 AND snapshot_date = ?3",
                    params![player_id, value, date],
                )
                .map_err(|_| {
                    CommandError::internal("MW-Historie konnte nicht aktualisiert werden.")
                })?;
            if updated == 0 {
                tx.execute(
                    "INSERT INTO market_values (player_id, value, recorded_at, snapshot_date, source)
                     VALUES (?1, ?2, ?3 || ' 22:00:00', ?3, 'kickbase_history')",
                    params![player_id, value, date],
                ).map_err(|_| CommandError::internal("MW-Historie konnte nicht gespeichert werden."))?;
            }
        }
        tx.commit()
            .map_err(|_| CommandError::internal("MW-Historie konnte nicht gespeichert werden."))
    }

    pub fn team_logo_cache_path(
        &self,
        team_id: &str,
        remote_path: &str,
    ) -> Result<PathBuf, CommandError> {
        let logos_dir = self.app_dir.join("team_logos");
        fs::create_dir_all(&logos_dir).map_err(|_| {
            CommandError::internal("Der Teamlogo-Cache konnte nicht erstellt werden.")
        })?;

        let ext = Path::new(remote_path)
            .extension()
            .and_then(|value| value.to_str())
            .filter(|value| !value.is_empty())
            .unwrap_or("png");
        Ok(logos_dir.join(format!("{team_id}.{ext}")))
    }

    pub fn record_force_refresh_market_values(
        &mut self,
        snapshots: &[(String, i64)],
    ) -> Result<usize, CommandError> {
        if snapshots.is_empty() || !self.table_exists("market_values")? {
            return Ok(0);
        }

        let now = BerlinTime::now();

        // A manual refresh during the day is live state, not a completed
        // Kickbase 22:00 market-value refresh. Do not let it overwrite the
        // canonical daily history used by 24H dynamics and the prediction
        // model. Also repair rows written by the older force-refresh code.
        if !now.is_refreshed() {
            self.conn
                .execute(
                    "DELETE FROM market_values
                 WHERE snapshot_date = ?1
                   AND source = 'force_refresh'",
                    [now.today()],
                )
                .map_err(|_| {
                    CommandError::internal(
                        "Alte Force-Refresh-MW-Werte konnten nicht bereinigt werden.",
                    )
                })?;

            #[cfg(debug_assertions)]
            crate::kt_debug!(
                "[KickTrack][DEBUG][force-refresh] {} -> canonical MW history unchanged",
                now.timestamp()
            );
            return Ok(0);
        }

        self.write_completed_market_values(snapshots, &now)
    }

    /// Stores today's completed values, one row per player and day. Rows from
    /// Kickbase's own history win.
    fn write_completed_market_values(
        &mut self,
        snapshots: &[(String, i64)],
        now: &BerlinTime,
    ) -> Result<usize, CommandError> {
        let (today, recorded_at) = (now.today(), now.timestamp());
        let tx = self.conn.transaction().map_err(|_| {
            CommandError::internal("MW-Snapshots konnten nicht vorbereitet werden.")
        })?;

        let mut written = 0usize;
        for (player_id, value) in snapshots {
            if player_id.trim().is_empty() || *value <= 0 {
                continue;
            }

            let changed = tx
                .execute(
                    "UPDATE market_values
                     SET value = ?2, recorded_at = ?4, source = 'force_refresh'
                     WHERE player_id = ?1 AND snapshot_date = ?3
                       AND source IS NOT 'kickbase_history'",
                    params![player_id, value, today, recorded_at],
                )
                .and_then(|updated| {
                    if updated > 0 {
                        return Ok(updated);
                    }
                    tx.execute(
                        "INSERT INTO market_values
                           (player_id, value, recorded_at, snapshot_date, source)
                         SELECT ?1, ?2, ?4, ?3, 'force_refresh'
                         WHERE NOT EXISTS (
                           SELECT 1 FROM market_values
                           WHERE player_id = ?1 AND snapshot_date = ?3
                         )",
                        params![player_id, value, today, recorded_at],
                    )
                })
            .map_err(|error| {
                #[cfg(debug_assertions)]
                crate::kt_debug!(
                    "[KickTrack][DEBUG][force-refresh] MW snapshot failed player={} value={} error={}",
                    player_id, value, error
                );
                CommandError::internal("MW-Snapshot konnte nicht gespeichert werden.")
            })?;
            written += changed;
        }

        tx.commit().map_err(|_| {
            CommandError::internal("MW-Snapshots konnten nicht gespeichert werden.")
        })?;

        Ok(written)
    }

    pub fn record_force_refresh_dashboard(
        &self,
        league_id: &str,
        team_value: i64,
        budget: Option<i64>,
    ) -> Result<(), CommandError> {
        if !self.table_exists("dashboard_snapshots")? || league_id.trim().is_empty() {
            return Ok(());
        }

        let now = BerlinTime::now();
        let total_assets = budget.map(|value| value.saturating_add(team_value));
        self.conn
            .execute(
                "INSERT INTO dashboard_snapshots
               (league_id, snapshot_date, team_value, budget, total_assets, recorded_at)
             VALUES (?1, ?5, ?2, ?3, ?4, ?6)
             ON CONFLICT(league_id, snapshot_date) DO UPDATE SET
               team_value = excluded.team_value,
               budget = excluded.budget,
               total_assets = excluded.total_assets,
               recorded_at = excluded.recorded_at",
                params![
                    league_id,
                    team_value,
                    budget,
                    total_assets,
                    now.today(),
                    now.timestamp()
                ],
            )
            .map_err(|_| {
                CommandError::internal("Dashboard-Snapshot konnte nicht gespeichert werden.")
            })?;
        Ok(())
    }
}

fn infer_first_name(full_name: Option<&str>, display_name: &str) -> Option<String> {
    let full = full_name?.trim();
    if full.is_empty() {
        return None;
    }
    let display = display_name.trim();
    if !display.is_empty() {
        if let Some(prefix) = full.strip_suffix(display) {
            let prefix = prefix.trim_matches(|c: char| c.is_whitespace() || c == ',' || c == '-');
            if !prefix.is_empty() {
                return Some(prefix.to_string());
            }
        }
    }
    let first = full.split_whitespace().next()?;
    if first.eq_ignore_ascii_case(display) {
        None
    } else {
        Some(first.to_string())
    }
}

pub fn file_data_url(path: &str) -> Option<String> {
    let path = Path::new(path);
    let bytes = fs::read(path).ok()?;
    let mime = mime_for_path(path);
    Some(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
}

pub fn bytes_data_url(bytes: &[u8], source_path: &str) -> String {
    let mime = mime_for_path(Path::new(source_path));
    format!("data:{mime};base64,{}", STANDARD.encode(bytes))
}

fn mime_for_path(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.to_ascii_lowercase())
    {
        Some(ext) if ext == "svg" => "image/svg+xml",
        Some(ext) if ext == "jpg" || ext == "jpeg" || ext == "jpe" => "image/jpeg",
        Some(ext) if ext == "webp" => "image/webp",
        _ => "image/png",
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn memory_database() -> KickTrackDatabase {
        KickTrackDatabase {
            conn: Connection::open_in_memory().expect("in-memory database"),
            app_dir: PathBuf::new(),
        }
    }

    /// Empty database with the current schema.
    pub(crate) fn migrated() -> KickTrackDatabase {
        let mut db = memory_database();
        db.run_migrations().expect("migrations");
        db
    }

    impl KickTrackDatabase {
        pub(crate) fn connection(&self) -> &Connection {
            &self.conn
        }
    }

    #[test]
    fn stored_players_come_back_with_their_kickbase_position() {
        let mut db = migrated();
        db.upsert_player_references(&[PlayerReference::from_live(
            "173",
            "Tah",
            None,
            Some("2"),
            &PlayerPosition::Defender,
        )])
        .expect("reference");
        let expected = StoredPlayer {
            display_name: "Tah".to_owned(),
            team_id: Some("2".to_owned()),
            position: Some(2),
        };
        assert_eq!(db.stored_player("173").expect("lookup"), Some(expected));
        assert_eq!(db.stored_player("404").expect("lookup"), None);
    }

    #[test]
    fn migrations_create_history_tables_on_a_fresh_database() {
        let mut db = memory_database();
        db.run_migrations().expect("first migration run");
        db.run_migrations().expect("idempotent migration run");

        assert!(db
            .table_exists("market_values")
            .expect("market_values lookup"));
        assert!(db
            .table_exists("dashboard_snapshots")
            .expect("dashboard lookup"));
        let version: i64 = db
            .conn
            .query_row(
                "SELECT MAX(version) FROM vnext_schema_migrations",
                [],
                |row| row.get(0),
            )
            .expect("migration version");
        assert_eq!(version, migrations::LATEST_VERSION);
        assert!(db
            .table_exists("vnext_market_value_predictions")
            .expect("prediction lookup"));
    }

    #[test]
    fn remote_history_updates_without_deleting_the_daily_row() {
        let mut db = memory_database();
        db.run_migrations().expect("migrations");
        db.conn
            .execute(
                "INSERT INTO market_values(player_id,value,recorded_at,snapshot_date,source)
             VALUES('p1',100,'2026-10-20 21:00:00','2026-10-20','force_refresh')",
                [],
            )
            .expect("seed history");

        db.save_remote_market_value_history("p1", &[("2026-10-20".into(), 125)])
            .expect("remote history");

        let (count, value, source): (i64, i64, String) = db
            .conn
            .query_row(
                "SELECT COUNT(*), MAX(value), MAX(source) FROM market_values
             WHERE player_id='p1' AND snapshot_date='2026-10-20'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .expect("stored history");
        assert_eq!(
            (count, value, source.as_str()),
            (1, 125, "kickbase_history")
        );
    }

    #[test]
    fn player_references_are_saved_as_one_batch() {
        let mut db = memory_database();
        db.run_migrations().expect("migrations");
        let player = |id: &str, name: &str| {
            PlayerReference::from_live(id, name, Some("Max"), Some("7"), &PlayerPosition::Forward)
        };
        db.upsert_player_references(&[
            player("1", "Muster"),
            player("2", "Max Muster"),
            player("", "X"),
        ])
        .expect("batch");
        let names = db
            .conn
            .prepare("SELECT full_name FROM vnext_players ORDER BY id")
            .expect("query")
            .query_map([], |row| row.get::<_, String>(0))
            .expect("rows")
            .collect::<Result<Vec<_>, _>>()
            .expect("names");
        assert_eq!(names, ["Max Muster", "Max Muster"]);
    }

    #[test]
    fn watchlist_stores_state_and_alerts() {
        let mut db = memory_database();
        db.run_migrations().expect("migrations");
        db.add_watched_player("l", "1", "Muster").expect("add");
        db.add_watched_player("l", "1", "Muster")
            .expect("add twice");
        assert_eq!(db.watched_players("l").expect("players").len(), 1);

        let observations = [("1".to_string(), 7), ("removed".to_string(), 8)];
        let evaluate = |previous: &WatchState, value: &i64| {
            let next = WatchState {
                observed: true,
                market_value: Some(*value),
                ..WatchState::default()
            };
            let changed = previous.market_value != next.market_value;
            let alert = WatchAlertDraft {
                kind: "VALUE",
                message: "neu".into(),
            };
            (next, if changed { vec![alert] } else { Vec::new() })
        };
        let created = |db: &mut KickTrackDatabase| {
            db.apply_watch_observations("l", &observations, 5, evaluate)
                .expect("apply")
        };
        assert_eq!(created(&mut db), 1);
        assert_eq!(created(&mut db), 0, "the same data is not reported twice");

        let alerts = db.watch_alerts("l").expect("alerts");
        assert_eq!((alerts.len(), alerts[0].read), (1, false));
        db.mark_watch_alerts_read("l", alerts[0].id).expect("read");
        assert!(db.watch_alerts("l").expect("alerts")[0].read);

        db.remove_watched_player("l", "1").expect("remove");
        assert!(db.watched_players("l").expect("players").is_empty());
        assert!(db.watch_alerts("l").expect("alerts").is_empty());
    }

    #[test]
    fn completed_values_are_written_once_per_day() {
        let mut db = migrated();
        let now = BerlinTime::now();
        db.conn
            .execute(
                "INSERT INTO market_values(player_id,value,recorded_at,snapshot_date,source)
                 VALUES('history',100,?1 || ' 22:00:00',?1,'kickbase_history')",
                [now.today()],
            )
            .expect("authoritative row");

        let written = db
            .write_completed_market_values(&[("p1".into(), 10), ("history".into(), 999)], &now)
            .expect("first refresh");
        assert_eq!(written, 1);
        db.write_completed_market_values(&[("p1".into(), 20)], &now)
            .expect("second refresh");

        let rows = db
            .conn
            .prepare("SELECT player_id, value FROM market_values ORDER BY player_id")
            .expect("query")
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .expect("rows")
            .collect::<Result<Vec<_>, _>>()
            .expect("values");
        assert_eq!(rows, [("history".to_string(), 100), ("p1".to_string(), 20)]);
    }

    #[test]
    fn identifying_the_own_manager_replaces_an_older_flag() {
        let mut db = memory_database();
        db.run_migrations().expect("migrations");
        let managers = |own: &str| {
            let mut managers = crate::kickbase::league::parse_league_managers(
                &serde_json::json!([{"i": "1"}, {"i": "2"}]),
                &serde_json::Value::Null,
            );
            crate::kickbase::league::mark_own_manager(&mut managers, None, Some(own));
            managers
        };

        db.upsert_league_managers("l", &managers("1"))
            .expect("first");
        db.upsert_league_managers("l", &managers("2"))
            .expect("second");
        assert_eq!(db.self_manager_id("l").expect("own").as_deref(), Some("2"));
        db.upsert_league_managers("l", &managers("unknown"))
            .expect("unidentified");
        assert_eq!(db.self_manager_id("l").expect("own"), None);
    }

    #[test]
    fn start_value_is_the_last_value_before_the_transfer_history() {
        let mut db = memory_database();
        db.run_migrations().expect("migrations");
        db.save_remote_market_value_history(
            "p1",
            &[
                ("2025-08-16".into(), 1),
                ("2026-08-06".into(), 50),
                ("2026-08-07".into(), 60),
            ],
        )
        .expect("history");

        assert_eq!(
            db.market_value_before("p1", "2026-08-07T10:38:35Z")
                .expect("value"),
            Some(("2026-08-06".to_string(), 50))
        );
        assert_eq!(
            db.market_value_before("p1", "2026-08-30T10:00:00Z")
                .expect("stale"),
            None
        );
        assert_eq!(
            db.market_value_before("p1", "2025-08-01T10:00:00Z")
                .expect("none"),
            None
        );
    }

    #[test]
    fn history_refresh_requires_an_authoritative_api_backfill() {
        let now = BerlinTime::now();
        let mut db = memory_database();
        db.run_migrations().expect("migrations");
        assert!(db
            .market_value_history_needs_refresh("p1")
            .expect("empty history"));

        db.conn
            .execute(
                "INSERT INTO market_values(player_id,value,recorded_at,snapshot_date,source)
                 VALUES('p1',100,?1,?1,'test')",
                [now.today()],
            )
            .expect("first day");
        assert!(db
            .market_value_history_needs_refresh("p1")
            .expect("single local day"));

        db.conn
            .execute(
                "INSERT INTO market_values(player_id,value,recorded_at,snapshot_date,source)
                 VALUES('p1',90,?1,?1,'test')",
                [now.day(-1)],
            )
            .expect("second day");
        assert!(db
            .market_value_history_needs_refresh("p1")
            .expect("two local days are not a historical backfill"));

        db.save_remote_market_value_history("p1", &[(now.today(), 125)])
            .expect("api backfill");
        assert!(!db
            .market_value_history_needs_refresh("p1")
            .expect("fresh api history"));
    }

    #[test]
    fn manager_values_are_stored_for_the_german_day() {
        let mut db = migrated();
        let managers = crate::kickbase::league::parse_league_managers(
            &serde_json::json!([{"i": "1"}]),
            &serde_json::Value::Null,
        );
        db.upsert_league_managers("l", &managers).expect("save");
        let day: String = db
            .conn
            .query_row(
                "SELECT snapshot_date FROM vnext_manager_snapshots",
                [],
                |row| row.get(0),
            )
            .expect("day");
        assert_eq!(day, BerlinTime::now().today());
    }

    #[test]
    fn duplicate_days_are_merged_and_then_refused() {
        let mut db = migrated();
        // State of a fresh install before the lock existed.
        db.conn
            .execute_batch(
                "DROP INDEX idx_market_values_player_day;
                 DELETE FROM vnext_schema_migrations WHERE version = 9;
                 INSERT INTO market_values(player_id,value,recorded_at,snapshot_date,source) VALUES
                   ('p1',100,'2026-12-20 22:00:00','2026-12-20','kickbase_history'),
                   ('p1',999,'2026-12-20 23:00:00','2026-12-20','force_refresh'),
                   ('p2',10,'2026-12-20 22:01:00','2026-12-20','force_refresh'),
                   ('p2',20,'2026-12-20 22:02:00','2026-12-20','force_refresh'),
                   ('p3',1,'2026-12-19 22:00:00',NULL,NULL),
                   ('p3',2,'2026-12-20 22:00:00',NULL,NULL);",
            )
            .expect("old state");
        db.run_migrations().expect("migration");

        assert_eq!(
            db.market_value_history("p1").expect("history"),
            [("2026-12-20".to_owned(), 100)]
        );
        assert_eq!(
            db.market_value_history("p2").expect("history"),
            [("2026-12-20".to_owned(), 20)]
        );
        let undated: i64 = db
            .conn
            .query_row(
                "SELECT COUNT(*) FROM market_values WHERE snapshot_date IS NULL",
                [],
                |row| row.get(0),
            )
            .expect("undated");
        assert_eq!(undated, 2);
        assert!(db
            .conn
            .execute(
                "INSERT INTO market_values(player_id,value,recorded_at,snapshot_date)
                 VALUES('p1',5,'2026-12-20 10:00:00','2026-12-20')",
                [],
            )
            .is_err());
    }

    #[test]
    fn existing_data_is_backed_up_before_a_migration() {
        let dir = std::env::temp_dir().join(format!("kicktrack-backup-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let backups = || {
            let mut names: Vec<String> = fs::read_dir(&dir)
                .expect("folder")
                .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
                .filter(|name| name.contains("backup"))
                .collect();
            names.sort();
            names
        };

        let mut db = KickTrackDatabase::open_in(dir.clone()).expect("open");
        db.back_up_before_migration().expect("empty database");
        assert!(backups().is_empty(), "a fresh install has nothing to save");
        db.run_migrations().expect("migrations");
        db.back_up_before_migration().expect("current database");
        assert!(backups().is_empty(), "nothing to migrate");

        db.save_remote_market_value_history("p1", &[("2026-12-20".into(), 7)])
            .expect("value");
        db.conn
            .execute("DELETE FROM vnext_schema_migrations WHERE version = 9", [])
            .expect("older version");
        fs::write(dir.join("kicktrack.backup-v7.db"), "old").expect("older backup");
        fs::write(dir.join("kicktrack.db.bak"), "mine").expect("foreign file");
        for _ in 0..2 {
            db.back_up_before_migration().expect("backup");
            assert_eq!(backups(), ["kicktrack.backup-v8.db"]);
        }
        assert!(dir.join("kicktrack.db.bak").exists());

        let copy = Connection::open(dir.join("kicktrack.backup-v8.db")).expect("copy");
        let value: i64 = copy
            .query_row("SELECT value FROM market_values", [], |row| row.get(0))
            .expect("saved value");
        assert_eq!(value, 7);
        drop((copy, db));
        fs::remove_dir_all(&dir).expect("clean up");
    }
}
