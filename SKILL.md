---
name: taiwan-water-data
description: "Unified local REST API for Taiwan realtime water data: WRA IoW river/groundwater/watergate stations, NCDR alerts, reservoir status, and allowlisted CWA datasets with a user-supplied key. 使用者要查台灣河川/區排水位、地下水位、閘門、水庫水情、NCDR防災警戒，或以自備金鑰查CWA雨量/氣象站/天氣特報時。Use for Taiwan realtime river/groundwater/gate levels, reservoir status, NCDR alerts, or CWA queries with the user's own key."
---

# 台灣即時水情 API 整合 SDK（taiwan-water-data）

**Taiwan Realtime Water Data API Integration SDK** · Creator: HHHuang · License: MIT · Repo: https://github.com/thorughbred78ai-svg/taiwan-water-data

## 用途與觸發時機 / Purpose & when to use

統一免金鑰公開即時水情（水利署IoW、NCDR、水庫開放資料）為一致REST格式+儀表板；CWA需使用者自填金鑰、金鑰不落地不寫log。Normalized realtime water data; upstream cached 10 minutes, stale flagged.

觸發：使用者要查台灣河川/區排水位、地下水位、閘門、水庫水情、NCDR防災警戒，或以自備金鑰查CWA雨量/氣象站/天氣特報時。Use for Taiwan realtime river/groundwater/gate levels, reservoir status, NCDR alerts, or CWA queries with the user's own key.

## 安裝與啟動 / Install & run

```bash
git clone https://github.com/thorughbred78ai-svg/taiwan-water-data.git
cd taiwan-water-data
cargo run --release   # http://127.0.0.1:8901
# 或下載 GitHub Releases 的 Linux x86_64 binary 直接執行（若該 repo 有 release）
curl http://127.0.0.1:8901/api/health   # 先確認服務已啟動
```

環境變數 / Environment: `PORT`（預設8901）、`IDLE_TIMEOUT_SECS`（預設600，0停用）。需求：Rust toolchain與系統`curl`（上游抓取子程序）。CWA金鑰不經環境變數，由每次POST /api/cwa請求帶入。

服務僅綁 `127.0.0.1:8901`、無登入。Agent 呼叫前先打健康檢查；連不上時先啟動服務（或確認 socket activation），不要假造結果。The service binds localhost only; health-check before calling and never fabricate results if it is down.

## API 端點 / API endpoints

完整說明見 [docs/API.md](docs/API.md)；MCP 包裝方式見 [mcp/README.md](mcp/README.md)（本 repo 未內建 MCP server，以 HTTP 呼叫為準）。

| 方法 Method | 路徑 Path | 說明 Description | 輸入 Input | 輸出 Output |
|---|---|---|---|---|
| GET | `/` | 儀表板 Dashboard | - | HTML |
| GET | `/api/health` | 健康檢查 | - | JSON |
| GET | `/api/sources` | 各來源狀態/站數/最新時間/快取年齡 | - | JSON |
| GET | `/api/river-level?county=&q=&limit=` | 河川/區排水位站 | county縣市、q關鍵字、limit筆數 | JSON stations[]統一格式+total/returned/fresh_1h/latest_timestamp/stale/cache_age_secs/source |
| GET | `/api/groundwater?county=&q=&limit=` | 地下水位站 | 同上 | 同上 |
| GET | `/api/watergate?county=&q=&limit=` | 閘門站 | 同上 | 同上 |
| GET | `/api/alerts?category=&q=&limit=` | NCDR即時防災警戒 | category類別、q關鍵字、limit | JSON警戒清單（生效/失效、原文連結） |
| GET | `/api/reservoir?q=&limit=` | 水庫水情（蓄水率低到高） | q關鍵字、limit | JSON reservoirs[]：水位/有效蓄水量/storage_pct/進出流量 |
| POST | `/api/cwa` | CWA白名單資料集（自填金鑰） | `{"authorization":"<CWA金鑰>","dataset":"O-A0002-001","limit":5}`；dataset限O-A0002-001/O-A0001-001/W-C0033-001/W-C0033-002，limit夾1..100預設20 | JSON {source,dataset,success,data}；金鑰格式不符或dataset不在白名單回400 |

## curl 範例 / Examples

```bash
curl http://127.0.0.1:8901/api/health
curl -G http://127.0.0.1:8901/api/river-level --data-urlencode 'county=桃園市' -d 'limit=20'
curl 'http://127.0.0.1:8901/api/reservoir?limit=10'
# CWA金鑰只放環境變數、勿寫入檔案/repo：
export CWA_AUTHORIZATION='<your-cwa-key>'
curl -X POST http://127.0.0.1:8901/api/cwa -H 'content-type: application/json' -d "{\"authorization\":\"$CWA_AUTHORIZATION\",\"dataset\":\"O-A0002-001\",\"limit\":5}"
```

## 輸入輸出 / Input & output notes

測站統一格式：station_id/name/county/town/basin/lat/lon/admin/measurements[{name,value,unit,timestamp}]/latest_timestamp/fresh_1h。範例見`examples/`（Python/JS/Rust）。

## 限制 / Limitations

- 上游快取10分鐘，抓取失敗回舊快取並標stale；判讀前先看latest_timestamp/fresh_1h/stale，勿把舊值講成即時。
- CWA無金鑰上游回401；僅白名單4資料集。
- 即時水情為輔助資訊，防災決策以主管機關發布為準。

## 安全 / Safety

僅綁127.0.0.1。CWA金鑰僅隨單次請求轉送（curl stdin設定、不進命令列/log/檔案）；Agent勿把金鑰寫入SKILL/README/程式碼/commit/對話紀錄，範例一律用佔位符或環境變數。

- 不要把任何金鑰/token 寫入本檔、README、程式碼或 commit；需要金鑰時用環境變數或單次請求帶入，範例一律佔位符。Never commit keys/tokens; use environment variables or per-request fields with placeholders in docs.
- 本工具為輔助參考，AI 產出須經使用者專業判斷，不得作為行政處分/正式判定之唯一依據。AI output requires professional human judgment and must not be the sole basis for official decisions.

## 雙語摘要 / Bilingual summary

- 繁體中文：台灣即時水情 API 整合 SDK，本機 Rust axum 服務（`http://127.0.0.1:8901`），端點與限制如上表；先健康檢查、再呼叫、結果附限制說明。
- English: Taiwan Realtime Water Data API Integration SDK, a local Rust axum service at `http://127.0.0.1:8901`. Health-check first, call the endpoints above, and report results together with the stated limitations.
