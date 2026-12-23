//! The calculation: the last step continues, corrected by how similar steps in
//! the past went on.

use std::collections::{BTreeMap, HashMap};

use super::{
    BacktestPrediction, EvaluatedPrediction, HistoricalSample, PredictionOutput, PredictionQuality,
};
use crate::db::ChangeHistory;

const METHOD: &str = "24h persistence + historical calibration";
const METHOD_SCALED: &str =
    "24h persistence + historical calibration + empirical interval calibration";
const MIN_RADIUS: i64 = 25_000;
const DEFAULT_RADIUS: i64 = 75_000;
/// Fewer comparisons than this say nothing reliable about the forecast.
pub const MIN_EVALUATED: usize = 100;

pub struct Model {
    by_direction: HashMap<i64, Vec<HistoricalSample>>,
    interval_scale: f64,
}

impl Model {
    pub fn new(samples: Vec<HistoricalSample>, interval_scale: f64) -> Self {
        let mut by_direction: HashMap<i64, Vec<HistoricalSample>> = HashMap::new();
        for sample in samples {
            by_direction
                .entry(sample.change.signum())
                .or_default()
                .push(sample);
        }
        Self {
            by_direction,
            interval_scale,
        }
    }

    pub fn predict(
        &self,
        player_id: &str,
        market_value: i64,
        live_change: Option<i64>,
        history: &ChangeHistory,
    ) -> PredictionOutput {
        let Some(latest) = live_change.or_else(|| history.recent_changes.first().copied()) else {
            return no_prediction(player_id, history.days);
        };

        let analogs = self.analogs(latest, market_value);
        let mut errors: Vec<i64> = analogs.iter().map(|sample| sample.error).collect();
        let prediction = calibrated(latest, median(&mut errors).unwrap_or(0));

        let base_radius = if analogs.is_empty() {
            DEFAULT_RADIUS.max(share_of(latest, 0.60))
        } else {
            let mut deviations: Vec<i64> = errors.iter().map(|error| error.abs()).collect();
            percentile(&mut deviations, 0.80)
        };
        let radius = (base_radius.max(MIN_RADIUS) as f64 * self.interval_scale).round() as i64;

        let same_direction = history
            .recent_changes
            .iter()
            .filter(|change| change.signum() == latest.signum())
            .count();
        PredictionOutput {
            player_id: player_id.to_owned(),
            delta: Some(prediction),
            expected_value: Some(market_value.saturating_add(prediction).max(0)),
            low_delta: Some(prediction.saturating_sub(radius)),
            high_delta: Some(prediction.saturating_add(radius)),
            confidence: confidence(
                live_change.is_some(),
                history.days,
                analogs.len(),
                same_direction,
                relative_radius(radius, prediction),
            )
            .to_owned(),
            sample_count: analogs.len(),
            history_days: history.days,
            baseline_delta: Some(latest),
            method: if self.interval_scale > 1.01 {
                METHOD_SCALED
            } else {
                METHOD
            }
            .to_owned(),
        }
    }

    /// Past steps of similar size, preferably of similarly valuable players.
    fn analogs(&self, change: i64, market_value: i64) -> Vec<&HistoricalSample> {
        let samples = self
            .by_direction
            .get(&change.signum())
            .map(Vec::as_slice)
            .unwrap_or_default();
        let size = change.abs().max(1) as f64;
        let similar_size = |sample: &HistoricalSample, low: f64, high: f64| {
            (size * low..=size * high).contains(&(sample.change.abs() as f64))
        };
        let value = market_value as f64;
        let close: Vec<_> = samples
            .iter()
            .filter(|sample| {
                similar_size(sample, 0.50, 1.50)
                    && (value * 0.40..=value * 2.50).contains(&(sample.market_value as f64))
            })
            .collect();
        if close.len() >= 20 {
            return close;
        }
        samples
            .iter()
            .filter(|sample| similar_size(sample, 0.40, 1.80))
            .collect()
    }
}

fn no_prediction(player_id: &str, history_days: usize) -> PredictionOutput {
    PredictionOutput {
        player_id: player_id.to_owned(),
        delta: None,
        expected_value: None,
        low_delta: None,
        high_delta: None,
        confidence: "UNSICHER".to_owned(),
        sample_count: 0,
        history_days,
        baseline_delta: None,
        method: METHOD.to_owned(),
    }
}

fn confidence(
    live: bool,
    history_days: usize,
    samples: usize,
    same_direction: usize,
    relative_radius: f64,
) -> &'static str {
    if live && history_days >= 4 && samples >= 50 && same_direction >= 2 && relative_radius <= 0.85
    {
        "HOCH"
    } else if (live && samples >= 20 && relative_radius <= 1.35)
        || (history_days >= 4 && samples >= 12 && relative_radius <= 1.60)
    {
        "MITTEL"
    } else {
        "UNSICHER"
    }
}

