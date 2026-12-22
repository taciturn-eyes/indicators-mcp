import unittest
from unittest.mock import patch

import numpy as np
import pandas as pd

from indicators_mcp.analysis import prepare_indicators
from indicators_mcp.banshen import detect_banshen_macd_divergence, summarize_macd_divergence
from indicators_mcp.config import KLINE_LIMIT
from indicators_mcp.macd import add_macd
from indicators_mcp.market_data import fetch_klines, fetch_klines_batch, normalize_symbol
from indicators_mcp.server import analyze_binance_futures
from indicators_mcp.trend import add_emas, describe_ema_trend
from indicators_mcp.volatility import calculate_atr
from indicators_mcp.wyckoff import tag_wyckoff_anomalies


class IndicatorTests(unittest.TestCase):
    def test_symbol_aliases_map_to_contract_codes(self):
        expected = {
            "BTC": "BTCUSDT",
            "ETH": "ETHUSDT",
            "XAU": "XAUUSDT",
            "CL": "CLUSDT",
            "TQQQ": "TQQQUSDT",
            "SOXL": "SOXLUSDT",
        }
        for alias, contract in expected.items():
            with self.subTest(alias=alias):
                self.assertEqual(normalize_symbol(alias.lower()), contract)
        self.assertEqual(normalize_symbol("BTCUSDT"), "BTCUSDT")

    def test_market_data_fetch_uses_rust_and_returns_dataframe(self):
        row = {
            "open_time": 1_700_000_000_000,
            "open": 10.0,
            "high": 12.0,
            "low": 9.0,
            "close": 11.0,
            "volume": 25.5,
            "close_time": 1_700_000_059_999,
            "quote_vol": 280.0,
            "trades": 12,
            "taker_buy_base": 14.5,
            "taker_buy_quote": 159.5,
            "ignore": "0",
        }
        with patch("indicators_mcp.market_data._rust.fetch_klines", return_value=[row]) as rust_fetch:
            candles = fetch_klines("btc", "1h", 360)

        rust_fetch.assert_called_once_with("BTCUSDT", "1h", 360)
        self.assertEqual(candles.loc[0, "close"], 11.0)
        self.assertEqual(candles.loc[0, "volume"], 25.5)
        self.assertEqual(candles.loc[0, "time"], "11-14 22:13")
        self.assertEqual(candles.loc[0, "quote_vol"], 280.0)
        self.assertEqual(candles.loc[0, "trades"], 12.0)

    def test_indicator_pipeline_includes_ema169_and_core_outputs(self):
        close = np.linspace(100, 125, 250)
        candles = pd.DataFrame(
            {
                "open": close - 0.1,
                "high": close + 0.3,
                "low": close - 0.3,
                "close": close,
                "volume": np.full(250, 100.0),
            }
        )

        result = prepare_indicators(candles)

        for column in ("EMA20", "EMA50", "EMA144", "EMA169", "EMA200", "DIF", "DEA", "MACD_Hist", "ATR14", "Wyckoff_Tag"):
            with self.subTest(column=column):
                self.assertIn(column, result.columns)
        self.assertTrue(np.isfinite(result["ATR14"].iloc[-1]))

    def test_rust_indicator_outputs_match_legacy_python_algorithms(self):
        index = np.arange(260, dtype=float)
        close = 100 + index * 0.04 + np.sin(index * 0.17) * 1.4 + np.cos(index * 0.047) * 0.7
        open_price = close + np.sin(index * 0.31) * 0.2
        candles = pd.DataFrame(
            {
                "open_time": (1_700_000_000_000 + index * 60_000).astype("int64"),
                "open": open_price,
                "high": np.maximum(open_price, close) + 0.2 + (index % 5) * 0.03,
                "low": np.minimum(open_price, close) - 0.2 - (index % 7) * 0.02,
                "close": close,
                "volume": 100 + (index % 13) * 7 + np.sin(index * 0.23) * 5,
            }
        )

        rust_result = prepare_indicators(candles.copy())
        legacy_result = candles.copy()
        legacy_result["time"] = pd.to_datetime(legacy_result["open_time"], unit="ms").dt.strftime("%m-%d %H:%M")
        add_emas(legacy_result)
        add_macd(legacy_result)
        legacy_result["ATR14"] = calculate_atr(legacy_result)
        tag_wyckoff_anomalies(legacy_result)

        for column in (
            "EMA20",
            "EMA50",
            "EMA144",
            "EMA169",
            "EMA200",
            "DIF",
            "DEA",
            "MACD_Hist",
            "ATR14",
        ):
            with self.subTest(column=column):
                np.testing.assert_allclose(
                    rust_result[column],
                    legacy_result[column],
                    rtol=1e-11,
                    atol=1e-11,
                    equal_nan=True,
                )
        np.testing.assert_allclose(
            rust_result["Vol_Ratio"],
            legacy_result["Vol_Ratio"],
            rtol=1e-10,
            atol=0.01,
            equal_nan=True,
        )
        self.assertEqual(rust_result["Wyckoff_Tag"].tolist(), legacy_result["Wyckoff_Tag"].tolist())
        self.assertEqual(
            rust_result.attrs["rust_analysis"]["ema_trend"],
            describe_ema_trend(legacy_result.iloc[-1]),
        )
        self.assertEqual(
            rust_result.attrs["rust_analysis"]["divergence_summary"],
            summarize_macd_divergence(legacy_result),
        )

    def test_batch_fetch_preserves_interval_order_and_local_errors(self):
        rows = [
            {
                "open_time": 1_700_000_000_000,
                "open": 10.0,
                "high": 12.0,
                "low": 9.0,
                "close": 11.0,
                "volume": 25.5,
                "close_time": 1_700_000_059_999,
                "quote_vol": 280.0,
                "trades": 12,
                "taker_buy_base": 14.5,
                "taker_buy_quote": 159.5,
                "ignore": "0",
            }
        ]
        entries = [
            {"symbol": "BTCUSDT", "interval": "1d", "candles": rows},
            {"symbol": "BTCUSDT", "interval": "4h", "error": "mock failure"},
            {"symbol": "BTCUSDT", "interval": "1h", "candles": rows},
        ]
        with patch("indicators_mcp.market_data._rust.fetch_klines_batch", return_value=entries) as batch_fetch:
            results = fetch_klines_batch("btc", ["1d", "4h", "1h"], KLINE_LIMIT)

        batch_fetch.assert_called_once_with(
            [
                ("BTCUSDT", "1d", KLINE_LIMIT),
                ("BTCUSDT", "4h", KLINE_LIMIT),
                ("BTCUSDT", "1h", KLINE_LIMIT),
            ]
        )
        self.assertEqual([result["interval"] for result in results], ["1d", "4h", "1h"])
        self.assertEqual(results[0]["candles"].loc[0, "close"], 11.0)
        self.assertEqual(results[1]["error"], "mock failure")

    def test_deep_analysis_uses_configured_kline_limit_and_batch_entry(self):
        with patch(
            "indicators_mcp.server.analyze_multiple_timeframes",
            return_value=["BTCUSDT report", "[4h] 获取失败: mock failure"],
        ) as analyze:
            report = analyze_binance_futures("btc", ["1d", "4h"])

        analyze.assert_called_once_with("btc", ["1d", "4h"], KLINE_LIMIT)
        self.assertIn("BTCUSDT report", report)
        self.assertIn("[4h] 获取失败", report)

    def test_batch_setup_failure_is_reported_for_each_requested_interval(self):
        with patch(
            "indicators_mcp.server.analyze_multiple_timeframes",
            side_effect=ValueError("invalid symbol"),
        ):
            report = analyze_binance_futures("", ["1d", "4h"])

        self.assertIn("[1d] 获取失败: invalid symbol", report)
        self.assertIn("[4h] 获取失败: invalid symbol", report)

    def test_ema_trend_uses_vegas_periods(self):
        bullish = pd.Series(
            {
                "EMA20": 5.0,
                "EMA50": 4.0,
                "EMA144": 3.0,
                "EMA169": 2.0,
                "EMA200": 1.0,
            }
        )
        self.assertIn("标准多头排列", describe_ema_trend(bullish))

    def test_wyckoff_tags_large_upper_wick_on_high_volume(self):
        candles = pd.DataFrame(
            {
                "open": [100.0] * 21,
                "high": [100.2] * 20 + [102.0],
                "low": [99.9] * 21,
                "close": [100.1] * 21,
                "volume": [100.0] * 20 + [500.0],
            }
        )
        tagged = tag_wyckoff_anomalies(candles)
        self.assertIn("放量长上影滞涨", tagged["Wyckoff_Tag"].iloc[-1])

    def test_banshen_summary_reports_triggered_divergence_compactly(self):
        candles = pd.DataFrame(
            {
                "MACD_Hist": [1.0, 2.0, 1.0, 0.0, 0.0, 0.5, 1.5, 0.5],
                "high": [12.0, 11.0, 10.0, 9.0, 9.0, 13.0, 12.0, 11.0],
                "low": [8.0] * 8,
                "time": [f"t{index}" for index in range(8)],
            }
        )
        signals = detect_banshen_macd_divergence(candles)
        self.assertIn("前高:12.0(t0)", signals[0])
        self.assertIn("顶背离/做空：已触发", summarize_macd_divergence(candles))

    def test_banshen_handles_empty_frame(self):
        candles = pd.DataFrame(columns=["MACD_Hist", "high", "low", "time"])
        self.assertIn("没有可用K线", detect_banshen_macd_divergence(candles)[0])


if __name__ == "__main__":
    unittest.main()
