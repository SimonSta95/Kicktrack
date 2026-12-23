use super::*;

/// Last observation of a watched player. New hints are derived by comparing it
/// with the current Kickbase data.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WatchState {
    pub observed: bool,
    /// Active status codes, ascending and comma separated. Empty means fit.
    pub status_codes: Option<String>,
    pub market_value: Option<i64>,
    pub listed: bool,
    pub listing_expires_at: Option<i64>,
    pub expiry_alerted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchAlertDraft {
    pub kind: &'static str,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct WatchedPlayer {
    pub player_id: String,
    pub player_name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchAlert {
    pub id: i64,
    pub player_id: String,
    pub player_name: String,
    pub kind: String,
    pub message: String,
    /// Unix seconds.
    pub created_at: i64,
    pub read: bool,
}

const KEPT_ALERTS_PER_LEAGUE: i64 = 100;

fn write_error(_: rusqlite::Error) -> CommandError {
    CommandError::internal("Die Merkliste konnte nicht gespeichert werden.")
}

fn read_error(_: rusqlite::Error) -> CommandError {
    CommandError::internal("Die Merkliste konnte nicht gelesen werden.")
}

impl KickTrackDatabase {
    pub fn watched_players(&self, league_id: &str) -> Result<Vec<WatchedPlayer>, CommandError> {
        self.conn
            .prepare(
                "SELECT player_id, player_name FROM vnext_watchlist
                 WHERE league_id = ?1 ORDER BY added_at, player_id",
            )
            .map_err(read_error)?
            .query_map([league_id], |row| {
                Ok(WatchedPlayer {
                    player_id: row.get(0)?,
                    player_name: row.get(1)?,
                })
            })
            .map_err(read_error)?
            .collect::<Result<_, _>>()
            .map_err(read_error)
    }

    pub fn add_watched_player(
        &self,
        league_id: &str,
        player_id: &str,
        player_name: &str,
    ) -> Result<(), CommandError> {
        self.conn
            .execute(
                "INSERT INTO vnext_watchlist(league_id, player_id, player_name, added_at)
                 VALUES(?1, ?2, ?3, datetime('now'))
                 ON CONFLICT(league_id, player_id) DO UPDATE SET player_name = excluded.player_name",
                params![league_id, player_id, player_name],
            )
            .map_err(write_error)?;
        Ok(())
    }

    pub fn remove_watched_player(
        &mut self,
        league_id: &str,
        player_id: &str,
    ) -> Result<(), CommandError> {
        let tx = self.conn.transaction().map_err(write_error)?;
        for table in ["vnext_watchlist", "vnext_watchlist_alerts"] {
            tx.execute(
                &format!("DELETE FROM {table} WHERE league_id = ?1 AND player_id = ?2"),
                params![league_id, player_id],
            )
            .map_err(write_error)?;
        }
        tx.commit().map_err(write_error)
    }

    /// Compares each observation with the stored state and saves both the new state
    /// and the resulting alerts. Everything runs in one transaction, so two
    /// overlapping refreshes cannot report the same change twice.
    pub fn apply_watch_observations<T>(
        &mut self,
        league_id: &str,
        observations: &[(String, T)],
        now: i64,
        evaluate: impl Fn(&WatchState, &T) -> (WatchState, Vec<WatchAlertDraft>),
    ) -> Result<usize, CommandError> {
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(write_error)?;
        let mut created = 0;
        for (player_id, observation) in observations {
            let stored = tx
                .query_row(
                    "SELECT observed, status_codes, market_value, listed, listing_expires_at,
                            expiry_alerted, player_name
                     FROM vnext_watchlist WHERE league_id = ?1 AND player_id = ?2",
                    params![league_id, player_id],
                    |row| {
                        Ok((
                            WatchState {
                                observed: row.get(0)?,
                                status_codes: row.get(1)?,
                                market_value: row.get(2)?,
                                listed: row.get(3)?,
                                listing_expires_at: row.get(4)?,
                                expiry_alerted: row.get(5)?,
                            },
                            row.get::<_, String>(6)?,
                        ))
                    },
                )
                .optional()
                .map_err(read_error)?;
            // The player may have been removed while the request was running.
            let Some((previous, player_name)) = stored else {
                continue;
            };
            let (next, alerts) = evaluate(&previous, observation);
            if next != previous {
                tx.execute(
                    "UPDATE vnext_watchlist SET observed = ?3, status_codes = ?4, market_value = ?5,
                        listed = ?6, listing_expires_at = ?7, expiry_alerted = ?8
                     WHERE league_id = ?1 AND player_id = ?2",
                    params![
                        league_id,
                        player_id,
                        next.observed,
                        next.status_codes,
                        next.market_value,
                        next.listed,
                        next.listing_expires_at,
                        next.expiry_alerted
                    ],
                )
                .map_err(write_error)?;
            }
            for alert in alerts {
                tx.execute(
                    "INSERT INTO vnext_watchlist_alerts(
                        league_id, player_id, player_name, kind, message, created_at)
                     VALUES(?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        league_id,
                        player_id,
                        player_name,
                        alert.kind,
                        alert.message,
                        now
                    ],
                )
                .map_err(write_error)?;
                created += 1;
            }
        }
        if created > 0 {
            tx.execute(
                "DELETE FROM vnext_watchlist_alerts WHERE league_id = ?1 AND id NOT IN (
                   SELECT id FROM vnext_watchlist_alerts WHERE league_id = ?1
                   ORDER BY id DESC LIMIT ?2)",
                params![league_id, KEPT_ALERTS_PER_LEAGUE],
            )
            .map_err(write_error)?;
        }
        tx.commit().map_err(write_error)?;
        Ok(created)
    }

    pub fn watch_alerts(&self, league_id: &str) -> Result<Vec<WatchAlert>, CommandError> {
        self.conn
            .prepare(
                "SELECT id, player_id, player_name, kind, message, created_at, read_at IS NOT NULL
                 FROM vnext_watchlist_alerts WHERE league_id = ?1 ORDER BY id DESC",
            )
            .map_err(read_error)?
            .query_map([league_id], |row| {
                Ok(WatchAlert {
                    id: row.get(0)?,
                    player_id: row.get(1)?,
                    player_name: row.get(2)?,
                    kind: row.get(3)?,
                    message: row.get(4)?,
                    created_at: row.get(5)?,
                    read: row.get(6)?,
                })
            })
            .map_err(read_error)?
            .collect::<Result<_, _>>()
            .map_err(read_error)
    }

    /// Marks alerts up to `last_id` as read, so an alert that arrives meanwhile
    /// stays unread.
    pub fn mark_watch_alerts_read(
        &self,
        league_id: &str,
        last_id: i64,
    ) -> Result<(), CommandError> {
        self.conn
            .execute(
                "UPDATE vnext_watchlist_alerts SET read_at = datetime('now')
                 WHERE league_id = ?1 AND id <= ?2 AND read_at IS NULL",
                params![league_id, last_id],
            )
            .map_err(write_error)?;
        Ok(())
    }
}
