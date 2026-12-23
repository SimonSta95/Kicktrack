//! What the other managers of a league paid compared with the market value.

use serde::{Deserialize, Serialize};

use crate::{
    db::KickTrackDatabase,
    kickbase::{error::CommandError, validation::api_id},
};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaguePricePlayerInput {
    pub player_id: String,
    pub market_value: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaguePurchaseExample {
    pub player_id: String,
    pub player_name: String,
    pub transferred_at: String,
    pub market_value: i64,
    pub price: i64,
    pub premium_pct: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaguePurchasePriceStat {
    pub player_id: String,
    pub sample_count: usize,
    pub segment_sample_count: usize,
    pub used_segment: bool,
    pub median_premium_pct: Option<f64>,
    pub average_premium_pct: Option<f64>,
    pub p25_premium_pct: Option<f64>,
    pub p75_premium_pct: Option<f64>,
    pub typical_price: Option<i64>,
    pub typical_price_low: Option<i64>,
    pub typical_price_high: Option<i64>,
    pub examples: Vec<LeaguePurchaseExample>,
}

#[derive(Debug, Clone)]
struct PurchaseSample {
    player_id: String,
    player_name: String,
    transferred_at: String,
    market_value: i64,
    price: i64,
    premium_pct: f64,
    weight: f64,
}

#[tauri::command]
pub fn league_purchase_price_stats(
    league_id: String,
    mut players: Vec<LeaguePricePlayerInput>,
) -> Result<Vec<LeaguePurchasePriceStat>, CommandError> {
    let league_id = api_id(&league_id, "Liga-ID")?;
    if players.len() > 250 {
        return Err(CommandError::http(
            400,
            "Zu viele Spieler für eine Preisabfrage.",
        ));
    }
    for player in &mut players {
        player.player_id = api_id(&player.player_id, "Spieler-ID")?;
    }

    price_stats(&KickTrackDatabase::open_default()?, &league_id, players)
}

fn price_stats(
    db: &KickTrackDatabase,
    league_id: &str,
    players: Vec<LeaguePricePlayerInput>,
) -> Result<Vec<LeaguePurchasePriceStat>, CommandError> {
    let own_manager_id = db.self_manager_id(league_id)?;
    let events = db.league_buy_events(league_id)?;
    let mut samples = Vec::new();

    for event in events {
        if own_manager_id.as_deref() == Some(event.manager_id.as_str()) {
            continue;
        }
        let Some(market_value) =
            db.market_value_on_or_before(&event.player_id, &event.transferred_at)?
        else {
            continue;
        };
        if market_value <= 0 || event.price <= 0 {
            continue;
        }
        let premium_pct = (event.price as f64 / market_value as f64 - 1.0) * 100.0;
        // Only discard obviously corrupt/mismatched historical rows. Negative premiums
        // remain valid historical evidence; this is not a "must be above MW" assumption.
        if !(-50.0..=200.0).contains(&premium_pct) {
            continue;
        }
        let age_days = db
            .days_between(&event.transferred_at, None)?
            .unwrap_or(9999)
            .max(0);
        let weight = recency_weight(age_days);
        samples.push(PurchaseSample {
            player_id: event.player_id,
            player_name: event.player_name,
            transferred_at: event.transferred_at,
            market_value,
            price: event.price,
            premium_pct,
            weight,
        });
    }

    samples.sort_by(|a, b| b.transferred_at.cmp(&a.transferred_at));

    let mut result = Vec::with_capacity(players.len());
    for input in players {
        let current_market_value = input.market_value.filter(|value| *value > 0);
        let segment: Vec<&PurchaseSample> = match current_market_value {
            Some(value) => {
                let bucket = market_value_bucket(value);
                samples
                    .iter()
                    .filter(|sample| market_value_bucket(sample.market_value) == bucket)
                    .collect()
            }
            None => Vec::new(),
        };
        let used_segment = segment.len() >= 5;
        let selected: Vec<&PurchaseSample> = if used_segment {
            segment.clone()
        } else {
            samples.iter().collect()
        };
        let mut weighted: Vec<(f64, f64)> = selected
            .iter()
            .map(|sample| (sample.premium_pct, sample.weight))
            .collect();
        weighted.sort_by(|a, b| a.0.total_cmp(&b.0));
        let median = weighted_quantile(&weighted, 0.50);
        let weight_sum = weighted.iter().map(|(_, w)| *w).sum::<f64>();
        let average = if weight_sum <= 0.0 {
            None
        } else {
            Some(weighted.iter().map(|(v, w)| v * w).sum::<f64>() / weight_sum)
        };
        let p25 = weighted_quantile(&weighted, 0.25);
        let p75 = weighted_quantile(&weighted, 0.75);
        let typical_price = current_market_value
            .zip(median)
            .map(|(value, premium)| ((value as f64) * (1.0 + premium / 100.0)).round() as i64);
        let typical_price_low = current_market_value
            .zip(p25)
            .map(|(value, premium)| ((value as f64) * (1.0 + premium / 100.0)).round() as i64);
        let typical_price_high = current_market_value
            .zip(p75)
            .map(|(value, premium)| ((value as f64) * (1.0 + premium / 100.0)).round() as i64);
        let examples = selected
            .iter()
            .take(5)
            .map(|sample| LeaguePurchaseExample {
                player_id: sample.player_id.clone(),
                player_name: sample.player_name.clone(),
                transferred_at: sample.transferred_at.clone(),
                market_value: sample.market_value,
                price: sample.price,
                premium_pct: sample.premium_pct,
            })
            .collect();

        result.push(LeaguePurchasePriceStat {
            player_id: input.player_id,
            sample_count: selected.len(),
            segment_sample_count: segment.len(),
            used_segment,
            median_premium_pct: median,
            average_premium_pct: average,
            p25_premium_pct: p25,
            p75_premium_pct: p75,
            typical_price,
            typical_price_low,
            typical_price_high,
            examples,
        });
    }

    #[cfg(debug_assertions)]
    crate::kt_debug!(
        "[KickTrack][DEBUG][league-price] league={} buys={} market_players={}",
        league_id,
        samples.len(),
        result.len()
    );

    Ok(result)
}

fn recency_weight(age_days: i64) -> f64 {
    match age_days {
        0..=30 => 1.0,
        31..=90 => 0.75,
        91..=180 => 0.50,
        _ => 0.25,
    }
}

fn weighted_quantile(sorted: &[(f64, f64)], q: f64) -> Option<f64> {
    if sorted.is_empty() {
        return None;
    }
    let total = sorted
        .iter()
        .map(|(_, weight)| weight.max(0.0))
        .sum::<f64>();
    if total <= 0.0 {
        return None;
    }
    let threshold = total * q.clamp(0.0, 1.0);
    let mut cumulative = 0.0;
    for (value, weight) in sorted {
        cumulative += weight.max(0.0);
        if cumulative >= threshold {
            return Some(*value);
        }
    }
    sorted.last().map(|(value, _)| *value)
}

fn market_value_bucket(value: i64) -> u8 {
    match value {
        ..=1_999_999 => 0,
        2_000_000..=4_999_999 => 1,
        5_000_000..=9_999_999 => 2,
        10_000_000..=19_999_999 => 3,
        _ => 4,
    }
}
