mod binance;
mod models;

pub use binance::{BinanceClient, KLINE_LIMIT, normalize_symbol};
pub use models::Candle;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum MarketError {
    #[error("交易代码不能为空")]
    InvalidSymbol,
    #[error("K线周期不能为空")]
    InvalidInterval,
    #[error("K线数量必须在 1..=1500 范围内")]
    InvalidLimit,
    #[error("Binance 未返回有效的合约K线数据")]
    InvalidResponse,
    #[error("Binance K线第 {index} 行格式无效: {reason}")]
    InvalidKline { index: usize, reason: &'static str },
    #[error("批量K线任务执行失败: {0}")]
    BatchTaskFailed(String),
    #[error("批量K线任务结果缺失")]
    BatchResultMissing,
    #[error(transparent)]
    Request(#[from] reqwest::Error),
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_binance_kline_rows() {
        let rows = json!([[
            1_700_000_000_000_i64,
            "10.0",
            "12.0",
            "9.0",
            "11.0",
            "25.5",
            1_700_000_059_999_i64,
            "280.0",
            12,
            "14.5",
            "159.5",
            "0"
        ]]);
        let candles = models::parse_klines(&rows).unwrap();

        assert_eq!(candles.len(), 1);
        assert_eq!(candles[0].open_time, 1_700_000_000_000);
        assert_eq!(candles[0].close, 11.0);
        assert_eq!(candles[0].volume, 25.5);
        assert_eq!(candles[0].quote_volume, 280.0);
        assert_eq!(candles[0].trades, 12);
    }

    #[test]
    fn normalizes_symbols_and_rejects_empty_input() {
        assert_eq!(normalize_symbol(" btc ").unwrap(), "BTCUSDT");
        assert_eq!(normalize_symbol("ethusdt").unwrap(), "ETHUSDT");
        assert!(matches!(
            normalize_symbol("  "),
            Err(MarketError::InvalidSymbol)
        ));
    }
}
