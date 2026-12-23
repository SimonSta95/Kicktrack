use std::collections::{HashMap, VecDeque};

use serde::Serialize;
use serde_json::Value;
use tauri::State;

use crate::{
    db::{KickTrackDatabase, TransferEventRow},
    kickbase::{
        error::CommandError,
        json::{integer_value, list_items, string_value},
        league::{mark_own_manager, parse_league_managers},
        validation::api_id,
    },
    state::AppState,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TradingSummary {
    pub closed_trades: usize,
    pub open_trades: usize,
    pub realized_pnl: i64,
    pub average_roi_pct: Option<f64>,
    pub timed_sales: usize,
    pub good_exits: usize,
    pub early_exits: usize,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TradeCycle {
    pub cycle_type: String,
    pub player_id: String,
    pub player_name: String,
    pub team_id: Option<String>,
    pub club_name: Option<String>,
    pub buy_date: Option<String>,
    pub sell_date: Option<String>,
    pub buy_price: Option<i64>,
    pub sell_price: Option<i64>,
    pub current_market_value: Option<i64>,
    pub market_value_at_sale: Option<i64>,
    pub pnl: Option<i64>,
    pub roi_pct: Option<f64>,
    pub holding_days: Option<i64>,
    pub post_3d_pct: Option<f64>,
    pub post_7d_pct: Option<f64>,
    pub exit_verdict: String,
    pub verdict: String,
    pub sort_date: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TradingAnalysisResponse {
    pub summary: TradingSummary,
    pub trades: Vec<TradeCycle>,
}

#[tauri::command]
pub async fn trading_analysis(
    league_id: String,
    state: State<'_, AppState>,
) -> Result<TradingAnalysisResponse, CommandError> {
    let league_id = api_id(&league_id, "Liga-ID")?;
    let manager_id = own_manager_id(&state, &league_id).await?.ok_or_else(|| {
        CommandError::internal(
            "Der eigene Manager konnte für die Transferanalyse nicht bestimmt werden.",
        )
    })?;
    let manager_id = api_id(&manager_id, "Manager-ID")?;

    // Never keep rusqlite across an await. Fetch first, then reopen SQLite for
    // the short persistence/analysis phase.
    let live_events = match state.active_token().await {
        Ok(token) => match fetch_manager_transfers(&state, &token, &league_id, &manager_id).await {
            Ok(events) => Some(events),
            Err(error) => {
                #[cfg(debug_assertions)]
                crate::kt_debug!(
                    "[KickTrack][DEBUG][trading] live transfer fetch failed; using cached events: {:?}",
                    error
                );
                None
            }
        },
        Err(error) => {
            #[cfg(debug_assertions)]
            crate::kt_debug!(
                "[KickTrack][DEBUG][trading] session unavailable; using cached events: {:?}",
                error
            );
            None
        }
    };
    let mut db = KickTrackDatabase::open_default()?;
    if let Some(live_events) = live_events.as_ref() {
        db.upsert_transfer_events(live_events, "kickbase_api")?;
    }
    let events = db.transfer_events(&league_id, &manager_id)?;
    let trades = build_cycles(&db, events)?;
    let summary = summarize(&trades);

    #[cfg(debug_assertions)]
    crate::kt_debug!(
        "[KickTrack][DEBUG][trading] league={} manager={} closed={} open={} pnl={}",
        league_id,
        manager_id,
        summary.closed_trades,
        summary.open_trades,
        summary.realized_pnl
    );

    Ok(TradingAnalysisResponse { summary, trades })
}

/// Finds the signed-in manager even if the league page was never opened. Without
/// a session the stored manager is used, so cached transfers stay available.
async fn own_manager_id(
    state: &State<'_, AppState>,
    league_id: &str,
) -> Result<Option<String>, CommandError> {
    let stored = KickTrackDatabase::open_default()?.self_manager_id(league_id)?;
    let Ok(token) = state.active_token().await else {
        return Ok(stored);
    };
    let Some(own_user) = state.own_user(&token).await else {
        return Ok(stored);
    };
    if stored.is_some() && own_user.id == stored {
        return Ok(stored);
    }

    let Ok(payload) = state
        .kickbase
        .get_json(
            &token,
            &format!("/v4/leagues/{league_id}/settings/managers"),
        )
        .await
    else {
        return Ok(stored);
    };
    let mut managers = parse_league_managers(&payload, &Value::Null);
    mark_own_manager(&mut managers, Some(&own_user), None);
    let own_id = managers
        .iter()
        .find(|manager| manager.is_self)
        .map(|manager| manager.id.clone());
    if !managers.is_empty() {
        KickTrackDatabase::open_default()?.upsert_league_managers(league_id, &managers)?;
    }
    Ok(own_id)
}

async fn fetch_manager_transfers(
    state: &State<'_, AppState>,
    token: &str,
    league_id: &str,
    manager_id: &str,
) -> Result<Vec<TransferEventRow>, CommandError> {
    let mut all = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut start = 0usize;
    for _ in 0..8 {
        let suffix = if start == 0 {
            String::new()
        } else {
            format!("?start={start}")
        };
        let payload = state
            .kickbase
            .get_json(
                token,
                &format!("/v4/leagues/{league_id}/managers/{manager_id}/transfer{suffix}"),
            )
            .await?;
        let items = list_items(&payload);
        if items.is_empty() {
            break;
        }
        let mut new_count = 0;
        for item in items {
            let transfer_type = integer_value(item, &["tty"]).unwrap_or(0);
            if transfer_type != 1 && transfer_type != 2 {
                continue;
            }
            let player_id = string_value(item, &["pi"]).unwrap_or_default();
            let price = integer_value(item, &["trp"]).unwrap_or(0);
            let date = string_value(item, &["dt"]).unwrap_or_default();
            if player_id.is_empty() || date.is_empty() || price <= 0 {
                continue;
            }
            let key = format!("{player_id}|{transfer_type}|{price}|{date}");
            if !seen.insert(key) {
                continue;
            }
            new_count += 1;
            all.push(TransferEventRow {
                league_id: league_id.to_string(),
                manager_id: manager_id.to_string(),
                player_id,
                player_name: string_value(item, &["pn"]).unwrap_or_else(|| "Unbekannt".into()),
                team_id: string_value(item, &["tid"]),
                club_name: None,
                transfer_type: if transfer_type == 1 {
                    "BUY".into()
                } else {
                    "SELL".into()
                },
                price,
                transferred_at: date,
            });
        }
        if new_count == 0 || items.len() < 20 {
            break;
        }
        start += items.len();
    }
    Ok(all)
}

/// Pairs purchases and sales of each player, oldest purchase first.
fn build_cycles(
    db: &KickTrackDatabase,
    events: Vec<TransferEventRow>,
) -> Result<Vec<TradeCycle>, CommandError> {
    // Start-squad players were already owned when the recorded transfers begin.
    let history_start = events
        .iter()
        .map(|event| event.transferred_at.clone())
        .min()
        .unwrap_or_default();
    let mut grouped: HashMap<String, Vec<TransferEventRow>> = HashMap::new();
    for event in events {
        grouped
            .entry(event.player_id.clone())
            .or_default()
            .push(event);
    }

    let mut cycles = Vec::new();
    for mut events in grouped.into_values() {
        events.sort_by(|a, b| a.transferred_at.cmp(&b.transferred_at));
        let owned_before_history = events.first().is_some_and(|event| is(event, "SELL"));
        let mut buys: VecDeque<&TransferEventRow> = VecDeque::new();
        for event in &events {
            if is(event, "BUY") {
                buys.push_back(event);
            } else if is(event, "SELL") {
                let purchase = match buys.pop_front() {
                    Some(buy) => Some(Purchase::recorded(buy)),
                    None if owned_before_history => Purchase::estimated(db, event, &history_start)?,
                    None => None,
                };
                cycles.push(sale(db, event, purchase)?);
            }
        }
        for buy in buys {
            cycles.push(open_trade(db, buy)?);
        }
    }
    cycles.sort_by(|a, b| b.sort_date.cmp(&a.sort_date));
    Ok(cycles)
}

fn is(event: &TransferEventRow, transfer_type: &str) -> bool {
    event.transfer_type.eq_ignore_ascii_case(transfer_type)
}

struct Purchase {
    cycle_type: &'static str,
    date: String,
    price: i64,
    team_id: Option<String>,
    club_name: Option<String>,
}

impl Purchase {
    fn recorded(buy: &TransferEventRow) -> Self {
        Self {
            cycle_type: "CLOSED_TRADE",
            date: buy.transferred_at.clone(),
            price: buy.price,
            team_id: buy.team_id.clone(),
            club_name: buy.club_name.clone(),
        }
    }

    /// A player whose first event is a sale was owned before the recorded
    /// history. The market value at its start is the estimated purchase price.
    /// The oldest stored value would be wrong, because the market value history
    /// reaches back a full year. Without a value from that time the price stays
    /// unknown.
    fn estimated(
        db: &KickTrackDatabase,
        sale: &TransferEventRow,
        history_start: &str,
    ) -> Result<Option<Self>, CommandError> {
        let value = db.market_value_before(&sale.player_id, history_start)?;
        Ok(value.map(|(date, price)| Self {
            cycle_type: "CLOSED_START_SQUAD_TRADE",
            date,
            price,
            team_id: None,
            club_name: None,
        }))
    }
}

fn sale(
    db: &KickTrackDatabase,
    event: &TransferEventRow,
    purchase: Option<Purchase>,
) -> Result<TradeCycle, CommandError> {
    let market_value_at_sale =
        db.market_value_on_or_before(&event.player_id, &event.transferred_at)?;
    let base = market_value_at_sale.unwrap_or(event.price);
    let change_after = |days| -> Result<Option<f64>, CommandError> {
        let later = db.post_sale_market_value(&event.player_id, &event.transferred_at, days)?;
        Ok(later.and_then(|value| pct(value - base, base)))
    };
    let post_3d_pct = change_after(3)?;
    let post_7d_pct = change_after(7)?;
    let exit_verdict = exit_verdict(post_7d_pct, post_3d_pct);

    let unpaired = TradeCycle {
        cycle_type: "UNPAIRED_SALE".into(),
        sell_date: Some(event.transferred_at.clone()),
        sell_price: Some(event.price),
        market_value_at_sale,
        post_3d_pct,
        post_7d_pct,
        exit_verdict: exit_verdict.into(),
        verdict: exit_verdict.into(),
        ..TradeCycle::of(event)
    };
    let Some(purchase) = purchase else {
        return Ok(unpaired);
    };

    let pnl = event.price - purchase.price;
    let roi_pct = pct(pnl, purchase.price);
    Ok(TradeCycle {
        cycle_type: purchase.cycle_type.into(),
        team_id: unpaired.team_id.clone().or(purchase.team_id),
        club_name: unpaired.club_name.clone().or(purchase.club_name),
        holding_days: db.days_between(&purchase.date, Some(&event.transferred_at))?,
        buy_date: Some(purchase.date),
        buy_price: Some(purchase.price),
        current_market_value: current_market_value(db, &event.player_id)?,
        pnl: Some(pnl),
        roi_pct,
        verdict: trade_verdict(roi_pct, exit_verdict).into(),
        ..unpaired
    })
}

fn open_trade(db: &KickTrackDatabase, buy: &TransferEventRow) -> Result<TradeCycle, CommandError> {
    let current_market_value = current_market_value(db, &buy.player_id)?;
    let pnl = current_market_value.map(|value| value - buy.price);
    let roi_pct = pnl.and_then(|pnl| pct(pnl, buy.price));
    Ok(TradeCycle {
        cycle_type: "OPEN_TRADE".into(),
        buy_date: Some(buy.transferred_at.clone()),
        buy_price: Some(buy.price),
        current_market_value,
        pnl,
        roi_pct,
        holding_days: db.days_between(&buy.transferred_at, None)?,
        exit_verdict: "–".into(),
        verdict: live_verdict(roi_pct).into(),
        ..TradeCycle::of(buy)
    })
}

impl TradeCycle {
    /// Player and date of a transfer; everything else is still unknown.
    fn of(event: &TransferEventRow) -> Self {
        Self {
            player_id: event.player_id.clone(),
            player_name: event.player_name.clone(),
            team_id: event.team_id.clone(),
            club_name: event.club_name.clone(),
            sort_date: event.transferred_at.clone(),
            ..Self::default()
        }
    }
}

fn current_market_value(
    db: &KickTrackDatabase,
    player_id: &str,
) -> Result<Option<i64>, CommandError> {
    Ok(db.latest_market_value(player_id)?.map(|(_, value)| value))
}

fn pct(delta: i64, base: i64) -> Option<f64> {
    (base > 0).then(|| delta as f64 / base as f64 * 100.0)
}

fn exit_verdict(post_7: Option<f64>, post_3: Option<f64>) -> &'static str {
    let value = post_7.or(post_3);
    match value {
        None => "NOCH NICHT BEWERTBAR",
        Some(value) if value <= -8.0 => "TOP-ZEITPUNKT",
        Some(value) if value <= -2.5 => "GUTER ZEITPUNKT",
        Some(value) if value >= 10.0 => "DEUTLICH ZU FRÜH",
        Some(value) if value >= 3.0 => "ZU FRÜH",
        _ => "SOLIDER ZEITPUNKT",
    }
}
fn trade_verdict(roi: Option<f64>, exit: &str) -> &'static str {
    match roi {
        Some(v) if v >= 10.0 && (exit == "TOP-ZEITPUNKT" || exit == "GUTER ZEITPUNKT") => {
            "TOP-GESCHÄFT"
        }
        Some(v) if v >= 10.0 => "STARKES GESCHÄFT",
        Some(v) if v >= 3.0 => "GUTES GESCHÄFT",
        Some(v) if v <= -10.0 => "VERLUSTGESCHÄFT",
        Some(v) if v <= -3.0 => "SCHWACHES GESCHÄFT",
        _ => "SOLIDES GESCHÄFT",
    }
}
fn live_verdict(roi: Option<f64>) -> &'static str {
    match roi {
        Some(v) if v >= 10.0 => "STARK IM PLUS",
        Some(v) if v <= -10.0 => "DEUTLICH IM MINUS",
        _ => "KAUM VERÄNDERT",
    }
}

