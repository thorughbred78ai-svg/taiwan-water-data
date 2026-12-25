# API 說明 / API Reference — taiwan-water-data

台灣即時水情 API 整合 SDK / Taiwan Realtime Water Data API Integration SDK · Creator: HHHuang · MIT

Base URL: `http://127.0.0.1:8901`（僅綁 127.0.0.1、無登入、無需 Authorization header；個別端點的金鑰需求見下表與限制）

統一免金鑰公開即時水情（水利署IoW、NCDR、水庫開放資料）為一致REST格式+儀表板；CWA需使用者自填金鑰、金鑰不落地不寫log。Normalized realtime water data; upstream cached 10 minutes, stale flagged.

## 啟動 / Run

```bash
cargo run --release   # http://127.0.0.1:8901
curl http://127.0.0.1:8901/api/health
```

環境變數 / Environment: `PORT`（預設8901）、`IDLE_TIMEOUT_SECS`（預設600，0停用）。需求：Rust toolchain與系統`curl`（上游抓取子程序）。CWA金鑰不經環境變數，由每次POST /api/cwa請求帶入。

## 端點 / Endpoints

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

## 輸入輸出 / Input & output

測站統一格式：station_id/name/county/town/basin/lat/lon/admin/measurements[{name,value,unit,timestamp}]/latest_timestamp/fresh_1h。範例見`examples/`（Python/JS/Rust）。

## 錯誤處理 / Errors

參數不合法時回 4xx 與 JSON 錯誤訊息（部分端點為中英雙語）；上游資料抓取失敗時，具快取的端點回舊快取並標示 `stale`，無快取時回 502 類錯誤。Agent 應把錯誤原文與狀態碼回報使用者，不要以猜測值替代。On error, report the status code and message verbatim; do not substitute guessed values.

## 限制與安全 / Limitations & safety

- 上游快取10分鐘，抓取失敗回舊快取並標stale；判讀前先看latest_timestamp/fresh_1h/stale，勿把舊值講成即時。
- CWA無金鑰上游回401；僅白名單4資料集。
- 即時水情為輔助資訊，防災決策以主管機關發布為準。

- 僅綁127.0.0.1。CWA金鑰僅隨單次請求轉送（curl stdin設定、不進命令列/log/檔案）；Agent勿把金鑰寫入SKILL/README/程式碼/commit/對話紀錄，範例一律用佔位符或環境變數。
- 金鑰/token 不得寫入 repo 或文件；範例一律佔位符。Never write keys/tokens into the repo or docs.
