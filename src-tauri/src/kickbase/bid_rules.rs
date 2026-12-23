//! KickTrack's binding check of a bid, right before it is sent.
//!
//! `src/features/market/bid-eligibility.ts` shows the same result while typing.
//! Both are tested with `test/bid-cases.json`, so they cannot drift apart.

use super::error::CommandError;

/// Used when Kickbase does not report the limit of the league.
pub const DEFAULT_SQUAD_LIMIT: i64 = 18;
const KICKBASE_CREDIT_RATIO: f64 = 0.33;

#[derive(Debug, Clone)]
pub struct Bid {
    pub price: i64,
    pub market_value: Option<i64>,
    pub squad_value: i64,
    pub squad_size: i64,
    pub squad_limit: i64,
    pub budget: Option<i64>,
    /// Reported by Kickbase and preferred over the own calculation.
    pub budget_after_active_bids: Option<i64>,
    pub visible_active_bids: i64,
    /// Own bid on this player, which the new one replaces.
    pub existing_bid: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BidRejection {
    InvalidAmount,
    BelowMarketValue { minimum: i64 },
    SquadFull { size: i64, limit: i64 },
    BudgetUnavailable,
    BudgetLimit { maximum: i64 },
}

impl Bid {
    pub fn check(&self) -> Result<(), BidRejection> {
        if self.price <= 0 {
            return Err(BidRejection::InvalidAmount);
        }
        if let Some(minimum) = self.market_value.filter(|value| self.price < *value) {
            return Err(BidRejection::BelowMarketValue { minimum });
        }
        if self.squad_size >= self.squad_limit {
            return Err(BidRejection::SquadFull {
                size: self.squad_size,
                limit: self.squad_limit,
            });
        }
        let maximum = self.maximum().ok_or(BidRejection::BudgetUnavailable)?;
        if self.price > maximum {
            return Err(BidRejection::BudgetLimit { maximum });
        }
        Ok(())
    }

    /// Highest possible bid: the balance may drop to minus 33 % of the squad value.
    pub fn maximum(&self) -> Option<i64> {
        let balance_after_bids = self
            .budget_after_active_bids
            .or_else(|| Some(self.budget?.saturating_sub(self.visible_active_bids.max(0))))?;
        let balance = balance_after_bids.saturating_add(self.existing_bid.max(0));
        let squad_value = self
            .squad_value
            .max(0)
            .saturating_add(balance.min(0))
            .max(0);
        let credit = (squad_value as f64 * KICKBASE_CREDIT_RATIO).floor() as i64;
        Some(balance.saturating_add(credit).max(0))
    }
}

impl From<BidRejection> for CommandError {
    fn from(rejection: BidRejection) -> Self {
        match rejection {
            BidRejection::InvalidAmount => {
                Self::http(400, "Das Gebot muss größer als 0 € sein.")
            }
            BidRejection::BelowMarketValue { minimum } => Self::http(
                400,
                format!("Das Gebot muss mindestens dem aktuellen Marktwert von {minimum} € entsprechen."),
            ),
            BidRejection::SquadFull { size, limit } => {
                Self::http(409, format!("Dein Kader ist voll ({size}/{limit})."))
            }
            BidRejection::BudgetUnavailable => Self::invalid_response(
                "Die aktuelle Gebotsgrenze konnte weder aus Kickbase noch aus Budget und aktiven Geboten ermittelt werden.",
            ),
            BidRejection::BudgetLimit { maximum } => Self::http(
                409,
                format!(
                    "Das Gebot überschreitet deine aktuelle {:.0}%-Gebotsgrenze. Maximal möglich: {maximum} €.",
                    KICKBASE_CREDIT_RATIO * 100.0
                ),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Deserialize)]
    struct Fixture {
        cases: Vec<Case>,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Case {
        name: String,
        price: i64,
        market_value: Option<i64>,
        squad_value: i64,
        budget_after_active_bids: Option<i64>,
        budget: Option<i64>,
        visible_active_bids: i64,
        existing_bid: i64,
        squad_size: i64,
        squad_limit: i64,
        maximum_bid: Option<i64>,
        rejected_for: Option<String>,
    }

    #[test]
    fn follows_the_cases_shared_with_the_frontend() {
        let fixture: Fixture =
            serde_json::from_str(include_str!("../../../test/bid-cases.json")).expect("cases");
        assert!(!fixture.cases.is_empty());
        for case in fixture.cases {
            let bid = Bid {
                price: case.price,
                market_value: case.market_value,
                squad_value: case.squad_value,
                squad_size: case.squad_size,
                squad_limit: case.squad_limit,
                budget: case.budget,
                budget_after_active_bids: case.budget_after_active_bids,
                visible_active_bids: case.visible_active_bids,
                existing_bid: case.existing_bid,
            };
            assert_eq!(bid.maximum(), case.maximum_bid, "{}", case.name);
            let rejected_for = bid.check().err().map(|rejection| match rejection {
                BidRejection::InvalidAmount => "INVALID_AMOUNT",
                BidRejection::BelowMarketValue { .. } => "BELOW_MARKET_VALUE",
                BidRejection::SquadFull { .. } => "SQUAD_FULL",
                BidRejection::BudgetUnavailable => "BUDGET_UNAVAILABLE",
                BidRejection::BudgetLimit { .. } => "BUDGET_LIMIT",
            });
            assert_eq!(rejected_for, case.rejected_for.as_deref(), "{}", case.name);
        }
    }
}
