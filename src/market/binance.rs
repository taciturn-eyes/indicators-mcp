use std::time::Duration;

use serde_json::Value;
use tokio::task::JoinSet;

use super::{MarketError, models};
use crate::market::Candle;

pub const KLINE_LIMIT: usize = 360;
const MAX_KLINE_LIMIT: usize = 1500;
const MAX_BATCH_CONCURRENCY: usize = 4;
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

    pub async fn fetch_klines_batch(
        &self,
        requests: Vec<(String, String, usize)>,
    ) -> Result<Vec<Result<Vec<Candle>, MarketError>>, MarketError> {
        let mut results: Vec<Option<Result<Vec<Candle>, MarketError>>> =
            (0..requests.len()).map(|_| None).collect();

        for start in (0..requests.len()).step_by(MAX_BATCH_CONCURRENCY) {
            let end = (start + MAX_BATCH_CONCURRENCY).min(requests.len());
            let mut tasks = JoinSet::new();

            for (offset, (symbol, interval, limit)) in
                requests[start..end].iter().cloned().enumerate()
            {
                let client = self.clone();
                let index = start + offset;
                tasks.spawn(async move {
                    (index, client.fetch_klines(&symbol, &interval, limit).await)
                });
            }

            while let Some(task_result) = tasks.join_next().await {
                let (index, result) =
                    task_result.map_err(|error| MarketError::BatchTaskFailed(error.to_string()))?;
                results[index] = Some(result);
            }
        }

        results
            .into_iter()
            .map(|result| result.ok_or(MarketError::BatchResultMissing))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use tokio::time::{Duration, timeout};

    use super::*;

    #[tokio::test]
    async fn batch_fetches_concurrently_preserves_order_and_isolates_errors() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let mut requests = Vec::new();
            for _ in 0..3 {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut buffer = [0_u8; 2048];
                let size = stream.read(&mut buffer).await.unwrap();
                let request = String::from_utf8_lossy(&buffer[..size]);
                let first_line = request.lines().next().unwrap_or_default();
                let interval = first_line
                    .split("interval=")
                    .nth(1)
                    .and_then(|value| value.split('&').next())
                    .unwrap_or_default()
                    .to_owned();
                requests.push((stream, interval));
            }

            for (mut stream, interval) in requests {
                let (status, body) = match interval.as_str() {
                    "4h" => ("500 Internal Server Error", "{}".to_owned()),
                    "1d" => (
                        "200 OK",
                        "[[1700000000000,\"10\",\"12\",\"9\",\"12\",\"25\",1700000059999,\"280\",12,\"14.5\",\"159.5\",\"0\"]]".to_owned(),
                    ),
                    _ => (
                        "200 OK",
                        "[[1700000000000,\"10\",\"12\",\"9\",\"11\",\"25\",1700000059999,\"280\",12,\"14.5\",\"159.5\",\"0\"]]".to_owned(),
                    ),
                };
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                stream.write_all(response.as_bytes()).await.unwrap();
            }
        });

        let client = BinanceClient::with_base_url(format!("http://{address}")).unwrap();
        let results = timeout(
            Duration::from_secs(3),
            client.fetch_klines_batch(vec![
                ("BTCUSDT".to_owned(), "1h".to_owned(), 10),
                ("BTCUSDT".to_owned(), "4h".to_owned(), 10),
                ("BTCUSDT".to_owned(), "1d".to_owned(), 10),
            ]),
        )
        .await
        .expect("all three interval requests should be in flight together")
        .unwrap();
        server.await.unwrap();

        assert_eq!(results.len(), 3);
        assert_eq!(results[0].as_ref().unwrap()[0].close, 11.0);
        assert!(results[1].is_err());
        assert_eq!(results[2].as_ref().unwrap()[0].close, 12.0);
    }
}
