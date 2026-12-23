use super::*;

/// Highest migration of this version of the app.
pub(super) const LATEST_VERSION: i64 = 9;
const BACKUP_PREFIX: &str = "kicktrack.backup-v";

const HISTORY_TABLES: &str = "
CREATE TABLE IF NOT EXISTS market_values (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    player_id TEXT NOT NULL,
    value INTEGER NOT NULL CHECK(value > 0),
    recorded_at TEXT NOT NULL,
    snapshot_date TEXT,
    source TEXT,
    UNIQUE(player_id, recorded_at)
);
CREATE INDEX IF NOT EXISTS idx_market_values_player_date
ON market_values(player_id, snapshot_date DESC);

CREATE TABLE IF NOT EXISTS dashboard_snapshots (
    league_id TEXT NOT NULL,
    snapshot_date TEXT NOT NULL,
    team_value INTEGER NOT NULL,
    budget INTEGER,
    total_assets INTEGER,
    recorded_at TEXT NOT NULL,
    PRIMARY KEY(league_id, snapshot_date)
);
CREATE INDEX IF NOT EXISTS idx_dashboard_snapshots_league_date
ON dashboard_snapshots(league_id, snapshot_date DESC);
";

const WATCHLIST_TABLES: &str = "
CREATE TABLE IF NOT EXISTS vnext_watchlist (
    league_id TEXT NOT NULL,
    player_id TEXT NOT NULL,
    player_name TEXT NOT NULL,
    added_at TEXT NOT NULL,
    observed INTEGER NOT NULL DEFAULT 0,
    status_codes TEXT,
    market_value INTEGER,
    listed INTEGER NOT NULL DEFAULT 0,
    listing_expires_at INTEGER,
    expiry_alerted INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY(league_id, player_id)
);
CREATE TABLE IF NOT EXISTS vnext_watchlist_alerts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    league_id TEXT NOT NULL,
    player_id TEXT NOT NULL,
    player_name TEXT NOT NULL,
    kind TEXT NOT NULL,
    message TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    read_at TEXT
);
CREATE INDEX IF NOT EXISTS idx_vnext_watchlist_alerts_league
ON vnext_watchlist_alerts(league_id, id DESC);
";

