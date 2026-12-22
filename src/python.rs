use std::sync::OnceLock;

use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyModule};
use tokio::runtime::Runtime;

use crate::analysis::analyze_candles;
use crate::market::{BinanceClient, Candle, normalize_symbol};

fn tokio_runtime() -> PyResult<&'static Runtime> {
    static RUNTIME: OnceLock<Result<Runtime, String>> = OnceLock::new();
    RUNTIME
        .get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .map_err(|error| error.to_string())
        })
        .as_ref()
        .map_err(|error| PyRuntimeError::new_err(error.clone()))
}

fn binance_client() -> PyResult<&'static BinanceClient> {
    static CLIENT: OnceLock<Result<BinanceClient, String>> = OnceLock::new();
    CLIENT
        .get_or_init(|| BinanceClient::new().map_err(|error| error.to_string()))
        .as_ref()
        .map_err(|error| PyRuntimeError::new_err(error.clone()))
}

#[pyfunction]
fn normalize_symbol_py(symbol: &str) -> PyResult<String> {
    normalize_symbol(symbol).map_err(|error| PyValueError::new_err(error.to_string()))
}

fn candle_to_dict<'py>(py: Python<'py>, candle: &Candle) -> PyResult<Bound<'py, PyDict>> {
    let row = PyDict::new(py);
    row.set_item("open_time", candle.open_time)?;
    row.set_item("open", candle.open)?;
    row.set_item("high", candle.high)?;
    row.set_item("low", candle.low)?;
    row.set_item("close", candle.close)?;
    row.set_item("volume", candle.volume)?;
    row.set_item("close_time", candle.close_time)?;
    row.set_item("quote_vol", candle.quote_volume)?;
    row.set_item("trades", candle.trades)?;
    row.set_item("taker_buy_base", candle.taker_buy_base)?;
    row.set_item("taker_buy_quote", candle.taker_buy_quote)?;
    row.set_item("ignore", &candle.ignore)?;
    Ok(row)
}

fn candles_to_list<'py>(py: Python<'py>, candles: &[Candle]) -> PyResult<Bound<'py, PyList>> {
    let rows = PyList::empty(py);
    for candle in candles {
        rows.append(candle_to_dict(py, candle)?)?;
    }
    Ok(rows)
}

#[pyfunction]
fn fetch_klines(
    py: Python<'_>,
    symbol: &str,
    interval: &str,
    limit: usize,
) -> PyResult<Py<PyList>> {
    let symbol = symbol.to_owned();
    let interval = interval.to_owned();
    let client = binance_client()?.clone();
    let runtime = tokio_runtime()?;
    let candles = py
        .detach(|| runtime.block_on(client.fetch_klines(&symbol, &interval, limit)))
        .map_err(|error| PyRuntimeError::new_err(error.to_string()))?;

    Ok(candles_to_list(py, &candles)?.unbind())
}

#[pyfunction]
fn fetch_klines_batch(
    py: Python<'_>,
    requests: Vec<(String, String, usize)>,
) -> PyResult<Py<PyList>> {
    let client = binance_client()?.clone();
    let runtime = tokio_runtime()?;
    let requests_for_fetch = requests.clone();
    let results = py
        .detach(move || runtime.block_on(client.fetch_klines_batch(requests_for_fetch)))
        .map_err(|error| PyRuntimeError::new_err(error.to_string()))?;

    let output = PyList::empty(py);
    for ((symbol, interval, _), result) in requests.into_iter().zip(results) {
        let entry = PyDict::new(py);
        entry.set_item("symbol", symbol)?;
        entry.set_item("interval", interval)?;
        match result {
            Ok(candles) => entry.set_item("candles", candles_to_list(py, &candles)?)?,
            Err(error) => entry.set_item("error", error.to_string())?,
        }
        output.append(entry)?;
    }
    Ok(output.unbind())
}

#[pyfunction]
#[pyo3(signature = (open_time, open, high, low, close, volume))]
fn analyze_ohlcv(
    py: Python<'_>,
    open_time: Vec<i64>,
    open: Vec<f64>,
    high: Vec<f64>,
    low: Vec<f64>,
    close: Vec<f64>,
    volume: Vec<f64>,
) -> PyResult<Py<PyDict>> {
    let length = open_time.len();
    for (name, values_length) in [
        ("open", open.len()),
        ("high", high.len()),
        ("low", low.len()),
        ("close", close.len()),
        ("volume", volume.len()),
    ] {
        if values_length != length {
            return Err(PyValueError::new_err(format!(
                "{name} 列长度 {values_length} 与时间列长度 {length} 不一致"
            )));
        }
    }

    let candles: Vec<Candle> = (0..length)
        .map(|index| Candle {
            open_time: open_time[index],
            open: open[index],
            high: high[index],
            low: low[index],
            close: close[index],
            volume: volume[index],
            close_time: open_time[index],
            quote_volume: 0.0,
            trades: 0,
            taker_buy_base: 0.0,
            taker_buy_quote: 0.0,
            ignore: "0".to_owned(),
        })
        .collect();
    let result = py
        .detach(|| analyze_candles(&candles))
        .map_err(|error| PyValueError::new_err(error.to_string()))?;

    let output = PyDict::new(py);
    output.set_item("EMA20", result.emas.ema20)?;
    output.set_item("EMA50", result.emas.ema50)?;
    output.set_item("EMA144", result.emas.ema144)?;
    output.set_item("EMA169", result.emas.ema169)?;
    output.set_item("EMA200", result.emas.ema200)?;
    output.set_item("DIF", result.macd.dif)?;
    output.set_item("DEA", result.macd.dea)?;
    output.set_item("MACD_Hist", result.macd.histogram)?;
    output.set_item("ATR14", result.atr14)?;
    output.set_item(
        "Vol_Ratio",
        result
            .wyckoff
            .iter()
            .map(|point| point.volume_ratio)
            .collect::<Vec<_>>(),
    )?;
    output.set_item(
        "Wyckoff_Tag",
        result
            .wyckoff
            .iter()
            .map(|point| point.tag.as_str())
            .collect::<Vec<_>>(),
    )?;
    output.set_item("ema_trend", result.ema_trend)?;
    output.set_item("divergence_messages", result.divergence_messages)?;
    output.set_item("divergence_summary", result.divergence_summary)?;
    Ok(output.unbind())
}

#[pymodule]
fn _rust(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(normalize_symbol_py, module)?)?;
    module.add_function(wrap_pyfunction!(fetch_klines, module)?)?;
    module.add_function(wrap_pyfunction!(fetch_klines_batch, module)?)?;
    module.add_function(wrap_pyfunction!(analyze_ohlcv, module)?)?;
    Ok(())
}
