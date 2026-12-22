use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::MarketError;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Candle {
    pub open_time: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
    pub close_time: i64,
    pub quote_volume: f64,
    pub trades: i64,
    pub taker_buy_base: f64,
    pub taker_buy_quote: f64,
    pub ignore: String,
}

pub(super) fn parse_klines(data: &Value) -> Result<Vec<Candle>, MarketError> {
    let rows = data.as_array().ok_or(MarketError::InvalidResponse)?;
    if rows.is_empty() {
        return Err(MarketError::InvalidResponse);
    }

    rows.iter()
        .enumerate()
        .map(|(index, row)| parse_kline(row, index))
        .collect()
}

fn parse_kline(row: &Value, index: usize) -> Result<Candle, MarketError> {
    let fields = row.as_array().ok_or(MarketError::InvalidKline {
        index,
        reason: "预期数组",
    })?;

    let timestamp = |field_index| {
        fields
            .get(field_index)
            .and_then(parse_i64)
            .ok_or(MarketError::InvalidKline {
                index,
                reason: "时间戳无效",
            })
    };
    let number = |field_index| {
        fields
            .get(field_index)
            .and_then(parse_f64)
            .ok_or(MarketError::InvalidKline {
                index,
                reason: "价格或成交量无效",
            })
    };

    let candle = Candle {
        open_time: timestamp(0)?,
        open: number(1)?,
        high: number(2)?,
        low: number(3)?,
        close: number(4)?,
        volume: number(5)?,
        close_time: timestamp(6)?,
        quote_volume: number(7)?,
        trades: fields
            .get(8)
            .and_then(parse_i64)
            .ok_or(MarketError::InvalidKline {
                index,
                reason: "成交笔数无效",
            })?,
        taker_buy_base: number(9)?,
        taker_buy_quote: number(10)?,
        ignore: fields
            .get(11)
            .map(|value| match value {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            })
            .ok_or(MarketError::InvalidKline {
                index,
                reason: "扩展字段缺失",
            })?,
    };

    if candle.high < candle.low {
        return Err(MarketError::InvalidKline {
            index,
            reason: "最高价低于最低价",
        });
    }

    Ok(candle)
}

fn parse_i64(value: &Value) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.as_str()?.parse::<i64>().ok())
}

fn parse_f64(value: &Value) -> Option<f64> {
    let number = value
        .as_f64()
        .or_else(|| value.as_str()?.parse::<f64>().ok())?;
    number.is_finite().then_some(number)
}
