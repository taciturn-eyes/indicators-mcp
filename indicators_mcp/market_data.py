import pandas as pd

from . import _rust
from .config import KLINE_LIMIT


def _frame_from_records(rows: list[dict]) -> pd.DataFrame:
    df = pd.DataFrame.from_records(rows)
    for column in (
        "open_time",
        "open",
        "high",
        "low",
        "close",
        "volume",
        "close_time",
        "quote_vol",
        "trades",
        "taker_buy_base",
        "taker_buy_quote",
    ):
        df[column] = df[column].astype(float)
    df["time"] = pd.to_datetime(df["open_time"], unit="ms").dt.strftime("%m-%d %H:%M")
    return df


def normalize_symbol(symbol: str) -> str:
    return _rust.normalize_symbol_py(symbol)


def fetch_klines(symbol: str, interval: str, limit: int = KLINE_LIMIT) -> pd.DataFrame:
    rows = _rust.fetch_klines(normalize_symbol(symbol), interval, limit)
    return _frame_from_records(rows)


def fetch_klines_batch(symbol: str, intervals: list[str], limit: int = KLINE_LIMIT) -> list[dict]:
    symbol = normalize_symbol(symbol)
    normalized_intervals = [interval.strip() for interval in intervals]
    entries = _rust.fetch_klines_batch([(symbol, interval, limit) for interval in normalized_intervals])
    results = []
    for interval, entry in zip(normalized_intervals, entries):
        result = {"interval": interval}
        if "error" in entry:
            result["error"] = entry["error"]
        else:
            result["candles"] = _frame_from_records(entry["candles"])
        results.append(result)
    return results
