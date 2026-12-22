use crate::indicators::IndicatorError;
use crate::market::Candle;

pub const ATR_PERIOD: usize = 14;

pub fn calculate_default_atr(candles: &[Candle]) -> Result<Vec<Option<f64>>, IndicatorError> {
    calculate_atr(candles, ATR_PERIOD)
}

pub fn calculate_atr(
    candles: &[Candle],
    period: usize,
) -> Result<Vec<Option<f64>>, IndicatorError> {
    if period == 0 {
        return Err(IndicatorError::InvalidPeriod);
    }

    let mut output = Vec::with_capacity(candles.len());
    let mut window_sum = 0.0;
    let mut ranges = Vec::with_capacity(period);

    for (index, candle) in candles.iter().enumerate() {
        let true_range = if index == 0 {
            candle.high - candle.low
        } else {
            let previous_close = candles[index - 1].close;
            (candle.high - candle.low)
                .max((candle.high - previous_close).abs())
                .max((candle.low - previous_close).abs())
        };

        ranges.push(true_range);
        window_sum += true_range;
        if ranges.len() > period {
            window_sum -= ranges.remove(0);
        }

        output.push((ranges.len() == period).then_some(window_sum / period as f64));
    }

    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candle(high: f64, low: f64, close: f64) -> Candle {
        Candle {
            open_time: 0,
            open: close,
            high,
            low,
            close,
            volume: 1.0,
            close_time: 0,
            quote_volume: 1.0,
            trades: 1,
            taker_buy_base: 0.5,
            taker_buy_quote: 0.5,
            ignore: "0".to_owned(),
        }
    }

    #[test]
    fn atr_uses_true_range_and_rolling_mean() {
        let candles = [candle(12.0, 10.0, 11.0), candle(15.0, 11.0, 14.0)];
        let atr = calculate_atr(&candles, 2).unwrap();

        assert_eq!(atr[0], None);
        assert_eq!(atr[1], Some(3.0));
    }
}
