use chrono::{DateTime, Utc};

use crate::indicators::IndicatorError;
use crate::market::Candle;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DivergenceSide {
    Bearish,
    Bullish,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DivergenceTrigger {
    Waiting,
    Contracting,
    Triggered,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DivergenceSignal {
    pub side: DivergenceSide,
    pub consecutive_count: usize,
    pub previous_price: f64,
    pub previous_time: i64,
    pub latest_price: f64,
    pub latest_time: i64,
    pub previous_histogram: f64,
    pub latest_histogram: f64,
    pub trigger: DivergenceTrigger,
}

#[derive(Clone, Copy, Debug)]
struct Wave {
    extreme_index: usize,
    end_index: usize,
    price: f64,
    price_time: i64,
    histogram: f64,
}

pub fn detect_banshen_macd_divergence(
    candles: &[Candle],
    histogram: &[f64],
) -> Result<Vec<DivergenceSignal>, IndicatorError> {
    if candles.len() != histogram.len() {
        return Err(IndicatorError::LengthMismatch {
            candles: candles.len(),
            values: histogram.len(),
        });
    }
    if candles.is_empty() {
        return Ok(Vec::new());
    }

    let positive_waves = collect_waves(candles, histogram, true);
    let negative_waves = collect_waves(candles, histogram, false);
    let mut signals = Vec::new();

    if histogram[histogram.len() - 1] > 0.0 && positive_waves.len() >= 2 {
        let latest = positive_waves[positive_waves.len() - 1];
        let previous = positive_waves[positive_waves.len() - 2];
        if latest.end_index.saturating_add(2) >= candles.len()
            && latest.extreme_index.saturating_sub(previous.extreme_index) <= 45
            && latest.price > previous.price
            && latest.histogram < previous.histogram * 0.8
        {
            let consecutive_count = if positive_waves.len() >= 3 {
                let previous_two = positive_waves[positive_waves.len() - 3];
                if previous
                    .extreme_index
                    .saturating_sub(previous_two.extreme_index)
                    <= 45
                    && previous.price > previous_two.price
                    && previous.histogram < previous_two.histogram * 0.85
                {
                    3
                } else {
                    2
                }
            } else {
                2
            };

            let trigger = if histogram.len() >= 3
                && histogram[histogram.len() - 1] < histogram[histogram.len() - 2]
                && histogram[histogram.len() - 2] >= latest.histogram * 0.95
            {
                DivergenceTrigger::Triggered
            } else if histogram[histogram.len() - 1] < latest.histogram {
                DivergenceTrigger::Contracting
            } else {
                DivergenceTrigger::Waiting
            };

            signals.push(DivergenceSignal {
                side: DivergenceSide::Bearish,
                consecutive_count,
                previous_price: previous.price,
                previous_time: previous.price_time,
                latest_price: latest.price,
                latest_time: latest.price_time,
                previous_histogram: previous.histogram,
                latest_histogram: latest.histogram,
                trigger,
            });
        }
    }

    if histogram[histogram.len() - 1] < 0.0 && negative_waves.len() >= 2 {
        let latest = negative_waves[negative_waves.len() - 1];
        let previous = negative_waves[negative_waves.len() - 2];
        if latest.end_index.saturating_add(2) >= candles.len()
            && latest.extreme_index.saturating_sub(previous.extreme_index) <= 45
            && latest.price < previous.price
            && latest.histogram.abs() < previous.histogram.abs() * 0.8
        {
            let consecutive_count = if negative_waves.len() >= 3 {
                let previous_two = negative_waves[negative_waves.len() - 3];
                if previous
                    .extreme_index
                    .saturating_sub(previous_two.extreme_index)
                    <= 45
                    && previous.price < previous_two.price
                    && previous.histogram.abs() < previous_two.histogram.abs() * 0.85
                {
                    3
                } else {
                    2
                }
            } else {
                2
            };

            let trigger = if histogram.len() >= 3
                && histogram[histogram.len() - 1] > histogram[histogram.len() - 2]
                && histogram[histogram.len() - 2] <= latest.histogram * 0.95
            {
                DivergenceTrigger::Triggered
            } else if histogram[histogram.len() - 1] > latest.histogram {
                DivergenceTrigger::Contracting
            } else {
                DivergenceTrigger::Waiting
            };

            signals.push(DivergenceSignal {
                side: DivergenceSide::Bullish,
                consecutive_count,
                previous_price: previous.price,
                previous_time: previous.price_time,
                latest_price: latest.price,
                latest_time: latest.price_time,
                previous_histogram: previous.histogram,
                latest_histogram: latest.histogram,
                trigger,
            });
        }
    }

    Ok(signals)
}

pub fn summarize_macd_divergence(
    candles: &[Candle],
    histogram: &[f64],
) -> Result<String, IndicatorError> {
    if candles.is_empty() {
        return Ok("当前没有可用K线，无法检测背离。".to_owned());
    }

    let signals = detect_banshen_macd_divergence(candles, histogram)?;
    if signals.is_empty() {
        return Ok("无显著背离".to_owned());
    }

    Ok(signals
        .iter()
        .map(|signal| {
            let side = match signal.side {
                DivergenceSide::Bearish => "顶背离/做空",
                DivergenceSide::Bullish => "底背离/做多",
            };
            let status = match signal.trigger {
                DivergenceTrigger::Triggered => "已触发",
                DivergenceTrigger::Contracting => "柱体收缩",
                DivergenceTrigger::Waiting => "等待实转虚",
            };
            format!("{side}：{status}")
        })
        .collect::<Vec<_>>()
        .join("；"))
}

pub fn format_signal(signal: &DivergenceSignal) -> String {
    let count_label = match signal.side {
        DivergenceSide::Bearish => "顶背离",
        DivergenceSide::Bullish => "底背离",
    };
    let (price_label, latest_price_label, histogram_label, trigger_label) = match signal.side {
        DivergenceSide::Bearish => (
            "前高",
            "新高",
            "MACD柱峰",
            "🔥【已触发】MACD柱体实转虚，右侧空单扳机出现！",
        ),
        DivergenceSide::Bullish => (
            "前低",
            "新低",
            "MACD柱谷",
            "🔥【已触发】MACD柱体实转虚，右侧多单扳机出现！",
        ),
    };
    let status = match signal.trigger {
        DivergenceTrigger::Triggered => trigger_label,
        DivergenceTrigger::Contracting => "✅柱体正在收缩衰减中",
        DivergenceTrigger::Waiting => "⏳等待柱体缩短(实转虚)",
    };

    format!(
        "⚠️ 检测到【{}次连续{}】| {}:{}({}) -> {}:{}({}) | {}由 {} 萎缩至 {} | 状态: {}",
        signal.consecutive_count,
        count_label,
        price_label,
        format_number(signal.previous_price),
        format_time(signal.previous_time),
        latest_price_label,
        format_number(signal.latest_price),
        format_time(signal.latest_time),
        histogram_label,
        format_number(signal.previous_histogram),
        format_number(signal.latest_histogram),
        status,
    )
}

fn collect_waves(candles: &[Candle], histogram: &[f64], positive: bool) -> Vec<Wave> {
    let mut waves = Vec::new();
    let mut index = 0;

    while index < histogram.len() {
        let in_wave = if positive {
            histogram[index] > 0.0
        } else {
            histogram[index] < 0.0
        };
        if !in_wave {
            index += 1;
            continue;
        }

        let start = index;
        while index < histogram.len()
            && if positive {
                histogram[index] > 0.0
            } else {
                histogram[index] < 0.0
            }
        {
            index += 1;
        }
        let end = index - 1;
        if end - start < 2 {
            continue;
        }

        let mut extreme_index = start;
        let mut price_index = start;
        for candidate in (start + 1)..=end {
            let more_extreme_histogram = if positive {
                histogram[candidate] > histogram[extreme_index]
            } else {
                histogram[candidate] < histogram[extreme_index]
            };
            let more_extreme_price = if positive {
                candles[candidate].high > candles[price_index].high
            } else {
                candles[candidate].low < candles[price_index].low
            };
            if more_extreme_histogram {
                extreme_index = candidate;
            }
            if more_extreme_price {
                price_index = candidate;
            }
        }

        waves.push(Wave {
            extreme_index,
            end_index: end,
            price: if positive {
                candles[price_index].high
            } else {
                candles[price_index].low
            },
            price_time: candles[price_index].open_time,
            histogram: histogram[extreme_index],
        });
    }

    waves
}

fn format_time(timestamp: i64) -> String {
    DateTime::<Utc>::from_timestamp_millis(timestamp)
        .map(|datetime| datetime.format("%m-%d %H:%M").to_string())
        .unwrap_or_else(|| timestamp.to_string())
}

fn format_number(value: f64) -> String {
    let formatted = format!("{value:.4}");
    formatted
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candle(index: usize, high: f64, low: f64) -> Candle {
        Candle {
            open_time: index as i64 * 60_000,
            open: (high + low) / 2.0,
            high,
            low,
            close: (high + low) / 2.0,
            volume: 1.0,
            close_time: index as i64 * 60_000 + 59_999,
            quote_volume: 1.0,
            trades: 1,
            taker_buy_base: 0.5,
            taker_buy_quote: 0.5,
            ignore: "0".to_owned(),
        }
    }

    #[test]
    fn detects_bearish_divergence_with_reduced_histogram_peak() {
        let candles = vec![
            candle(0, 10.0, 8.0),
            candle(1, 11.0, 9.0),
            candle(2, 12.0, 10.0),
            candle(3, 13.0, 11.0),
            candle(4, 14.0, 12.0),
            candle(5, 15.0, 13.0),
            candle(6, 16.0, 14.0),
            candle(7, 17.0, 15.0),
        ];
        let histogram = [1.0, 3.0, 2.0, 0.0, 1.0, 1.5, 0.9, 1.0];

        let signals = detect_banshen_macd_divergence(&candles, &histogram).unwrap();

        assert_eq!(signals.len(), 1);
        assert_eq!(signals[0].side, DivergenceSide::Bearish);
        assert_eq!(signals[0].trigger, DivergenceTrigger::Contracting);
    }

    #[test]
    fn rejects_mismatched_input_lengths() {
        let candles = [candle(0, 10.0, 8.0)];
        let result = detect_banshen_macd_divergence(&candles, &[]);

        assert!(matches!(result, Err(IndicatorError::LengthMismatch { .. })));
    }
}
