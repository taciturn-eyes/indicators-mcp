use crate::indicators::{IndicatorError, trend::ema};
use crate::market::Candle;

pub const MACD_FAST_PERIOD: usize = 13;
pub const MACD_SLOW_PERIOD: usize = 34;
pub const MACD_SIGNAL_PERIOD: usize = 9;

#[derive(Clone, Debug, PartialEq)]
pub struct MacdSeries {
    pub dif: Vec<f64>,
    pub dea: Vec<f64>,
    pub histogram: Vec<f64>,
}

pub fn calculate_default_macd(candles: &[Candle]) -> Result<MacdSeries, IndicatorError> {
    calculate_macd(
        candles,
        MACD_FAST_PERIOD,
        MACD_SLOW_PERIOD,
        MACD_SIGNAL_PERIOD,
    )
}

pub fn calculate_macd(
    candles: &[Candle],
    fast_period: usize,
    slow_period: usize,
    signal_period: usize,
) -> Result<MacdSeries, IndicatorError> {
    let closes: Vec<f64> = candles.iter().map(|candle| candle.close).collect();
    calculate_macd_from_values(&closes, fast_period, slow_period, signal_period)
}

pub fn calculate_macd_from_values(
    values: &[f64],
    fast_period: usize,
    slow_period: usize,
    signal_period: usize,
) -> Result<MacdSeries, IndicatorError> {
    let fast = ema(values, fast_period)?;
    let slow = ema(values, slow_period)?;
    let dif: Vec<f64> = fast
        .iter()
        .zip(slow.iter())
        .map(|(fast_value, slow_value)| fast_value - slow_value)
        .collect();
    let dea = ema(&dif, signal_period)?;
    let histogram = dif
        .iter()
        .zip(dea.iter())
        .map(|(dif_value, dea_value)| (dif_value - dea_value) * 2.0)
        .collect();

    Ok(MacdSeries {
        dif,
        dea,
        histogram,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macd_histogram_is_twice_dif_minus_dea() {
        let macd = calculate_macd_from_values(&[1.0, 2.0, 4.0, 3.0], 2, 3, 2).unwrap();

        assert_eq!(macd.dif.len(), 4);
        assert_eq!(macd.dea.len(), 4);
        for ((histogram, dif), dea) in macd.histogram.iter().zip(&macd.dif).zip(&macd.dea) {
            assert!((*histogram - (dif - dea) * 2.0).abs() < 1e-12);
        }
    }
}
