use crate::indicators::IndicatorError;
use crate::market::Candle;

const EPSILON: f64 = 1e-9;
pub const WYCKOFF_WINDOW: usize = 20;

#[derive(Clone, Debug, PartialEq)]
pub struct WyckoffPoint {
    pub volume_ratio: Option<f64>,
    pub tag: String,
}

pub fn tag_default_wyckoff_anomalies(
    candles: &[Candle],
) -> Result<Vec<WyckoffPoint>, IndicatorError> {
    tag_wyckoff_anomalies(candles, WYCKOFF_WINDOW)
}

pub fn tag_wyckoff_anomalies(
    candles: &[Candle],
    window: usize,
) -> Result<Vec<WyckoffPoint>, IndicatorError> {
    if window == 0 {
        return Err(IndicatorError::InvalidPeriod);
    }

    let mut output = Vec::with_capacity(candles.len());
    for (index, candle) in candles.iter().enumerate() {
        if index + 1 < window {
            output.push(WyckoffPoint {
                volume_ratio: None,
                tag: "-".to_owned(),
            });
            continue;
        }

        let start = index + 1 - window;
        let sample = &candles[start..=index];
        let volume_average = sample.iter().map(|item| item.volume).sum::<f64>() / window as f64;
        let body_average = sample
            .iter()
            .map(|item| (item.close - item.open).abs())
            .sum::<f64>()
            / window as f64;
        let body = (candle.close - candle.open).abs();
        let spread = candle.high - candle.low;

        if volume_average == 0.0 || spread == 0.0 {
            output.push(WyckoffPoint {
                volume_ratio: None,
                tag: "-".to_owned(),
            });
            continue;
        }

        let volume_ratio = round_two(candle.volume / (volume_average + EPSILON));
        let body_ratio = body / (body_average + EPSILON);
        let upper_wick_ratio = (candle.high - candle.open.max(candle.close)) / spread;
        let lower_wick_ratio = (candle.open.min(candle.close) - candle.low) / spread;
        let is_bull = candle.close >= candle.open;
        let mut tags = Vec::new();

        if volume_ratio >= 1.8 && (body_ratio <= 0.65 || upper_wick_ratio >= 0.5) {
            if upper_wick_ratio >= 0.5 {
                tags.push("放量长上影滞涨(供应涌现)");
            } else if is_bull {
                tags.push("放量窄幅滞涨(努力无结果)");
            }
        }

        if volume_ratio >= 1.8 && (lower_wick_ratio >= 0.5 || (!is_bull && body_ratio <= 0.65)) {
            if lower_wick_ratio >= 0.5 {
                tags.push("放量长下影承接(Spring/吸筹)");
            } else {
                tags.push("放量窄幅止跌(买盘阻击)");
            }
        }

        if volume_ratio >= 1.6
            && body_ratio >= 1.5
            && upper_wick_ratio < 0.3
            && lower_wick_ratio < 0.3
        {
            tags.push(if is_bull {
                "放量宽体突破(SOS)"
            } else {
                "放量长阴砸盘(SOW)"
            });
        }

        if volume_ratio <= 0.65 && body_ratio <= 0.75 {
            tags.push("缩量回踩/整理(抛压枯竭LPS)");
        }

        output.push(WyckoffPoint {
            volume_ratio: Some(volume_ratio),
            tag: if tags.is_empty() {
                "正常".to_owned()
            } else {
                tags.join(" | ")
            },
        });
    }

    Ok(output)
}

fn round_two(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candle(volume: f64) -> Candle {
        Candle {
            open_time: 0,
            open: 10.0,
            high: 11.0,
            low: 9.0,
            close: 10.5,
            volume,
            close_time: 0,
            quote_volume: volume * 10.0,
            trades: 1,
            taker_buy_base: volume / 2.0,
            taker_buy_quote: volume * 5.0,
            ignore: "0".to_owned(),
        }
    }

    #[test]
    fn tags_volume_and_spread_anomalies() {
        let mut high_wick = candle(10.0);
        high_wick.high = 13.0;
        let candles = [candle(1.0), candle(1.0), high_wick];
        let points = tag_wyckoff_anomalies(&candles, 2).unwrap();

        assert_eq!(points[0].tag, "-");
        assert!(points[2].tag.contains("放量"));
    }
}
