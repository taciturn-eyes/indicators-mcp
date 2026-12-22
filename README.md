# Binance Futures Indicators MCP

本项目通过 MCP 提供币安永续合约的多品种雷达与单品种深度分析。

## 运行

```powershell
uv sync
uv run main.py
```

在 Cherry Studio 中将命令配置为项目虚拟环境的 Python，并将 `main.py` 作为参数。服务使用 stdio；修改工具后在 Cherry Studio 刷新或重连 MCP 服务。

## MCP 工具

- `scan_binance_futures`：默认并发扫描 BTC、ETH、XAU、CL、TQQQ、SOXL 的 1d 和 4h 雷达摘要。可传入逗号分隔的简称/合约代码及周期列表，例如 `intervals=["1d", "4h", "1h"]`。
- `analyze_binance_futures`：对单个品种按一个或多个周期生成 K 线与指标明细。

## 模块

- `src/market/`：Rust 异步 Binance Futures K 线客户端与行情模型。
- `src/indicators/`、`src/analysis.rs`：Rust 指标计算与市场分析组合。
- `src/python.rs`：PyO3 扩展接口；Python 的 `market_data.py` 和 `analysis.py` 通过该接口获取行情与计算指标。
- `indicators_mcp/analysis.py`、`radar.py`：保留 Python 报告排版、MCP 编排与并发扫描。
- `indicators_mcp/server.py`：MCP 工具注册；`main.py` 是启动入口。

## 测试

```powershell
uv run python -m unittest discover -s tests -v
```

## 配置
```json
{
  "mcpServers": {
    "indicators-mcp": {
      "command": "D:\\dev\\cmp_scripts\\indicators-mcp\\.venv\\Scripts\\python.exe",
      "args": [
        "D:\\dev\\cmp_scripts\\indicators-mcp\\main.py"
      ]
    }
  }
}
```