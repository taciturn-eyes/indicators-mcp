use crate::indicators::IndicatorError;
use crate::indicators::banshen::{
    DivergenceSignal, detect_banshen_macd_divergence, format_signal, summarize_macd_divergence,
};
use crate::indicators::macd::{MacdSeries, calculate_default_macd};
use crate::indicators::trend::{StandardEmaSeries, calculate_standard_emas, describe_ema_trend};
use crate::indicators::volatility::calculate_default_atr;
use crate::indicators::wyckoff::{WyckoffPoint, tag_default_wyckoff_anomalies};
use crate::market::Candle;

#[derive(Clone, Debug, PartialEq)]
pub struct MarketAnalysis {
    pub emas: StandardEmaSeries,
    pub macd: MacdSeries,
    pub atr14: Vec<Option<f64>>,
    pub wyckoff: Vec<WyckoffPoint>,
    pub ema_trend: String,
    pub divergence_signals: Vec<DivergenceSignal>,
    pub divergence_messages: Vec<String>,
    pub divergence_summary: String,
}

pub fn analyze_candles(candles: &[Candle]) -> Result<MarketAnalysis, IndicatorError> {
    let emas = calculate_standard_emas(candles)?;
    let macd = calculate_default_macd(candles)?;
    let atr14 = calculate_default_atr(candles)?;
    let wyckoff = tag_default_wyckoff_anomalies(candles)?;
    let divergence_signals = detect_banshen_macd_divergence(candles, &macd.histogram)?;

    let ema_trend = candles
        .len()
        .checked_sub(1)
        .map(|last| {
            describe_ema_trend([
                emas.ema20[last],
                emas.ema50[last],
                emas.ema144[last],
                emas.ema169[last],
                emas.ema200[last],
            ])
            .to_owned()
        })
        .unwrap_or_else(|| "均线纠缠震荡".to_owned());

    let divergence_messages = if candles.is_empty() {
        vec!["当前没有可用K线，无法检测背离。".to_owned()]
    } else if divergence_signals.is_empty() {
        vec!["当前最新波段未检测到显著的连续背离结构。".to_owned()]
    } else {
        divergence_signals.iter().map(format_signal).collect()
    };
    let divergence_summary = summarize_macd_divergence(candles, &macd.histogram)?;

    Ok(MarketAnalysis {
        emas,
        macd,
        atr14,
        wyckoff,
        ema_trend,
        divergence_signals,
        divergence_messages,
        divergence_summary,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analysis_composes_all_indicator_series() {
        let candles: Vec<Candle> = (0..20)
            .map(|index| Candle {
                open_time: index * 60_000,
                open: 100.0 + index as f64,
                high: 101.0 + index as f64,
                low: 99.0 + index as f64,
                close: 100.5 + index as f64,
                volume: 10.0,
                close_time: index * 60_000 + 59_999,
                quote_volume: 1_000.0,
                trades: 1,
                taker_buy_base: 5.0,
                taker_buy_quote: 500.0,
                ignore: "0".to_owned(),
            })
            .collect();

        let result = analyze_candles(&candles).unwrap();

        assert_eq!(result.emas.ema20.len(), candles.len());
        assert_eq!(result.macd.histogram.len(), candles.len());
        assert_eq!(result.atr14.len(), candles.len());
        assert_eq!(result.wyckoff.len(), candles.len());
    }
}
