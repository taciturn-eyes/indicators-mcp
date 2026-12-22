use std::time::Duration;

use serde_json::Value;

use super::{MarketError, models};
use crate::market::Candle;

pub const KLINE_LIMIT: usize = 360;
const MAX_KLINE_LIMIT: usize = 1500;
const DEFAULT_BASE_URL: &str = "https://fapi.binance.com";

pub fn normalize_symbol(symbol: &str) -> Result<String, MarketError> {
    let symbol = symbol.trim().to_ascii_uppercase();
    if symbol.is_empty() {
        return Err(MarketError::InvalidSymbol);
    }

    Ok(if symbol.ends_with("USDT") {
        symbol
    } else {
        format!("{symbol}USDT")
    })
}

#[derive(Clone, Debug)]
pub struct BinanceClient {
    client: reqwest::Client,
    base_url: String,
}

impl BinanceClient {
    pub fn new() -> Result<Self, MarketError> {
        Self::with_base_url(DEFAULT_BASE_URL)
    }

    pub fn with_base_url(base_url: impl Into<String>) -> Result<Self, MarketError> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()?;

        Ok(Self {
            client,
            base_url: base_url.into().trim_end_matches('/').to_owned(),
        })
    }

    pub async fn fetch_klines(
        &self,
        symbol: &str,
        interval: &str,
        limit: usize,
    ) -> Result<Vec<Candle>, MarketError> {
        let symbol = normalize_symbol(symbol)?;
        let interval = interval.trim();
        if interval.is_empty() {
            return Err(MarketError::InvalidInterval);
        }
        if !(1..=MAX_KLINE_LIMIT).contains(&limit) {
            return Err(MarketError::InvalidLimit);
        }

        let url = format!("{}/fapi/v1/klines", self.base_url);
        let data: Value = self
            .client
            .get(url)
            .query(&[("symbol", symbol), ("interval", interval.to_owned())])
            .query(&[("limit", limit)])
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        models::parse_klines(&data)
    }
}