/// Moves the last change by the usual error, but only within limits.
fn calibrated(change: i64, usual_error: i64) -> i64 {
    let cap = MIN_RADIUS.max(share_of(change, 0.20));
    change.saturating_add(usual_error.clamp(-cap, cap))
}

fn share_of(change: i64, share: f64) -> i64 {
    (change.abs().max(1) as f64 * share).round() as i64
}

fn relative_radius(radius: i64, prediction: i64) -> f64 {
    radius as f64 / prediction.abs().max(50_000) as f64
}

/// Widens the interval when past intervals contained too few outcomes.
pub fn interval_scale(quality: &PredictionQuality) -> f64 {
    match quality.interval_coverage {
        Some(coverage)
            if !quality.from_backtest
                && quality.evaluated_count >= MIN_EVALUATED
                && coverage < 0.78 =>
        {
            (0.80 / coverage.max(0.50)).clamp(1.0, 1.40)
        }
        _ => 1.0,
    }
}

pub fn quality(rows: &[EvaluatedPrediction]) -> PredictionQuality {
    if rows.is_empty() {
        return PredictionQuality::default();
    }
    let mut errors: Vec<i64> = rows.iter().map(|row| row.absolute_error).collect();
    let intervals: Vec<bool> = rows
        .iter()
        .filter_map(|row| Some((row.low_delta?..=row.high_delta?).contains(&row.actual_delta)))
        .collect();
    let confident: Vec<bool> = rows
        .iter()
        .filter(|row| row.confidence.as_deref() == Some("HOCH"))
        .map(|row| row.direction_hit)
        .collect();
    let mean = |value: fn(&EvaluatedPrediction) -> i64| {
        rows.iter().map(|row| value(row) as f64).sum::<f64>() / rows.len() as f64
    };

    PredictionQuality {
        from_backtest: false,
        evaluated_count: rows.len(),
        direction_hit_rate: hit_rate(rows.iter().map(|row| row.direction_hit)),
        mae: Some(mean(|row| row.absolute_error)),
        median_abs_error: median(&mut errors),
        within_100k_rate: hit_rate(rows.iter().map(|row| row.absolute_error <= 100_000)),
        bias: Some(mean(|row| row.signed_error)),
        interval_coverage: hit_rate(intervals.into_iter()),
        high_confidence_hit_rate: hit_rate(confident.iter().copied()),
        high_confidence_count: confident.len(),
    }
}

fn hit_rate(hits: impl ExactSizeIterator<Item = bool>) -> Option<f64> {
    let total = hits.len();
    (total > 0).then(|| hits.filter(|hit| *hit).count() as f64 / total as f64)
}

/// Predicts every past day using only what was known before that day.
pub fn walk_forward(samples: Vec<HistoricalSample>) -> Vec<(String, Vec<BacktestPrediction>)> {
    let mut by_day: BTreeMap<String, Vec<HistoricalSample>> = BTreeMap::new();
    for sample in samples {
        by_day
            .entry(sample.sample_date.clone())
            .or_default()
            .push(sample);
    }

    let mut similar: HashMap<(i64, i64, i64), RunningErrors> = HashMap::new();
    let mut by_direction: HashMap<i64, RunningErrors> = HashMap::new();
    let mut days = Vec::with_capacity(by_day.len());
    for (day, samples) in by_day {
        let predictions = samples
            .iter()
            .filter_map(|sample| {
                let known = similar
                    .get(&similarity(sample))
                    .filter(|errors| errors.count >= 20)
                    .or_else(|| by_direction.get(&sample.change.signum()))?;
                (known.count >= 12).then(|| backtest(sample, known))
            })
            .collect();
        // Learn a day only after all its predictions were made. This is what
        // keeps future data out of the test.
        for sample in &samples {
            similar
                .entry(similarity(sample))
                .or_default()
                .add(sample.error);
            by_direction
                .entry(sample.change.signum())
                .or_default()
                .add(sample.error);
        }
        days.push((day, predictions));
    }
    days
}

fn backtest(sample: &HistoricalSample, known: &RunningErrors) -> BacktestPrediction {
    let predicted_delta = calibrated(sample.change, known.mean());
    let radius = known.radius();
    BacktestPrediction {
        player_id: sample.player_id.clone(),
        baseline_value: sample.market_value,
        baseline_delta: sample.change,
        predicted_delta,
        low_delta: predicted_delta.saturating_sub(radius),
        high_delta: predicted_delta.saturating_add(radius),
        confidence: if known.count >= 75 && relative_radius(radius, predicted_delta) <= 0.9 {
            "HOCH"
        } else if known.count >= 30 {
            "MITTEL"
        } else {
            "UNSICHER"
        },
        sample_count: known.count,
        actual_delta: sample.change.saturating_add(sample.error),
    }
}

