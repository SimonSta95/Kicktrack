//! Storage of the market value forecasts and the history they are based on.

use super::*;
use crate::mv_prediction::{
    BacktestPrediction, EvaluatedPrediction, HistoricalSample, PredictionDay, PredictionError,
    PredictionOutput, PredictionReport, PredictionResult, MODEL_NAME, MODEL_VERSION,
};

/// Older forecasts say little about the current season phase.
const RECENT_LIVE_PREDICTIONS: i64 = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PredictionKind {
    /// Made before the refresh and compared with it afterwards.
    Live,
    /// Calculated afterwards from the stored history.
    Backtest,
}

/// Stored market value steps of one player, newest first.
#[derive(Debug, Clone, Default)]
pub struct ChangeHistory {
    pub days: usize,
    pub recent_changes: Vec<i64>,
}

impl KickTrackDatabase {
    /// Every step whose previous and next day are also known. The newest day is
    /// left out because its value can still change.
    pub fn historical_samples(&self) -> Result<Vec<HistoricalSample>, CommandError> {
        self.read_samples().map_err(|_| {
            CommandError::internal("Die Basis der Prognose konnte nicht gelesen werden.")
        })
    }

    fn read_samples(&self) -> rusqlite::Result<Vec<HistoricalSample>> {
        self.conn
            .prepare(
                "WITH daily AS (
           SELECT player_id, snapshot_date, value,
                  LAG(snapshot_date) OVER(PARTITION BY player_id ORDER BY snapshot_date) AS prev_date,
                  LAG(value) OVER(PARTITION BY player_id ORDER BY snapshot_date) AS prev_value,
                  LEAD(snapshot_date) OVER(PARTITION BY player_id ORDER BY snapshot_date) AS next_date,
                  LEAD(value) OVER(PARTITION BY player_id ORDER BY snapshot_date) AS next_value
           FROM market_values
           WHERE snapshot_date IS NOT NULL AND value > 0
         ), newest AS (SELECT MAX(snapshot_date) AS newest_day FROM market_values)
         SELECT player_id, snapshot_date, value, value - prev_value AS d1, (next_value - value) - (value - prev_value) AS error
         FROM daily, newest
         WHERE prev_value IS NOT NULL AND next_value IS NOT NULL
           AND julianday(snapshot_date) - julianday(prev_date) = 1
           AND julianday(next_date) - julianday(snapshot_date) = 1
           AND next_date <> newest_day",
            )?
            .query_map([], |row| {
                Ok(HistoricalSample {
                    player_id: row.get(0)?,
                    sample_date: row.get(1)?,
                    market_value: row.get(2)?,
                    change: row.get(3)?,
                    error: row.get(4)?,
                })
            })?
            .collect()
    }

    pub fn player_change_history(&self, player_id: &str) -> Result<ChangeHistory, CommandError> {
        self.read_change_history(player_id).map_err(|_| {
            CommandError::internal("Die letzten Marktwertschritte konnten nicht gelesen werden.")
        })
    }

    fn read_change_history(&self, player_id: &str) -> rusqlite::Result<ChangeHistory> {
        let days: i64 = self
            .conn
            .prepare_cached(
                "SELECT COUNT(DISTINCT snapshot_date) FROM market_values
                 WHERE player_id=?1 AND snapshot_date IS NOT NULL AND value>0",
            )?
            .query_row([player_id], |row| row.get(0))?;
        let recent_changes = self
            .conn
            .prepare_cached(
                "WITH daily AS (
                   SELECT snapshot_date, value,
                          LAG(snapshot_date) OVER(ORDER BY snapshot_date) AS prev_date,
                          LAG(value) OVER(ORDER BY snapshot_date) AS prev_value
                   FROM market_values WHERE player_id=?1 AND snapshot_date IS NOT NULL AND value>0
                 )
                 SELECT value-prev_value FROM daily
                 WHERE prev_value IS NOT NULL AND julianday(snapshot_date)-julianday(prev_date)=1
                 ORDER BY snapshot_date DESC LIMIT 3",
            )?
            .query_map([player_id], |row| row.get(0))?
            .collect::<rusqlite::Result<Vec<i64>>>()?;
        Ok(ChangeHistory {
            days: days.max(0) as usize,
            recent_changes,
        })
    }

    pub fn save_predictions(
        &mut self,
        league_id: &str,
        target_date: &str,
        predictions: &[PredictionOutput],
    ) -> Result<(), CommandError> {
        self.write_predictions(league_id, target_date, predictions)
            .map_err(|_| {
                CommandError::internal("Die Marktwertprognose konnte nicht gespeichert werden.")
            })
    }

    fn write_predictions(
        &mut self,
        league_id: &str,
        target_date: &str,
        predictions: &[PredictionOutput],
    ) -> rusqlite::Result<()> {
        let run_id = format!("{MODEL_VERSION}:{league_id}:{target_date}");
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO vnext_prediction_runs(id,league_id,model_name,model_version,target_date,created_at,parameters_json)
             VALUES(?1,?2,?3,?4,?5,datetime('now'),'{\"calibration\":\"historical analogs\"}')
             ON CONFLICT(id) DO UPDATE SET created_at=datetime('now')",
            params![run_id, league_id, MODEL_NAME, MODEL_VERSION, target_date],
        )?;
        {
            let mut insert = tx.prepare(
                "INSERT INTO vnext_market_value_predictions(
                   run_id,league_id,player_id,target_date,predicted_at,
                   baseline_value,baseline_delta,predicted_delta,expected_value,
                   low_delta,high_delta,confidence,sample_count,history_days,method
                 ) VALUES(?1,?2,?3,?4,datetime('now'),?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)
                 ON CONFLICT(run_id,player_id) DO UPDATE SET
                   predicted_at=datetime('now'), baseline_value=excluded.baseline_value,
                   baseline_delta=excluded.baseline_delta, predicted_delta=excluded.predicted_delta,
                   expected_value=excluded.expected_value, low_delta=excluded.low_delta,
                   high_delta=excluded.high_delta, confidence=excluded.confidence,
                   sample_count=excluded.sample_count, history_days=excluded.history_days,
                   method=excluded.method, actual_value=NULL, actual_delta=NULL,
                   absolute_error=NULL, signed_error=NULL, direction_hit=NULL, evaluated_at=NULL",
            )?;
            for prediction in predictions {
                let (Some(delta), Some(expected)) = (prediction.delta, prediction.expected_value)
                else {
                    continue;
                };
                insert.execute(params![
                    run_id,
                    league_id,
                    prediction.player_id,
                    target_date,
                    expected.saturating_sub(delta),
                    prediction.baseline_delta,
                    delta,
                    expected,
                    prediction.low_delta,
                    prediction.high_delta,
                    prediction.confidence,
                    prediction.sample_count as i64,
                    prediction.history_days as i64,
                    prediction.method,
                ])?;
            }
        }
        tx.commit()
    }

    /// Compares predictions whose day has passed with the stored market value.
    pub fn evaluate_pending_predictions(&mut self, league_id: &str) -> Result<(), CommandError> {
        self.write_evaluations(league_id).map_err(|_| {
            CommandError::internal("Offene Prognosen konnten nicht ausgewertet werden.")
        })
    }

    fn write_evaluations(&mut self, league_id: &str) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        {
            let pending = tx
                .prepare(
                    "SELECT * FROM (
                       SELECT p.run_id, p.player_id, p.baseline_value, p.predicted_delta,
                              (SELECT value FROM market_values m
                               WHERE m.player_id=p.player_id AND m.snapshot_date=p.target_date
                               ORDER BY recorded_at DESC, id DESC LIMIT 1) AS reached_value
                       FROM vnext_market_value_predictions p
                       WHERE p.league_id=?1 AND p.evaluated_at IS NULL
                         AND p.target_date<=?2
                     ) WHERE reached_value>0",
                )?
                .query_map(
                    params![league_id, BerlinTime::now().last_refresh_day()],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, i64>(2)?,
                            row.get::<_, i64>(3)?,
                            row.get::<_, i64>(4)?,
                        ))
                    },
                )?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let mut update = tx.prepare(
                "UPDATE vnext_market_value_predictions
                 SET actual_value=?1, actual_delta=?2, absolute_error=?3, signed_error=?4,
                     direction_hit=?5, evaluated_at=datetime('now')
                 WHERE run_id=?6 AND player_id=?7",
            )?;
            for (run_id, player_id, baseline, predicted, actual_value) in pending {
                let actual_delta = actual_value.saturating_sub(baseline);
                let error = PredictionError::of(predicted, actual_delta);
                update.execute(params![
                    actual_value,
                    actual_delta,
                    error.absolute,
                    error.signed,
                    error.direction_hit,
                    run_id,
                    player_id
                ])?;
            }
        }
        tx.commit()
    }

    /// Replaces the walk-forward test of a league; on failure the old one stays.
    pub fn replace_backtest(
        &mut self,
        league_id: &str,
        days: &[(String, Vec<BacktestPrediction>)],
    ) -> Result<(), CommandError> {
        self.write_backtest(league_id, days).map_err(|_| {
            CommandError::internal("Der historische Backtest konnte nicht gespeichert werden.")
        })
    }

    fn write_backtest(
        &mut self,
        league_id: &str,
        days: &[(String, Vec<BacktestPrediction>)],
    ) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM vnext_market_value_predictions WHERE run_id IN (
               SELECT id FROM vnext_prediction_runs
               WHERE league_id=?1 AND model_version=?2 AND id LIKE 'backfill:%')",
            params![league_id, MODEL_VERSION],
        )?;
        tx.execute(
            "DELETE FROM vnext_prediction_runs
             WHERE league_id=?1 AND model_version=?2 AND id LIKE 'backfill:%'",
            params![league_id, MODEL_VERSION],
        )?;
        {
            let mut insert_run = tx.prepare(
                "INSERT OR REPLACE INTO vnext_prediction_runs(id,league_id,model_name,model_version,target_date,created_at,parameters_json)
                 VALUES(?1,?2,?3,?4,?5,datetime('now'),'{\"validation\":\"walk-forward\",\"no_future_data\":true,\"aggregation\":\"running-buckets\"}')",
            )?;
            let mut insert = tx.prepare(
                "INSERT OR REPLACE INTO vnext_market_value_predictions(
                   run_id,league_id,player_id,target_date,predicted_at,baseline_value,baseline_delta,
                   predicted_delta,expected_value,low_delta,high_delta,confidence,sample_count,
                   history_days,method,actual_value,actual_delta,absolute_error,signed_error,
                   direction_hit,evaluated_at
                 ) VALUES(?1,?2,?3,?4,datetime('now'),?5,?6,?7,?8,?9,?10,?11,?12,0,
                   'walk-forward historical calibration',?13,?14,?15,?16,?17,datetime('now'))",
            )?;
            for (day, predictions) in days {
                let run_id = format!("backfill:{MODEL_VERSION}:{league_id}:{day}");
                insert_run.execute(params![run_id, league_id, MODEL_NAME, MODEL_VERSION, day])?;
                for row in predictions {
                    let error = PredictionError::of(row.predicted_delta, row.actual_delta);
                    insert.execute(params![
                        run_id,
                        league_id,
                        row.player_id,
                        day,
                        row.baseline_value,
                        row.baseline_delta,
                        row.predicted_delta,
                        row.baseline_value
                            .saturating_add(row.predicted_delta)
                            .max(0),
                        row.low_delta,
                        row.high_delta,
                        row.confidence,
                        row.sample_count as i64,
                        row.baseline_value.saturating_add(row.actual_delta).max(0),
                        row.actual_delta,
                        error.absolute,
                        error.signed,
                        error.direction_hit,
                    ])?;
                }
            }
        }
        tx.commit()
    }

    /// Results of the forecasts that were made before the refresh. Backtests are
    /// left out because they were calculated afterwards.
    pub fn prediction_report(&self, league_id: &str) -> Result<PredictionReport, CommandError> {
        self.read_report(league_id)
            .map_err(|_| CommandError::internal("Die Prognose-Bilanz konnte nicht gelesen werden."))
    }

    fn read_report(&self, league_id: &str) -> rusqlite::Result<PredictionReport> {
        let days = self
            .conn
            .prepare(
                "SELECT p.target_date, COUNT(*), SUM(p.direction_hit), AVG(p.absolute_error),
                        AVG(ABS(p.baseline_delta - p.actual_delta)),
                        AVG(CASE WHEN p.baseline_delta IS NOT NULL THEN p.absolute_error END),
                        COUNT(p.baseline_delta)
                 FROM vnext_market_value_predictions p
                 JOIN vnext_prediction_runs r ON r.id=p.run_id
                 WHERE p.league_id=?1 AND p.evaluated_at IS NOT NULL
                   AND r.model_version=?2 AND p.run_id NOT LIKE 'backfill:%'
                 GROUP BY p.target_date ORDER BY p.target_date DESC LIMIT 30",
            )?
            .query_map(params![league_id, MODEL_VERSION], |row| {
                Ok(PredictionDay {
                    date: row.get(0)?,
                    player_count: row.get(1)?,
                    direction_hits: row.get(2)?,
                    mean_error: row.get(3)?,
                    baseline_mean_error: row.get(4)?,
                    compared_mean_error: row.get(5)?,
                    baseline_count: row.get(6)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let latest = self
            .conn
            .prepare(
                "SELECT p.player_id, COALESCE(v.display_name, 'Spieler ' || p.player_id),
                        p.predicted_delta, p.actual_delta, p.direction_hit
                 FROM vnext_market_value_predictions p
                 JOIN vnext_prediction_runs r ON r.id=p.run_id
                 LEFT JOIN vnext_players v ON v.id=p.player_id
                 WHERE p.league_id=?1 AND p.evaluated_at IS NOT NULL AND p.target_date=?3
                   AND r.model_version=?2 AND p.run_id NOT LIKE 'backfill:%'
                 ORDER BY ABS(p.actual_delta) DESC, p.player_id",
            )?
            .query_map(
                params![league_id, MODEL_VERSION, days.first().map(|day| &day.date)],
                |row| {
                    Ok(PredictionResult {
                        player_id: row.get(0)?,
                        name: row.get(1)?,
                        predicted_delta: row.get(2)?,
                        actual_delta: row.get(3)?,
                        direction_hit: row.get(4)?,
                    })
                },
            )?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(PredictionReport { days, latest })
    }

    /// Compared predictions of one kind, newest first.
    pub fn evaluated_predictions(
        &self,
        league_id: &str,
        kind: PredictionKind,
    ) -> Result<Vec<EvaluatedPrediction>, CommandError> {
        self.read_evaluated(league_id, kind)
            .map_err(|_| CommandError::internal("Die Modellgüte konnte nicht gelesen werden."))
    }

    fn read_evaluated(
        &self,
        league_id: &str,
        kind: PredictionKind,
    ) -> rusqlite::Result<Vec<EvaluatedPrediction>> {
        let (backtest, limit) = match kind {
            PredictionKind::Live => (false, RECENT_LIVE_PREDICTIONS),
            PredictionKind::Backtest => (true, -1),
        };
        self.conn
            .prepare(
                "SELECT actual_delta,absolute_error,signed_error,direction_hit,confidence,low_delta,high_delta
                 FROM vnext_market_value_predictions p
                 JOIN vnext_prediction_runs r ON r.id=p.run_id
                 WHERE p.league_id=?1 AND p.evaluated_at IS NOT NULL
                   AND r.model_name=?2 AND r.model_version=?3
                   AND (p.run_id LIKE 'backfill:%')=?4
                 ORDER BY p.target_date DESC LIMIT ?5",
            )?
            .query_map(params![league_id, MODEL_NAME, MODEL_VERSION, backtest, limit], |row| {
                Ok(EvaluatedPrediction {
                    actual_delta: row.get(0)?,
                    absolute_error: row.get(1)?,
                    signed_error: row.get(2)?,
                    direction_hit: row.get(3)?,
                    confidence: row.get(4)?,
                    low_delta: row.get(5)?,
                    high_delta: row.get(6)?,
                })
            })?
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::migrated;
    use super::*;

    #[test]
    fn past_predictions_are_compared_with_the_reached_value() {
        let mut db = migrated();
        db.connection()
            .execute_batch(
                "INSERT INTO market_values(player_id,value,recorded_at,snapshot_date,source)
                 VALUES('p1',1080000,'2026-10-20 22:00:00','2026-10-20','test');",
            )
            .expect("history");
        let prediction = |player_id: &str| PredictionOutput {
            player_id: player_id.into(),
            delta: Some(100_000),
            expected_value: Some(1_100_000),
            low_delta: Some(50_000),
            high_delta: Some(150_000),
            confidence: "MITTEL".into(),
            sample_count: 20,
            history_days: 5,
            baseline_delta: Some(90_000),
            method: "test".into(),
        };
        db.save_predictions("L", "2026-10-20", &[prediction("p1"), prediction("p2")])
            .expect("save");
        db.evaluate_pending_predictions("L").expect("evaluate");

        let rows = db
            .evaluated_predictions("L", PredictionKind::Live)
            .expect("read");
        assert_eq!(rows.len(), 1, "p2 has no value for that day yet");
        assert_eq!(rows[0].actual_delta, 80_000);
        assert_eq!(rows[0].signed_error, 20_000);
        assert!(rows[0].direction_hit);
        assert!(db
            .evaluated_predictions("L", PredictionKind::Backtest)
            .expect("read")
            .is_empty());
    }

    #[test]
    fn report_counts_real_forecasts_and_ignores_backtests() {
        let db = migrated();
        for (run, player, day, baseline, predicted, actual) in [
            ("live:1", "1", "2026-12-21", Some(100), 120, 150),
            ("live:1", "2", "2026-12-21", None, 50, -10),
            ("live:0", "1", "2026-12-20", Some(80), 90, 90),
            ("backfill:0", "1", "2026-12-21", Some(1), 1, -999),
        ] {
            let error: i64 = predicted - actual;
            db.conn
                .execute(
                    "INSERT OR IGNORE INTO vnext_prediction_runs(id,league_id,model_name,model_version,target_date,created_at)
                     VALUES(?1,'L','m',?2,?3,datetime('now'))",
                    rusqlite::params![run, MODEL_VERSION, day],
                )
                .expect("run");
            db.conn
                .execute(
                    "INSERT INTO vnext_market_value_predictions(
                       run_id,league_id,player_id,target_date,predicted_at,baseline_value,baseline_delta,
                       predicted_delta,expected_value,low_delta,high_delta,confidence,sample_count,history_days,method,
                       actual_value,actual_delta,absolute_error,signed_error,direction_hit,evaluated_at)
                     VALUES(?1,'L',?2,?3,datetime('now'),1000,?4,?5,1000,0,0,'HOCH',1,1,'t',1000,?6,?7,?8,?9,datetime('now'))",
                    rusqlite::params![
                        run,
                        player,
                        day,
                        baseline,
                        predicted,
                        actual,
                        error.abs(),
                        error,
                        predicted.signum() == actual.signum()
                    ],
                )
                .expect("prediction");
        }

        let report = db.prediction_report("L").expect("report");
        assert_eq!(report.days.len(), 2);
        let newest = &report.days[0];
        assert_eq!(newest.date, "2026-12-21");
        assert_eq!((newest.player_count, newest.direction_hits), (2, 1));
        assert_eq!(newest.mean_error, 45.0);
        assert_eq!(newest.baseline_mean_error, Some(50.0));
        assert_eq!(newest.compared_mean_error, Some(30.0));
        assert_eq!(newest.baseline_count, 1);
        let names: Vec<_> = report.latest.iter().map(|row| row.name.as_str()).collect();
        assert_eq!(names, ["Spieler 1", "Spieler 2"]);
        assert!(db
            .prediction_report("other")
            .expect("empty")
            .days
            .is_empty());
    }
}
