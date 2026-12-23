//! Forecast of the market value step at the next 22:00 refresh.
//!
//! `model` holds the calculation, `db::predictions` the storage; this file
//! connects both and exposes the commands.

use serde::{Deserialize, Serialize};

use crate::{
    clock::BerlinTime,
    db::{KickTrackDatabase, PredictionKind},
    kickbase::{error::CommandError, validation::api_id},
};

mod model;

pub const MODEL_NAME: &str = "24h-persistence-calibration";
pub const MODEL_VERSION: &str = "rust-v2-historical";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PredictionInput {
    pub player_id: String,
    pub market_value: Option<i64>,
    pub market_value_change_24h: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PredictionOutput {
    pub player_id: String,
    pub delta: Option<i64>,
    pub expected_value: Option<i64>,
    pub low_delta: Option<i64>,
    pub high_delta: Option<i64>,
    pub confidence: String,
    pub sample_count: usize,
    pub history_days: usize,
    pub baseline_delta: Option<i64>,
    pub method: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PredictionQuality {
    /// True while there are too few real forecasts and the backtest stands in.
    pub from_backtest: bool,
    pub evaluated_count: usize,
    pub direction_hit_rate: Option<f64>,
    pub mae: Option<f64>,
    pub median_abs_error: Option<i64>,
    pub within_100k_rate: Option<f64>,
    pub bias: Option<f64>,
    pub interval_coverage: Option<f64>,
    pub high_confidence_hit_rate: Option<f64>,
    pub high_confidence_count: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PredictionBatch {
    pub target_date: String,
    pub model_name: String,
    pub model_version: String,
    pub predictions: Vec<PredictionOutput>,
    pub quality: PredictionQuality,
}

/// A market value step with the one before it, taken from the history.
#[derive(Debug, Clone)]
pub struct HistoricalSample {
    pub player_id: String,
    pub sample_date: String,
    pub market_value: i64,
    /// Change on the sample day.
    pub change: i64,
    /// How far the next change differed from it.
    pub error: i64,
}

/// What was predicted for a past day and what happened.
#[derive(Debug, Clone)]
pub struct EvaluatedPrediction {
    pub actual_delta: i64,
    pub absolute_error: i64,
    pub signed_error: i64,
    pub direction_hit: bool,
    pub confidence: Option<String>,
    pub low_delta: Option<i64>,
    pub high_delta: Option<i64>,
}

/// One prediction of the walk-forward test, already compared with the outcome.
#[derive(Debug, Clone)]
pub struct BacktestPrediction {
    pub player_id: String,
    pub baseline_value: i64,
    pub baseline_delta: i64,
    pub predicted_delta: i64,
    pub low_delta: i64,
    pub high_delta: i64,
    pub confidence: &'static str,
    pub sample_count: usize,
    pub actual_delta: i64,
}

/// Comparison of a predicted with an actual change.
pub struct PredictionError {
    pub signed: i64,
    pub absolute: i64,
    pub direction_hit: bool,
}

impl PredictionError {
    pub fn of(predicted_delta: i64, actual_delta: i64) -> Self {
        let signed = predicted_delta.saturating_sub(actual_delta);
        Self {
            signed,
            absolute: signed.saturating_abs(),
            direction_hit: predicted_delta.signum() == actual_delta.signum(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoricalModelSummary {
    pub model_version: String,
    pub historical_samples: usize,
    pub evaluated_samples: usize,
    pub direction_hit_rate: Option<f64>,
    pub mae: Option<f64>,
    pub interval_coverage: Option<f64>,
}

#[tauri::command]
pub async fn rebuild_historical_models(
    league_id: String,
) -> Result<HistoricalModelSummary, CommandError> {
    let league_id = api_id(&league_id, "Liga-ID")?;
    tauri::async_runtime::spawn_blocking(move || {
        rebuild_backtest(&mut KickTrackDatabase::open_default()?, &league_id)
    })
    .await
    .map_err(|_| {
        CommandError::internal("Das historische Modelltraining konnte nicht abgeschlossen werden.")
    })?
}

#[tauri::command]
pub async fn mv_predictions(
    league_id: String,
    mut inputs: Vec<PredictionInput>,
) -> Result<PredictionBatch, CommandError> {
    let league_id = api_id(&league_id, "Liga-ID")?;
    if inputs.len() > 250 {
        return Err(CommandError::http(
            400,
            "Zu viele Spieler für eine Prognoseabfrage.",
        ));
    }
    for input in &mut inputs {
        input.player_id = api_id(&input.player_id, "Spieler-ID")?;
    }

    tauri::async_runtime::spawn_blocking(move || {
        predict(&mut KickTrackDatabase::open_default()?, &league_id, &inputs)
    })
    .await
    .map_err(|_| CommandError::internal("Die Marktwertprognose konnte nicht berechnet werden."))?
}

/// Real forecasts of one evening compared with the market values that followed.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PredictionDay {
    pub date: String,
    pub player_count: i64,
    pub direction_hits: i64,
    pub mean_error: f64,
    /// Error of the simple guess that the last step repeats itself. Only over
    /// `baseline_count` players, together with the forecast error for them.
    pub baseline_mean_error: Option<f64>,
    pub compared_mean_error: Option<f64>,
    pub baseline_count: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PredictionResult {
    pub player_id: String,
    pub name: String,
    pub predicted_delta: i64,
    pub actual_delta: i64,
    pub direction_hit: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PredictionReport {
    /// Newest day first.
    pub days: Vec<PredictionDay>,
    /// All players of the newest day, largest real step first.
    pub latest: Vec<PredictionResult>,
}

#[tauri::command]
pub async fn prediction_report(league_id: String) -> Result<PredictionReport, CommandError> {
    let league_id = api_id(&league_id, "Liga-ID")?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut db = KickTrackDatabase::open_default()?;
        db.evaluate_pending_predictions(&league_id)?;
        db.prediction_report(&league_id)
    })
    .await
    .map_err(|_| CommandError::internal("Die Prognose-Bilanz konnte nicht erstellt werden."))?
}

fn predict(
    db: &mut KickTrackDatabase,
    league_id: &str,
    inputs: &[PredictionInput],
) -> Result<PredictionBatch, CommandError> {
    db.evaluate_pending_predictions(league_id)?;

    let target_date = BerlinTime::now().next_refresh_day();
    let interval_scale = model::interval_scale(&quality(db, league_id)?);
    let model = model::Model::new(db.historical_samples()?, interval_scale);

    let mut predictions = Vec::with_capacity(inputs.len());
    for input in inputs {
        let Some(market_value) = input.market_value.filter(|value| *value > 0) else {
            continue;
        };
        let history = db.player_change_history(&input.player_id)?;
        predictions.push(model.predict(
            &input.player_id,
            market_value,
            input.market_value_change_24h,
            &history,
        ));
    }

    db.save_predictions(league_id, &target_date, &predictions)?;
    Ok(PredictionBatch {
        target_date,
        model_name: MODEL_NAME.to_owned(),
        model_version: MODEL_VERSION.to_owned(),
        predictions,
        quality: quality(db, league_id)?,
    })
}

/// Tests the model on the stored history, day by day and without looking ahead.
fn rebuild_backtest(
    db: &mut KickTrackDatabase,
    league_id: &str,
) -> Result<HistoricalModelSummary, CommandError> {
    let samples = db.historical_samples()?;
    let historical_samples = samples.len();
    let days = model::walk_forward(samples);
    let evaluated_samples = days.iter().map(|(_, rows)| rows.len()).sum();
    db.replace_backtest(league_id, &days)?;

    let quality = model::quality(&db.evaluated_predictions(league_id, PredictionKind::Backtest)?);
    Ok(HistoricalModelSummary {
        model_version: MODEL_VERSION.to_owned(),
        historical_samples,
        evaluated_samples,
        direction_hit_rate: quality.direction_hit_rate,
        mae: quality.mae,
        interval_coverage: quality.interval_coverage,
    })
}

/// How good recent real forecasts were. The backtest calculates its interval
/// differently and covers far more players, so the two are never mixed.
fn quality(db: &KickTrackDatabase, league_id: &str) -> Result<PredictionQuality, CommandError> {
    let live = db.evaluated_predictions(league_id, PredictionKind::Live)?;
    if live.len() >= model::MIN_EVALUATED {
        return Ok(model::quality(&live));
    }
    let backtest = db.evaluated_predictions(league_id, PredictionKind::Backtest)?;
    Ok(PredictionQuality {
        from_backtest: true,
        ..model::quality(&backtest)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::tests::migrated;

    /// Saves forecasts of +100 for past days on which the value rose by `actual`.
    fn save_live(db: &mut KickTrackDatabase, day: &str, players: usize, actual: i64) {
        let ids: Vec<String> = (0..players).map(|id| id.to_string()).collect();
        let values: Vec<_> = ids
            .iter()
            .map(|id| (id.clone(), vec![(day.to_owned(), 1_000 + actual)]))
            .collect();
        db.save_remote_market_value_histories(&values)
            .expect("values");
        let predictions: Vec<_> = ids
            .into_iter()
            .map(|player_id| PredictionOutput {
                player_id,
                delta: Some(100),
                expected_value: Some(1_100),
                low_delta: Some(90),
                high_delta: Some(110),
                confidence: "MITTEL".into(),
                sample_count: 20,
                history_days: 5,
                baseline_delta: Some(100),
                method: "test".into(),
            })
            .collect();
        db.save_predictions("L", day, &predictions).expect("save");
        db.evaluate_pending_predictions("L").expect("evaluate");
    }

    #[test]
    fn real_forecasts_replace_the_backtest_as_soon_as_there_are_enough() {
        let mut db = migrated();
        let backtest = (0..500)
            .map(|id| BacktestPrediction {
                player_id: id.to_string(),
                baseline_value: 1_000,
                baseline_delta: 100,
                predicted_delta: 100,
                low_delta: 0,
                high_delta: 200,
                confidence: "HOCH",
                sample_count: 20,
                actual_delta: 100,
            })
            .collect();
        db.replace_backtest("L", &[("2026-10-01".into(), backtest)])
            .expect("backtest");

        save_live(&mut db, "2026-10-02", 99, 500);
        let before = quality(&db, "L").expect("quality");
        assert!(before.from_backtest);
        assert_eq!(before.evaluated_count, 500);
        assert_eq!(model::interval_scale(&before), 1.0);

        save_live(&mut db, "2026-10-03", 100, 500);
        let after = quality(&db, "L").expect("quality");
        assert!(!after.from_backtest);
        assert_eq!(after.evaluated_count, 199);
        assert_eq!(after.interval_coverage, Some(0.0));
        assert_eq!(model::interval_scale(&after), 1.4);

        // Only the newest thousand count, so an old bad phase is forgotten.
        save_live(&mut db, "2026-10-04", 1_000, 100);
        let recent = quality(&db, "L").expect("quality");
        assert_eq!(recent.evaluated_count, 1_000);
        assert_eq!(recent.interval_coverage, Some(1.0));
    }
}