fn similarity(sample: &HistoricalSample) -> (i64, i64, i64) {
    (
        sample.change.signum(),
        (sample.change.abs() / 100_000).min(40),
        (sample.market_value / 5_000_000).min(40),
    )
}

#[derive(Debug, Clone, Copy, Default)]
struct RunningErrors {
    count: usize,
    sum: i128,
    absolute_sum: i128,
}

impl RunningErrors {
    fn add(&mut self, error: i64) {
        self.count += 1;
        self.sum += i128::from(error);
        self.absolute_sum += i128::from(error).abs();
    }

    fn mean(&self) -> i64 {
        (self.sum / self.count.max(1) as i128) as i64
    }

    /// Cheap stand-in for the percentile of the live model: the test over the
    /// whole history has to stay linear.
    fn radius(&self) -> i64 {
        let mean = self.absolute_sum as f64 / self.count.max(1) as f64;
        ((mean * 1.35).round() as i64).max(MIN_RADIUS)
    }
}

fn median(values: &mut [i64]) -> Option<i64> {
    if values.is_empty() {
        return None;
    }
    values.sort_unstable();
    let mid = values.len() / 2;
    if values.len() % 2 == 1 {
        Some(values[mid])
    } else {
        Some(((values[mid - 1] as i128 + values[mid] as i128) / 2) as i64)
    }
}

fn percentile(values: &mut [i64], q: f64) -> i64 {
    if values.is_empty() {
        return 0;
    }
    values.sort_unstable();
    if values.len() == 1 {
        return values[0];
    }
    let pos = q.clamp(0.0, 1.0) * (values.len() - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = (lo + 1).min(values.len() - 1);
    let frac = pos - lo as f64;
    (values[lo] as f64 * (1.0 - frac) + values[hi] as f64 * frac).round() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(day: u32, change: i64, error: i64) -> HistoricalSample {
        HistoricalSample {
            player_id: "p1".into(),
            sample_date: format!("2026-10-{day:02}"),
            market_value: 10_000_000,
            change,
            error,
        }
    }

    #[test]
    fn continues_the_last_step_with_the_usual_correction() {
        let model = Model::new(
            (1..=25).map(|day| sample(day, 100_000, -10_000)).collect(),
            1.0,
        );
        let history = ChangeHistory {
            days: 10,
            recent_changes: vec![100_000, 90_000, 80_000],
        };
        let output = model.predict("p1", 10_000_000, Some(100_000), &history);
        assert_eq!(output.delta, Some(90_000));
        assert_eq!(output.expected_value, Some(10_090_000));
        assert_eq!(output.low_delta, Some(65_000));
        assert_eq!(output.confidence, "MITTEL");
    }

    #[test]
    fn gives_no_number_without_any_known_step() {
        let output =
            Model::new(Vec::new(), 1.0).predict("p1", 1_000_000, None, &ChangeHistory::default());
        assert_eq!(output.delta, None);
        assert_eq!(output.confidence, "UNSICHER");
    }

    #[test]
    fn backtest_never_uses_the_day_it_predicts() {
        let mut samples = vec![sample(2, 100_000, 5_000); 12];
        samples.extend(vec![sample(1, 100_000, -20_000); 12]);
        let days = walk_forward(samples);
        assert!(
            days[0].1.is_empty(),
            "nothing is known before the first day"
        );
        assert_eq!(days[1].1.len(), 12);
        assert_eq!(days[1].1[0].predicted_delta, 80_000);
        assert_eq!(days[1].1[0].actual_delta, 105_000);
    }

    #[test]
    fn widens_intervals_that_were_too_narrow() {
        let with = |interval_coverage, evaluated_count| {
            interval_scale(&PredictionQuality {
                interval_coverage,
                evaluated_count,
                ..Default::default()
            })
        };
        assert_eq!(with(Some(0.40), 200), 1.40);
        assert_eq!(with(Some(0.40), 50), 1.0);
        assert_eq!(with(Some(0.90), 200), 1.0);
        assert_eq!(with(None, 200), 1.0);
        assert_eq!(
            interval_scale(&PredictionQuality {
                from_backtest: true,
                interval_coverage: Some(0.40),
                evaluated_count: 200,
                ..Default::default()
            }),
            1.0
        );
    }
}
