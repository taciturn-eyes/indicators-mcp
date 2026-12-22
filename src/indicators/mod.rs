pub mod banshen;
pub mod macd;
pub mod trend;
pub mod volatility;
pub mod wyckoff;

use thiserror::Error;

#[derive(Clone, Debug, Error, PartialEq)]
pub enum IndicatorError {
    #[error("指标周期必须大于 0")]
    InvalidPeriod,
    #[error("K线数量 ({candles}) 与指标序列长度 ({values}) 不一致")]
    LengthMismatch { candles: usize, values: usize },
}
