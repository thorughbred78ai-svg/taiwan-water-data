# MCP 調用說明 / MCP Invocation — taiwan-water-data

台灣即時水情 API 整合 SDK / Taiwan Realtime Water Data API Integration SDK · Creator: HHHuang · MIT

## 現況（誠實標示）/ Current state

**本 repo 未內建 MCP server**，也未發布 MCP 套件。服務本體是本機 HTTP（Rust axum，`http://127.0.0.1:8901`）；AI Agent 目前應直接以 HTTP/curl 呼叫（見 [../SKILL.md](../SKILL.md) 與 [../docs/API.md](../docs/API.md)）。若你的 MCP host 需要 tool 介面，可用任一通用 HTTP-to-MCP wrapper 把下表端點逐一映射為 tool；映射是呼叫端設定，不是本 repo 提供的程式。

**This repo does not ship an MCP server.** Call the local HTTP API directly, or map the endpoints below to tools with a generic HTTP-to-MCP wrapper on the caller side.

## 建議 tool 映射 / Suggested tool mapping

| Tool 名稱（建議） | 對應 HTTP | 用途 |
|---|---|---|
| `taiwan_water_data_get_api_health` | GET `/api/health` | 健康檢查 |
| `taiwan_water_data_get_api_sources` | GET `/api/sources` | 各來源狀態/站數/最新時間/快取年齡 |
| `taiwan_water_data_get_api_river_level` | GET `/api/river-level?county=&q=&limit=` | 河川/區排水位站 |
| `taiwan_water_data_get_api_groundwater` | GET `/api/groundwater?county=&q=&limit=` | 地下水位站 |
| `taiwan_water_data_get_api_watergate` | GET `/api/watergate?county=&q=&limit=` | 閘門站 |
| `taiwan_water_data_get_api_alerts` | GET `/api/alerts?category=&q=&limit=` | NCDR即時防災警戒 |
| `taiwan_water_data_get_api_reservoir` | GET `/api/reservoir?q=&limit=` | 水庫水情（蓄水率低到高） |
| `taiwan_water_data_post_api_cwa` | POST `/api/cwa` | CWA白名單資料集（自填金鑰） |

## Wrapper 設定要點 / Wrapper configuration notes

- Base URL 固定 `http://127.0.0.1:8901`；先以 `GET /api/health` 健康檢查，服務未啟動時回報錯誤，不要回傳假造資料。
- Tool 的 input schema 直接採 [../docs/API.md](../docs/API.md) 表格的「輸入」欄；輸出原樣回傳 JSON/CSV/GeoJSON，錯誤時回傳 HTTP 狀態碼與錯誤訊息。
- 寫入型端點（POST/PUT）若有覆寫或持久化效果，wrapper 應標示為需確認操作，不要自動重試。
- 金鑰類參數（如有）只能由使用者當次提供或經環境變數注入 wrapper，**不得**寫入 wrapper 設定檔後 commit、不得寫入本 repo 任何檔案；文件與範例一律佔位符。
- 服務僅綁 127.0.0.1；wrapper 與服務應在同一台機器，不要為了遠端 MCP 把服務改綁公網位址。

## 直接呼叫範例 / Direct call examples

```bash
curl http://127.0.0.1:8901/api/health
curl -G http://127.0.0.1:8901/api/river-level --data-urlencode 'county=<縣市名稱>' -d 'limit=20'
curl 'http://127.0.0.1:8901/api/reservoir?limit=10'
# CWA金鑰只放環境變數、勿寫入檔案/repo：
export CWA_AUTHORIZATION='<your-cwa-key>'
curl -X POST http://127.0.0.1:8901/api/cwa -H 'content-type: application/json' -d "{\"authorization\":\"$CWA_AUTHORIZATION\",\"dataset\":\"O-A0002-001\",\"limit\":5}"
```

## 限制 / Limitations

- 上游快取10分鐘，抓取失敗回舊快取並標stale；判讀前先看latest_timestamp/fresh_1h/stale，勿把舊值講成即時。
- CWA無金鑰上游回401；僅白名單4資料集。
- 即時水情為輔助資訊，防災決策以主管機關發布為準。