const PREDICTION_TABLES: &str = "
CREATE TABLE IF NOT EXISTS vnext_prediction_runs (
    id TEXT PRIMARY KEY,
    league_id TEXT NOT NULL,
    model_name TEXT NOT NULL,
    model_version TEXT NOT NULL,
    target_date TEXT NOT NULL,
    created_at TEXT NOT NULL,
    parameters_json TEXT
);
CREATE INDEX IF NOT EXISTS idx_vnext_prediction_runs_target
ON vnext_prediction_runs(league_id, target_date DESC);
CREATE TABLE IF NOT EXISTS vnext_market_value_predictions (
    run_id TEXT NOT NULL,
    league_id TEXT NOT NULL,
    player_id TEXT NOT NULL,
    target_date TEXT NOT NULL,
    predicted_at TEXT NOT NULL,
    baseline_value INTEGER NOT NULL,
    baseline_delta INTEGER,
    predicted_delta INTEGER NOT NULL,
    expected_value INTEGER NOT NULL,
    low_delta INTEGER,
    high_delta INTEGER,
    confidence TEXT,
    sample_count INTEGER,
    history_days INTEGER,
    method TEXT,
    actual_value INTEGER,
    actual_delta INTEGER,
    absolute_error INTEGER,
    signed_error INTEGER,
    direction_hit INTEGER,
    evaluated_at TEXT,
    PRIMARY KEY(run_id, player_id),
    FOREIGN KEY(run_id) REFERENCES vnext_prediction_runs(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_vnext_mv_predictions_eval
ON vnext_market_value_predictions(league_id, evaluated_at, target_date DESC);
";

impl KickTrackDatabase {
    pub(super) fn run_migrations(&mut self) -> Result<(), CommandError> {
        self.conn
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS vnext_schema_migrations (
                version INTEGER PRIMARY KEY,
                applied_at TEXT NOT NULL
             );

             CREATE TABLE IF NOT EXISTS vnext_teams (
                id TEXT PRIMARY KEY,
                name TEXT,
                logo_remote_path TEXT,
                logo_local_path TEXT,
                updated_at TEXT NOT NULL
             );

             CREATE TABLE IF NOT EXISTS vnext_players (
                id TEXT PRIMARY KEY,
                display_name TEXT NOT NULL,
                full_name TEXT,
                team_id TEXT,
                position TEXT,
                portrait_path TEXT,
                legacy_fotmob_id TEXT,
                updated_at TEXT NOT NULL,
                FOREIGN KEY (team_id) REFERENCES vnext_teams(id)
             );",
            )
            .map_err(|_| {
                CommandError::internal(
                    "Das neue KickTrack-Datenbankschema konnte nicht vorbereitet werden.",
                )
            })?;

        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS vnext_managers (
                league_id TEXT NOT NULL,
                id TEXT NOT NULL,
                name TEXT NOT NULL,
                profile_image_remote_path TEXT,
                is_self INTEGER NOT NULL DEFAULT 0,
                updated_at TEXT NOT NULL,
                PRIMARY KEY (league_id, id)
             );

             CREATE TABLE IF NOT EXISTS vnext_manager_snapshots (
                league_id TEXT NOT NULL,
                manager_id TEXT NOT NULL,
                snapshot_date TEXT NOT NULL,
                team_value INTEGER,
                profit INTEGER,
                points INTEGER,
                average_points REAL,
                matchday_wins INTEGER,
                place INTEGER,
                recorded_at TEXT NOT NULL,
                PRIMARY KEY (league_id, manager_id, snapshot_date),
                FOREIGN KEY (league_id, manager_id) REFERENCES vnext_managers(league_id, id) ON DELETE CASCADE
             );

             CREATE INDEX IF NOT EXISTS idx_vnext_manager_snapshots_place
             ON vnext_manager_snapshots(league_id, snapshot_date DESC, place);"
        )
        .map_err(|_| CommandError::internal("Das Liga-Datenbankschema konnte nicht vorbereitet werden."))?;

        self.conn
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS vnext_portrait_mappings (
                player_id TEXT PRIMARY KEY,
                fotmob_id TEXT,
                portrait_url TEXT,
                portrait_path TEXT,
                state TEXT NOT NULL DEFAULT 'MISSING',
                confidence INTEGER,
                reason TEXT,
                candidate_name TEXT,
                candidate_team TEXT,
                candidate_position TEXT,
                candidate_shirt_number TEXT,
                checked_at TEXT,
                FOREIGN KEY(player_id) REFERENCES vnext_players(id) ON DELETE CASCADE
             );
             CREATE INDEX IF NOT EXISTS idx_vnext_portraits_state
             ON vnext_portrait_mappings(state, checked_at);

             CREATE TABLE IF NOT EXISTS vnext_transfer_events (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                league_id TEXT NOT NULL,
                manager_id TEXT NOT NULL,
                player_id TEXT NOT NULL,
                player_name TEXT NOT NULL,
                team_id TEXT,
                club_name TEXT,
                transfer_type TEXT NOT NULL,
                price INTEGER NOT NULL,
                transferred_at TEXT NOT NULL,
                observed_at TEXT NOT NULL,
                source TEXT NOT NULL,
                UNIQUE(league_id, manager_id, player_id, transfer_type, price, transferred_at)
             );
             CREATE INDEX IF NOT EXISTS idx_vnext_transfer_manager_date
             ON vnext_transfer_events(league_id, manager_id, transferred_at DESC);
             CREATE INDEX IF NOT EXISTS idx_vnext_transfer_player_date
             ON vnext_transfer_events(player_id, transferred_at DESC);",
            )
            .map_err(|_| {
                CommandError::internal(
                    "Das Analyse-Datenbankschema konnte nicht vorbereitet werden.",
                )
            })?;

        self.migrate(1, Self::import_legacy_reference_data)?;
        self.migrate(2, Self::import_legacy_team_logos)?;
        self.migrate(3, Self::import_legacy_managers)?;
        self.migrate(4, Self::import_legacy_portrait_mappings)?;
        self.migrate(5, Self::import_legacy_transfer_events)?;
        self.migrate(6, |db| db.create_tables(HISTORY_TABLES))?;
        self.migrate(7, |db| db.create_tables(WATCHLIST_TABLES))?;
        self.migrate(8, |db| db.create_tables(PREDICTION_TABLES))?;
        self.migrate(9, Self::lock_market_value_days)
    }

    /// Copies the database before it is changed. Only the newest copy is kept.
    pub(super) fn back_up_before_migration(&self) -> Result<(), CommandError> {
        let unreadable =
            |_| CommandError::internal("Der Stand der Datenbank konnte nicht gelesen werden.");
        let is_empty: bool = self
            .conn
            .query_row(
                "SELECT NOT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table')",
                [],
                |row| row.get(0),
            )
            .map_err(unreadable)?;
        if is_empty {
            return Ok(());
        }
        let version: i64 = if self.table_exists("vnext_schema_migrations")? {
            self.conn
                .query_row(
                    "SELECT COALESCE(MAX(version), 0) FROM vnext_schema_migrations",
                    [],
                    |row| row.get(0),
                )
                .map_err(unreadable)?
        } else {
            0
        };
        if version >= LATEST_VERSION {
            return Ok(());
        }
        self.write_backup(&format!("{BACKUP_PREFIX}{version}.db"))
            .map_err(|_| {
                CommandError::internal(
                    "Vor der Aktualisierung konnte keine Sicherung der Datenbank angelegt werden. Bitte prüfe, ob genug Speicherplatz frei ist.",
                )
            })
    }

    fn write_backup(&self, name: &str) -> Result<(), Box<dyn std::error::Error>> {
        // Written under another name first, so an interrupted copy never looks complete.
        let unfinished = self.app_dir.join(format!("{name}.tmp"));
        if unfinished.exists() {
            fs::remove_file(&unfinished)?;
        }
        self.conn
            .execute("VACUUM INTO ?1", [unfinished.to_string_lossy()])?;
        fs::rename(&unfinished, self.app_dir.join(name))?;

        for entry in fs::read_dir(&self.app_dir)?.flatten() {
            let file = entry.file_name();
            let file = file.to_string_lossy();
            if file.starts_with(BACKUP_PREFIX) && file.ends_with(".db") && file != name {
                // An old copy that cannot be removed only takes up space.
                let _ = fs::remove_file(entry.path());
            }
        }
        Ok(())
    }

    /// Lets SQLite itself refuse a second market value for the same day. Should a
    /// database already contain some, the row that was shown so far is kept.
    fn lock_market_value_days(&mut self) -> Result<(), CommandError> {
        let mut lock = || -> rusqlite::Result<()> {
            let tx = self.conn.transaction()?;
            tx.execute_batch(
                "DELETE FROM market_values WHERE id IN (
                   SELECT id FROM (
                     SELECT id, ROW_NUMBER() OVER (
                       PARTITION BY player_id, snapshot_date
                       ORDER BY source IS 'kickbase_history' DESC,
                                CASE WHEN length(recorded_at) >= 19 THEN recorded_at ELSE '' END DESC,
                                id DESC
                     ) AS row_number
                     FROM market_values WHERE snapshot_date IS NOT NULL
                   ) WHERE row_number > 1
                 );
                 CREATE UNIQUE INDEX IF NOT EXISTS idx_market_values_player_day
                 ON market_values(player_id, snapshot_date);",
            )?;
            tx.commit()
        };
        lock().map_err(|_| {
            CommandError::internal(
                "Die Marktwerte konnten nicht auf einen Wert pro Tag umgestellt werden.",
            )
        })
    }

    /// Runs a migration once. Each one has to be repeatable, because the app can
    /// be closed between the step and its entry in the migration table.
    fn migrate(
        &mut self,
        version: i64,
        step: impl FnOnce(&mut Self) -> Result<(), CommandError>,
    ) -> Result<(), CommandError> {
        let failed = |_| {
            CommandError::internal(
                "Der Stand der Datenbank konnte nicht gelesen oder gespeichert werden.",
            )
        };
        let applied: bool = self
            .conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM vnext_schema_migrations WHERE version = ?1)",
                [version],
                |row| row.get(0),
            )
            .map_err(failed)?;
        if applied {
            return Ok(());
        }
        step(self)?;
        self.conn
            .execute(
                "INSERT INTO vnext_schema_migrations(version, applied_at) VALUES(?1, datetime('now'))",
                [version],
            )
            .map_err(failed)?;
        Ok(())
    }

    fn create_tables(&self, sql: &str) -> Result<(), CommandError> {
        self.conn.execute_batch(sql).map_err(|_| {
            CommandError::internal("Neue Tabellen konnten nicht in der Datenbank angelegt werden.")
        })
    }

    fn import_legacy_reference_data(&mut self) -> Result<(), CommandError> {
        if !self.table_exists("player_master")? {
            return Ok(());
        }

        let tx = self.conn.transaction().map_err(|_| {
            CommandError::internal("Die historischen Stammdaten konnten nicht migriert werden.")
        })?;

        {
            let mut team_stmt = tx
                .prepare(
                    "SELECT DISTINCT team_id, club
                     FROM player_master
                     WHERE team_id IS NOT NULL AND trim(team_id) <> ''",
                )
                .map_err(|_| {
                    CommandError::internal("Historische Teamdaten konnten nicht gelesen werden.")
                })?;
            let rows = team_stmt
                .query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
                })
                .map_err(|_| {
                    CommandError::internal("Historische Teamdaten konnten nicht gelesen werden.")
                })?;

            for row in rows {
                let (team_id, club) = row.map_err(|_| {
                    CommandError::internal("Historische Teamdaten konnten nicht gelesen werden.")
                })?;
                tx.execute(
                    "INSERT INTO vnext_teams (id, name, updated_at) VALUES (?1, ?2, datetime('now'))
                     ON CONFLICT(id) DO UPDATE SET
                       name = COALESCE(excluded.name, vnext_teams.name),
                       updated_at = datetime('now')",
                    params![team_id, club],
                )
                .map_err(|_| CommandError::internal("Historische Teamdaten konnten nicht migriert werden."))?;
            }
        }

        {
            let mut player_stmt = tx
                .prepare(
                    "SELECT player_id, name, full_name, team_id, position, portrait_path, fotmob_id
                     FROM player_master",
                )
                .map_err(|_| {
                    CommandError::internal("Historische Spielerdaten konnten nicht gelesen werden.")
                })?;
            let rows = player_stmt
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, Option<String>>(2)?,
                        row.get::<_, Option<String>>(3)?,
                        row.get::<_, Option<String>>(4)?,
                        row.get::<_, Option<String>>(5)?,
                        row.get::<_, Option<String>>(6)?,
                    ))
                })
                .map_err(|_| {
                    CommandError::internal("Historische Spielerdaten konnten nicht gelesen werden.")
                })?;

            for row in rows {
                let (id, name, full_name, team_id, position, portrait_path, fotmob_id) = row
                    .map_err(|_| {
                        CommandError::internal(
                            "Historische Spielerdaten konnten nicht gelesen werden.",
                        )
                    })?;
                tx.execute(
                    "INSERT INTO vnext_players
                       (id, display_name, full_name, team_id, position, portrait_path, legacy_fotmob_id, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, datetime('now'))
                     ON CONFLICT(id) DO UPDATE SET
                       display_name = excluded.display_name,
                       full_name = excluded.full_name,
                       team_id = excluded.team_id,
                       position = excluded.position,
                       portrait_path = excluded.portrait_path,
                       legacy_fotmob_id = excluded.legacy_fotmob_id,
                       updated_at = datetime('now')",
                    params![id, name, full_name, team_id, position, portrait_path, fotmob_id],
                )
                .map_err(|_| CommandError::internal("Historische Spielerdaten konnten nicht migriert werden."))?;
            }
        }

        tx.commit().map_err(|_| {
            CommandError::internal("Die historischen Stammdaten konnten nicht migriert werden.")
        })?;
        Ok(())
    }

    fn import_legacy_managers(&mut self) -> Result<(), CommandError> {
        if !self.table_exists("league_managers")? {
            return Ok(());
        }

        let tx = self.conn.transaction().map_err(|_| {
            CommandError::internal("Historische Managerdaten konnten nicht migriert werden.")
        })?;
        {
            let mut stmt = tx.prepare(
                "SELECT league_id, manager_id, name, profile_image, is_user, team_value, profit, points, average_points, matchday_wins, place, updated_at
                 FROM league_managers"
            ).map_err(|_| CommandError::internal("Historische Managerdaten konnten nicht gelesen werden."))?;
            let rows = stmt
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, Option<String>>(3)?,
                        row.get::<_, i64>(4)?,
                        row.get::<_, Option<i64>>(5)?,
                        row.get::<_, Option<i64>>(6)?,
                        row.get::<_, Option<i64>>(7)?,
                        row.get::<_, Option<f64>>(8)?,
                        row.get::<_, Option<i64>>(9)?,
                        row.get::<_, Option<i64>>(10)?,
                        row.get::<_, String>(11)?,
                    ))
                })
                .map_err(|_| {
                    CommandError::internal("Historische Managerdaten konnten nicht gelesen werden.")
                })?;

            for row in rows {
                let (
                    league_id,
                    manager_id,
                    name,
                    profile_image,
                    is_user,
                    team_value,
                    profit,
                    points,
                    average_points,
                    matchday_wins,
                    place,
                    updated_at,
                ) = row.map_err(|_| {
                    CommandError::internal("Historische Managerdaten konnten nicht gelesen werden.")
                })?;
                tx.execute(
                    "INSERT INTO vnext_managers (league_id, id, name, profile_image_remote_path, is_self, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                     ON CONFLICT(league_id, id) DO UPDATE SET
                       name = excluded.name,
                       profile_image_remote_path = COALESCE(excluded.profile_image_remote_path, vnext_managers.profile_image_remote_path),
                       is_self = MAX(vnext_managers.is_self, excluded.is_self),
                       updated_at = excluded.updated_at",
                    params![league_id, manager_id, name, profile_image, is_user, updated_at],
                ).map_err(|_| CommandError::internal("Historische Managerdaten konnten nicht migriert werden."))?;

                tx.execute(
                    "INSERT INTO vnext_manager_snapshots
                       (league_id, manager_id, snapshot_date, team_value, profit, points, average_points, matchday_wins, place, recorded_at)
                     VALUES (?1, ?2, substr(?9, 1, 10), ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                     ON CONFLICT(league_id, manager_id, snapshot_date) DO UPDATE SET
                       team_value = excluded.team_value, profit = excluded.profit, points = excluded.points,
                       average_points = excluded.average_points, matchday_wins = excluded.matchday_wins,
                       place = excluded.place, recorded_at = excluded.recorded_at",
                    params![league_id, manager_id, team_value, profit, points, average_points, matchday_wins, place, updated_at],
                ).map_err(|_| CommandError::internal("Historische Manager-Snapshots konnten nicht migriert werden."))?;
            }
        }
        tx.commit().map_err(|_| {
            CommandError::internal("Historische Managerdaten konnten nicht migriert werden.")
        })?;
        Ok(())
    }

    fn import_legacy_portrait_mappings(&mut self) -> Result<(), CommandError> {
        if !self.table_exists("player_master")? {
            return Ok(());
        }
        self.conn.execute_batch(
            "INSERT OR REPLACE INTO vnext_portrait_mappings(
                player_id, fotmob_id, portrait_url, portrait_path, state, confidence, reason,
                candidate_name, candidate_team, candidate_position, candidate_shirt_number, checked_at
             )
             SELECT player_id, fotmob_id, portrait_url, portrait_path,
                    COALESCE(NULLIF(portrait_state,''),'MISSING'), portrait_confidence, portrait_reason,
                    portrait_candidate_name, portrait_candidate_team, portrait_candidate_position,
                    portrait_candidate_shirt_number, portrait_checked_at
             FROM player_master
             WHERE player_id IN (SELECT id FROM vnext_players);"
        )
        .map_err(|_| CommandError::internal("Historische Portrait-Mappings konnten nicht migriert werden."))?;
        Ok(())
    }

    fn import_legacy_transfer_events(&mut self) -> Result<(), CommandError> {
        if self.table_exists("league_manager_transfers")? {
            self.conn
                .execute_batch(
                    "INSERT OR IGNORE INTO vnext_transfer_events(
                    league_id, manager_id, player_id, player_name, team_id, club_name,
                    transfer_type, price, transferred_at, observed_at, source
                 )
                 SELECT league_id, manager_id, player_id, player_name, team_id, club,
                        upper(transfer_type), price, transferred_at, observed_at,
                        'legacy_league_manager_transfers'
                 FROM league_manager_transfers;",
                )
                .map_err(|_| {
                    CommandError::internal(
                        "Historische Liga-Transfers konnten nicht migriert werden.",
                    )
                })?;
        }

        if self.table_exists("manager_transfers")? {
            self.conn
                .execute_batch(
                    "INSERT OR IGNORE INTO vnext_transfer_events(
                    league_id, manager_id, player_id, player_name, team_id, club_name,
                    transfer_type, price, transferred_at, observed_at, source
                 )
                 SELECT mt.league_id,
                        COALESCE(
                          (SELECT lm.manager_id FROM league_managers lm
                           WHERE lm.league_id=mt.league_id AND lm.is_user=1 LIMIT 1),
                          'self'
                        ),
                        mt.player_id, mt.player_name, mt.team_id, mt.club,
                        upper(mt.transfer_type), mt.price, mt.transferred_at, mt.transferred_at,
                        'legacy_manager_transfers'
                 FROM manager_transfers mt;",
                )
                .map_err(|_| {
                    CommandError::internal(
                        "Historische eigene Transfers konnten nicht migriert werden.",
                    )
                })?;
        }
        Ok(())
    }

    fn import_legacy_team_logos(&mut self) -> Result<(), CommandError> {
        // The legacy DB already contains Kickbase asset paths in `team_image`.
        // Prefer current manager-squad observations, then fill gaps from the
        // older own-squad table. For each team we pick the most frequently
        // observed path, which avoids one-off stale rows from transfer history.
        let candidate_tables = ["league_manager_players", "players"];
        let mut best_by_team: HashMap<String, (String, Option<String>, i64)> = HashMap::new();

        for table in candidate_tables {
            if !self.table_exists(table)? {
                continue;
            }

            let sql = format!(
                "SELECT team_id, team_image, MAX(club) AS club, COUNT(*) AS observations \
                 FROM {table} \
                 WHERE team_id IS NOT NULL AND trim(team_id) <> '' \
                   AND team_image IS NOT NULL AND trim(team_image) <> '' \
                 GROUP BY team_id, team_image \
                 ORDER BY observations DESC"
            );

            let mut stmt = self.conn.prepare(&sql).map_err(|_| {
                CommandError::internal("Historische Teamlogos konnten nicht gelesen werden.")
            })?;
            let rows = stmt
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, Option<String>>(2)?,
                        row.get::<_, i64>(3)?,
                    ))
                })
                .map_err(|_| {
                    CommandError::internal("Historische Teamlogos konnten nicht gelesen werden.")
                })?;

            for row in rows {
                let (team_id, image_path, club, observations) = row.map_err(|_| {
                    CommandError::internal("Historische Teamlogos konnten nicht gelesen werden.")
                })?;

                let replace = best_by_team
                    .get(&team_id)
                    .map(|(_, _, current_count)| observations > *current_count)
                    .unwrap_or(true);

                if replace {
                    best_by_team.insert(team_id, (image_path, club, observations));
                }
            }
        }

        let tx = self.conn.transaction().map_err(|_| {
            CommandError::internal("Historische Teamlogos konnten nicht migriert werden.")
        })?;

        for (team_id, (remote_path, club, _)) in best_by_team {
            tx.execute(
                "INSERT INTO vnext_teams (id, name, logo_remote_path, updated_at)
                 VALUES (?1, ?2, ?3, datetime('now'))
                 ON CONFLICT(id) DO UPDATE SET
                   name = COALESCE(vnext_teams.name, excluded.name),
                   logo_remote_path = excluded.logo_remote_path,
                   updated_at = datetime('now')",
                params![team_id, club, remote_path],
            )
            .map_err(|_| {
                CommandError::internal("Historische Teamlogos konnten nicht migriert werden.")
            })?;
        }

        tx.commit().map_err(|_| {
            CommandError::internal("Historische Teamlogos konnten nicht migriert werden.")
        })?;
        Ok(())
    }

    pub(super) fn table_exists(&self, table: &str) -> Result<bool, CommandError> {
        let exists: Option<String> = self
            .conn
            .query_row(
                "SELECT name FROM sqlite_master WHERE type = 'table' AND name = ?1",
                [table],
                |row| row.get(0),
            )
            .optional()
            .map_err(|_| {
                CommandError::internal("Die Datenbankstruktur konnte nicht gelesen werden.")
            })?;
        Ok(exists.is_some())
    }
}
