use crate::indicators::IndicatorError;
use crate::market::Candle;

pub const EMA_PERIODS: [usize; 5] = [20, 50, 144, 169, 200];

#[derive(Clone, Debug, PartialEq)]
pub struct StandardEmaSeries {
    pub ema20: Vec<f64>,
    pub ema50: Vec<f64>,
    pub ema144: Vec<f64>,
    pub ema169: Vec<f64>,
    pub ema200: Vec<f64>,
}

pub fn ema(values: &[f64], period: usize) -> Result<Vec<f64>, IndicatorError> {
    if period == 0 {
        return Err(IndicatorError::InvalidPeriod);
    }
    let Some(first) = values.first() else {
        return Ok(Vec::new());
    };

    let alpha = 2.0 / (period as f64 + 1.0);
    let mut output = Vec::with_capacity(values.len());
    let mut previous = *first;
    output.push(previous);

    for value in &values[1..] {
        previous = alpha * value + (1.0 - alpha) * previous;
        output.push(previous);
    }

    Ok(output)
}

pub fn calculate_standard_emas(candles: &[Candle]) -> Result<StandardEmaSeries, IndicatorError> {
    let closes: Vec<f64> = candles.iter().map(|candle| candle.close).collect();
    Ok(StandardEmaSeries {
        ema20: ema(&closes, EMA_PERIODS[0])?,
        ema50: ema(&closes, EMA_PERIODS[1])?,
        ema144: ema(&closes, EMA_PERIODS[2])?,
        ema169: ema(&closes, EMA_PERIODS[3])?,
        ema200: ema(&closes, EMA_PERIODS[4])?,
    })
}

pub fn describe_ema_trend(ema_values: [f64; 5]) -> &'static str {
    let [ema20, ema50, ema144, ema169, ema200] = ema_values;
    if ema20 > ema50 && ema50 > ema144 && ema144 > ema169 && ema169 > ema200 {
        "标准多头排列 (EMA20 > 50 > 144 > 169 > 200)"
    } else if ema20 < ema50 && ema50 < ema144 && ema144 < ema169 && ema169 < ema200 {
        "标准空头排列 (EMA20 < 50 < 144 < 169 < 200)"
    } else {
        "均线纠缠震荡"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ema_matches_adjust_false_recursion() {
        let values = ema(&[10.0, 20.0, 10.0], 3).unwrap();
        assert_eq!(values, vec![10.0, 15.0, 12.5]);
    }

    #[test]
    fn rejects_zero_period() {
        assert_eq!(ema(&[1.0], 0), Err(IndicatorError::InvalidPeriod));
    }
}