fn summarize(trades: &[TradeCycle]) -> TradingSummary {
    let closed: Vec<_> = trades
        .iter()
        .filter(|trade| {
            matches!(
                trade.cycle_type.as_str(),
                "CLOSED_TRADE" | "CLOSED_START_SQUAD_TRADE"
            )
        })
        .collect();
    let open = trades
        .iter()
        .filter(|trade| trade.cycle_type == "OPEN_TRADE")
        .count();
    let realized_pnl = closed.iter().filter_map(|trade| trade.pnl).sum();
    let rois: Vec<f64> = closed.iter().filter_map(|trade| trade.roi_pct).collect();
    let average_roi_pct = if rois.is_empty() {
        None
    } else {
        Some(rois.iter().sum::<f64>() / rois.len() as f64)
    };
    let timed: Vec<_> = trades
        .iter()
        .filter(|trade| {
            trade.sell_date.is_some()
                && (trade.post_7d_pct.is_some() || trade.post_3d_pct.is_some())
        })
        .collect();
    let good_exits = timed
        .iter()
        .filter(|trade| {
            matches!(
                trade.exit_verdict.as_str(),
                "TOP-ZEITPUNKT" | "GUTER ZEITPUNKT"
            )
        })
        .count();
    let early_exits = timed
        .iter()
        .filter(|trade| matches!(trade.exit_verdict.as_str(), "ZU FRÜH" | "DEUTLICH ZU FRÜH"))
        .count();
    TradingSummary {
        closed_trades: closed.len(),
        open_trades: open,
        realized_pnl,
        average_roi_pct,
        timed_sales: timed.len(),
        good_exits,
        early_exits,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::tests::migrated;

    fn event(transfer_type: &str, day: u32, price: i64) -> TransferEventRow {
        TransferEventRow {
            league_id: "L".into(),
            manager_id: "m".into(),
            player_id: "p1".into(),
            player_name: "Spieler".into(),
            team_id: None,
            club_name: None,
            transfer_type: transfer_type.into(),
            price,
            transferred_at: format!("2026-10-{day:02}T12:00:00Z"),
        }
    }

    #[test]
    fn pairs_the_oldest_purchase_with_the_first_sale() {
        let events = vec![
            event("BUY", 1, 1_000_000),
            event("BUY", 3, 2_000_000),
            event("SELL", 5, 1_200_000),
        ];
        let cycles = build_cycles(&migrated(), events).expect("cycles");
        assert_eq!(cycles.len(), 2);
        assert_eq!(cycles[0].cycle_type, "CLOSED_TRADE");
        assert_eq!(cycles[0].pnl, Some(200_000));
        assert_eq!(cycles[0].holding_days, Some(4));
        assert_eq!(cycles[1].cycle_type, "OPEN_TRADE");
        assert_eq!(cycles[1].buy_price, Some(2_000_000));
    }

    #[test]
    fn a_sale_without_any_known_price_has_no_profit() {
        let cycles = build_cycles(&migrated(), vec![event("SELL", 5, 1_200_000)]).expect("cycles");
        assert_eq!(cycles[0].cycle_type, "UNPAIRED_SALE");
        assert_eq!(cycles[0].pnl, None);
    }
}
