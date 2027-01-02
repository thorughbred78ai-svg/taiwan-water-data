# Taiwan Water Data SDK — Realtime water APIs, unified

> **Maintenance status: frozen / 維護狀態：凍結。** No new features; security/dependency fixes only. For active development see [taiwan-water-hub](https://github.com/thorughbred78ai-svg/taiwan-water-hub) (Taiwan Water Hub). 本專案已凍結新功能，僅修安全與依賴問題；現役開發請見 [taiwan-water-hub](https://github.com/thorughbred78ai-svg/taiwan-water-hub)。


> **Pain point:** Every Taiwan water API has its own shape. This SDK unifies WRA IoW river/groundwater levels, NCDR alerts and reservoir status.

[English](#english) | [繁體中文](#zh-tw)

**One-line install:** `git clone https://github.com/thorughbred78ai-svg/taiwan-water-data && cd taiwan-water-data && cargo run --release → http://127.0.0.1:8901`

![screenshot](docs/screenshot.png)

**Ecosystem:** [Taiwan GIS AI](https://github.com/thorughbred78ai-svg/taiwan-gis-ai) · [Gov Data MCP](https://github.com/thorughbred78ai-svg/taiwan-gov-data-mcp) · [Showcase](https://thorughbred78ai-svg.github.io/)

---

<a id="zh-tw"></a>

# 台灣即時水情 API 整合 SDK（taiwan-water-data）

[繁體中文](#繁體中文) | [English](#english)

## 繁體中文

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE) [![Release](https://img.shields.io/github/v/release/thorughbred78ai-svg/taiwan-water-data)](https://github.com/thorughbred78ai-svg/taiwan-water-data/releases) [![Rust](https://img.shields.io/badge/Rust-axum-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)

![主畫面截圖 Screenshot](docs/screenshot.png)

**一行啟動 / Quick start：** `git clone https://github.com/thorughbred78ai-svg/taiwan-water-data.git && cd taiwan-water-data && cargo run --release`，然後開啟 <http://127.0.0.1:8901>。預編譯 binary（Linux x86_64）見 [Releases](https://github.com/thorughbred78ai-svg/taiwan-water-data/releases)。

創作者：HHHuang。授權：MIT（見 LICENSE）。

Rust axum 單一服務，統一整合台灣免金鑰公開即時水情資料，提供 REST API 與儀表板；需金鑰的中央氣象署 CWA 資料以使用者自填金鑰查詢，金鑰不落地、不寫入紀錄。

## 資料來源（實測）

以下來源於 2026-12-25 實測，免金鑰可取得即時資料才列入；無金鑰回 401 者列為自填金鑰：

| 來源 | 上游 | 金鑰 | 實測結果（2026-12-25 上午） | 本服務 API |
|---|---|---|---|---|
| 水利署 IoW 河川/區排水位 | `iot.wra.gov.tw/river/stations`（可加 `?countyName=`） | 免 | 200，全台 1,712 站，最新測值約 11:04 | `GET /api/river-level` |
| 水利署 IoW 地下水位 | `iot.wra.gov.tw/groundwaterlevel/stations` | 免 | 200，全台 782 站，最新測值約 11:00 | `GET /api/groundwater` |
| 水利署 IoW 閘門 | `iot.wra.gov.tw/watergate/stations` | 免 | 200，全台 245 站，最新測值約 11:05 | `GET /api/watergate` |
| NCDR 即時防災警戒 | `alerts.ncdr.nat.gov.tw/RssAtomFeed.ashx`（Atom/CAP） | 免 | 200，106 則（水庫放流、強風、降雨等） | `GET /api/alerts` |
| 水利署開放資料 水庫水情 | `opendata.wra.gov.tw/api/v2/2be9044c-…` | 免 | 200，52 座水庫最新觀測（約 10:00） | `GET /api/reservoir` |
| 水利署開放資料 水庫營運資料 | `opendata.wra.gov.tw/api/v2/51023e88-…` | 免 | 200，68 筆名稱/容量對照 | （併入 `/api/reservoir`） |
| 中央氣象署 CWA 開放資料 | `opendata.cwa.gov.tw/api/v1/rest/datastore/…` | 自填 | 無金鑰實測 401 | `POST /api/cwa` |

上游資料由服務端快取 10 分鐘；抓取失敗回舊快取並標示 `stale`。

## 功能

- 資料來源狀態卡：每來源狀態、站數/筆數、最新資料時間、快取年齡（`GET /api/sources`）
- 河川水位 / 地下水位：縣市篩選、關鍵字搜尋、最新測值與 1 小時新鮮度標示
- 水庫水情：水位、有效蓄水量、蓄水率（有效蓄水量 ÷ 總容量）條圖、進/出流量，依蓄水率低到高排序
- 防災警戒：NCDR 警戒清單、類別篩選、生效/失效時間與原文連結
- CWA 自填金鑰：雨量（O-A0002-001）、氣象站（O-A0001-001）、天氣特報（W-C0033-001/002）白名單資料集；金鑰僅隨本次查詢轉送（經 curl stdin 設定，不出現在命令列參數），本服務不儲存、不寫 log
- SDK 用法：儀表板內建 REST 端點與 Python / JavaScript / Rust 範例，完整範例在 [`examples/`](examples/)

## 語言切換

頁首有 **繁中 / EN** 按鈕，可即時切換繁體中文/English：介面字串、來源卡、表格標題與動態摘要雙語，偏好存 localStorage（`taiwan-water-data-lang`），動態載入內容以 MutationObserver 即時翻譯。測站、水庫、縣市等專有名詞與 API 回傳資料維持原文，僅前端顯示翻譯。

## REST API

```text
GET  /api/health
GET  /api/sources                                   # 來源狀態
GET  /api/river-level?county=<縣市名稱>&q=&limit=200    # 河川/區排水位站
GET  /api/groundwater?county=&q=&limit=200          # 地下水位站
GET  /api/watergate?county=&q=&limit=200            # 閘門站
GET  /api/alerts?category=水庫放流&limit=100        # NCDR 警戒
GET  /api/reservoir?q=石門&limit=100                # 水庫水情（蓄水率低到高）
POST /api/cwa  {"authorization":"你的CWA金鑰","dataset":"O-A0002-001","limit":5}
```

測站回傳統一格式：`station_id / name / county / town / basin / lat / lon / admin / measurements[{name,value,unit,timestamp}] / latest_timestamp / fresh_1h`，並附 `total / returned / fresh_1h / latest_timestamp / stale / cache_age_secs / source / upstream_url`。

## SDK 範例

- Python（標準函式庫）：[`examples/python.py`](examples/python.py)
- JavaScript（Node 18+ / 瀏覽器 fetch）：[`examples/javascript.js`](examples/javascript.js)
- Rust（std-only，可 `cargo run --example rust_client`）：[`examples/rust_client.rs`](examples/rust_client.rs)

```python
import json, urllib.request
with urllib.request.urlopen("http://127.0.0.1:8901/api/reservoir", timeout=30) as r:
    data = json.load(r)
for row in data["reservoirs"][:5]:
    print(row["name"], row["storage_pct"], "%")
```

## Telegram Bot 範例

[`telegram/`](telegram/) 提供 Python 標準函式庫 Bot 範例：以 `/river`、`/reservoir`、`/alerts` 等指令查詢本機 API，並可 `/subscribe` 訂閱新 NCDR 警戒與水庫低蓄水推播（或以 `--push-once` 搭配 cron）。Bot token 只放環境變數 `TELEGRAM_BOT_TOKEN`、不入 repo；只有 `TELEGRAM_ALLOWED_CHAT_IDS` 白名單內的 chat 能查詢與訂閱。設定、指令清單與離線 mock/dry-run 測試見 [telegram/README.md](telegram/README.md)。

## 建置與執行

需求：Rust toolchain、系統 `curl`（上游抓取以 curl 子程序進行，免額外 HTTP 相依）。

```bash
cargo build --release
./target/release/taiwan-water-data
# 開啟 http://127.0.0.1:8901（PORT 環境變數可改埠，預設綁 127.0.0.1:8901）
cargo test
```

## systemd socket activation（閒置自動停）

程式支援 systemd socket activation（無額外依賴）：由 `taiwan-water-data.socket`
常駐監聽 `127.0.0.1:8901`，第一個連線進來才喚醒 `taiwan-water-data.service`
（systemd 以 fd 3 傳入 listening socket，程式偵測 `LISTEN_FDS` 後接手）；
閒置超過 `IDLE_TIMEOUT_SECS` 秒（service 預設 600，設 0 停用）程式自行
以 exit 0 結束（`Restart=on-failure` 不會重啟），socket 仍在，下次連線
再喚醒。直接執行 binary（無 `LISTEN_FDS`）則照常自行 bind。

unit 範例在 [`systemd/`](systemd/)：

```bash
cp systemd/taiwan-water-data.service systemd/taiwan-water-data.socket ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user disable --now taiwan-water-data.service   # service 不要 enable
systemctl --user enable --now taiwan-water-data.socket     # 只 enable socket
curl http://127.0.0.1:8901/                   # 首次連線喚醒
```

## 記憶體分配器

全域分配器採 [mimalloc](https://github.com/microsoft/mimalloc)（feature `mimalloc`，預設啟用）；以 `cargo build --release --no-default-features` 可改回系統分配器。小型服務建議設定環境變數 `MIMALLOC_ARENA_EAGER_COMMIT=0` 與 `MIMALLOC_PURGE_DELAY=0` 降低閒置 RSS（systemd unit 已設定）。

## 限制

- 上游為公開資料，更新頻率與可用性由原機關決定；部分測站無即時測值（佔位時間戳已排除，標示無測值）
- 水庫水情上游僅代碼，名稱/容量由營運資料對照併入；少數水庫無對照，名稱與蓄水率留空
- NCDR feed 僅提供警戒摘要與 CAP 原文連結，完整內容請開啟原文
- CWA 金鑰需使用者自行申請；本服務僅轉送查詢，不代管金鑰
- 資料著作權歸原提供機關所有；本工具僅供查詢整合參考，防災決策請以主管機關最新公告為準並經專業判斷

## English

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE) [![Release](https://img.shields.io/github/v/release/thorughbred78ai-svg/taiwan-water-data)](https://github.com/thorughbred78ai-svg/taiwan-water-data/releases) [![Rust](https://img.shields.io/badge/Rust-axum-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)

![Screenshot](docs/screenshot.png)

**Quick start:** `git clone https://github.com/thorughbred78ai-svg/taiwan-water-data.git && cd taiwan-water-data && cargo run --release`, then open <http://127.0.0.1:8901>. A prebuilt Linux x86_64 binary is on [Releases](https://github.com/thorughbred78ai-svg/taiwan-water-data/releases).

Creator: HHHuang. License: MIT OR Apache-2.0 (see LICENSE).

A single Rust axum service that unifies Taiwan's key-free public realtime water data behind one REST API and dashboard. CWA (Central Weather Administration) data, which requires a key, is queried with your own key, forwarded per request and never stored or logged.

## Data sources (verified live)

Verified on 2026-12-25; only sources that returned realtime data without a key are listed as key-free. A source returning HTTP 401 without a key is bring-your-own-key:

| Source | Upstream | Key | Verified result (2026-12-25 morning) | This service |
|---|---|---|---|---|
| WRA IoW river/drainage level | `iot.wra.gov.tw/river/stations` (optional `?countyName=`) | None | 200, 1,712 stations island-wide, latest ~11:04 | `GET /api/river-level` |
| WRA IoW groundwater level | `iot.wra.gov.tw/groundwaterlevel/stations` | None | 200, 782 stations, latest ~11:00 | `GET /api/groundwater` |
| WRA IoW water gates | `iot.wra.gov.tw/watergate/stations` | None | 200, 245 stations, latest ~11:05 | `GET /api/watergate` |
| NCDR realtime disaster alerts | `alerts.ncdr.nat.gov.tw/RssAtomFeed.ashx` (Atom/CAP) | None | 200, 106 alerts (reservoir discharge, strong wind, rainfall, …) | `GET /api/alerts` |
| WRA open data reservoir status | `opendata.wra.gov.tw/api/v2/2be9044c-…` | None | 200, latest observation for 52 reservoirs (~10:00) | `GET /api/reservoir` |
| WRA open data reservoir operations | `opendata.wra.gov.tw/api/v2/51023e88-…` | None | 200, 68 name/capacity records | (merged into `/api/reservoir`) |
| CWA open data | `opendata.cwa.gov.tw/api/v1/rest/datastore/…` | Your key | 401 without a key (verified) | `POST /api/cwa` |

Upstream responses are cached server-side for 10 minutes; on fetch failure the stale cache is returned and marked `stale`.

## Features

- Source status cards: per-source status, station/record count, latest data time, cache age (`GET /api/sources`)
- River level / groundwater: county filter, keyword search, latest measurement with a within-1-hour freshness marker
- Reservoir status: water level, effective storage, storage % (effective storage ÷ total capacity) bar chart, inflow/outflow, sorted lowest storage first
- Disaster alerts: NCDR alert list with category filter, effective/expires times and source links
- CWA with your key: allowlisted datasets — rainfall (O-A0002-001), weather stations (O-A0001-001), weather warnings (W-C0033-001/002). The key is forwarded for that request only (via curl stdin config, never in process arguments) and is neither stored nor logged
- SDK usage: REST endpoints plus Python / JavaScript / Rust examples in the dashboard, full code in [`examples/`](examples/)

## Language switching

The **繁中 / EN** button in the header switches Traditional Chinese / English instantly: UI strings, source cards, table headers and dynamic summaries are bilingual, the preference is stored in localStorage (`taiwan-water-data-lang`), and dynamically loaded content is translated via MutationObserver. Proper names (stations, reservoirs, counties) and API payloads stay in the original language; only the frontend display is translated.

## REST API

```text
GET  /api/health
GET  /api/sources                                   # source status
GET  /api/river-level?county=&q=&limit=200          # river/drainage level stations
GET  /api/groundwater?county=&q=&limit=200          # groundwater stations
GET  /api/watergate?county=&q=&limit=200            # water gate stations
GET  /api/alerts?category=&limit=100                # NCDR alerts
GET  /api/reservoir?q=&limit=100                    # reservoir status, lowest storage first
POST /api/cwa  {"authorization":"YOUR_CWA_KEY","dataset":"O-A0002-001","limit":5}
```

Stations use one normalized shape: `station_id / name / county / town / basin / lat / lon / admin / measurements[{name,value,unit,timestamp}] / latest_timestamp / fresh_1h`, plus `total / returned / fresh_1h / latest_timestamp / stale / cache_age_secs / source / upstream_url`.

## SDK examples

- Python (standard library): [`examples/python.py`](examples/python.py)
- JavaScript (Node 18+ / browser fetch): [`examples/javascript.js`](examples/javascript.js)
- Rust (std-only, `cargo run --example rust_client`): [`examples/rust_client.rs`](examples/rust_client.rs)

```python
import json, urllib.request
with urllib.request.urlopen("http://127.0.0.1:8901/api/reservoir", timeout=30) as r:
    data = json.load(r)
for row in data["reservoirs"][:5]:
    print(row["name"], row["storage_pct"], "%")
```

## Telegram bot example

[`telegram/`](telegram/) contains a Python standard-library bot example: query the local API with `/river`, `/reservoir`, `/alerts` and similar commands, and `/subscribe` to pushes for new NCDR alerts and low-storage reservoirs (or run `--push-once` from cron). The bot token lives only in the `TELEGRAM_BOT_TOKEN` environment variable, never in the repo; only chats in the `TELEGRAM_ALLOWED_CHAT_IDS` allowlist may query or subscribe. See [telegram/README.md](telegram/README.md) for setup, the command list, and offline mock/dry-run tests.

## Build and run

Requirements: Rust toolchain and system `curl` (upstream fetching shells out to curl, avoiding extra HTTP dependencies).

```bash
cargo build --release
./target/release/taiwan-water-data
# Open http://127.0.0.1:8901 (PORT env var changes the port; binds 127.0.0.1:8901 by default)
cargo test
```

## systemd socket activation (idle auto-stop)

The program supports systemd socket activation with no extra dependencies:
`taiwan-water-data.socket` listens on `127.0.0.1:8901` and wakes
`taiwan-water-data.service` on the first connection (systemd passes the
listening socket as fd 3; the program detects `LISTEN_FDS` and takes over).
After `IDLE_TIMEOUT_SECS` idle seconds (600 in the service unit, 0 disables)
the program exits with code 0 (`Restart=on-failure` does not restart it);
the socket stays and the next connection wakes it again. Running the binary
directly (no `LISTEN_FDS`) binds the port itself as usual.

Example units are in [`systemd/`](systemd/):

```bash
cp systemd/taiwan-water-data.service systemd/taiwan-water-data.socket ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user disable --now taiwan-water-data.service   # do not enable the service
systemctl --user enable --now taiwan-water-data.socket     # enable only the socket
curl http://127.0.0.1:8901/                   # first connection wakes it
```

## Memory allocator

The global allocator is [mimalloc](https://github.com/microsoft/mimalloc) (feature `mimalloc`, on by default); build with `cargo build --release --no-default-features` to use the system allocator. For small services, `MIMALLOC_ARENA_EAGER_COMMIT=0` and `MIMALLOC_PURGE_DELAY=0` reduce idle RSS (already set in the systemd unit).

## Limitations

- Upstream data is public; update frequency and availability are decided by the providing agencies. Some stations have no realtime measurement (placeholder timestamps are excluded and shown as no data)
- The reservoir status feed carries codes only; names/capacity are merged from the operations dataset. A few reservoirs have no match, leaving name and storage % blank
- The NCDR feed provides alert summaries and CAP source links; open the source for full content
- A CWA key must be obtained by the user; this service only forwards queries and never custodies keys
- Data copyright belongs to the providing agencies. This tool is for query and integration reference only; disaster decisions must follow the latest official announcements and professional judgment

<!-- related-projects -->
## 相關專案 / Related projects

- 台灣水資源開放系列入口 / Taiwan Water Open Series portal: https://github.com/thorughbred78ai-svg/taiwan-water-open-series
- 全部公開專案 / All public projects: https://github.com/thorughbred78ai-svg?tab=repositories
- 創作者 / Creator: HHHuang（MIT License）


## AI Agent / Skill / MCP

AI Agent 使用說明見 [SKILL.md](SKILL.md)（用途、觸發時機、端點表、curl 範例、限制與安全）；完整 API 說明見 [docs/API.md](docs/API.md)；MCP 調用方式（本 repo 未內建 MCP server，以 HTTP 呼叫或通用 wrapper 映射）見 [mcp/README.md](mcp/README.md)。服務本機位址 `http://127.0.0.1:8901`，呼叫前先 `curl http://127.0.0.1:8901/api/health`。

For AI agents: see [SKILL.md](SKILL.md), [docs/API.md](docs/API.md), and [mcp/README.md](mcp/README.md) (no built-in MCP server; call the local HTTP API at `http://127.0.0.1:8901` or map it with a generic wrapper).

## Bind address / 綁定位址

By default the server binds `127.0.0.1` on its default port. Set `PORT` to change the port, or `BIND_ADDR=host:port` to override the full bind address (e.g. `BIND_ADDR=127.0.0.1:9000`). If the address is already in use, the program prints an error and exits non-zero. Binding a non-loopback address exposes the service to your network — do so only intentionally.

預設綁定 `127.0.0.1` 與預設埠。可用 `PORT` 改埠，或以 `BIND_ADDR=host:port` 覆寫完整綁定位址（例如 `BIND_ADDR=127.0.0.1:9000`）。位址已被占用時，程式會印出錯誤並以非零狀態退出。綁定非 loopback 位址會將服務暴露於網路，請僅在有意為之時使用。

## Batch A flagship parity / 旗艦比照改版 (2026-12-31, unreleased / 未發布)

- 日夜主題：Primer 色票 + Linear 字體/圓角/陰影，右下角切換鈕（附加 CSS/JS，
  不改原版面結構與操作），localStorage `hhhuang-theme`，預設跟隨系統。
  Day/night Primer+Linear theme via additive CSS/JS; original layout/operations unchanged.
- 六語 UI（部分翻譯）：繁體中文/English/日本語/한국어/Français/Deutsch，
  僅 AI 狀態卡與主要文案；未譯內容維持繁中/英文並如實標示。README 另有
  ja/ko/fr/de 摘要存根（非全文）。Six-language UI is partial, labelled honestly.
- 本機 AI 狀態卡：`GET /api/ai/status`、`POST /api/ai/start|stop`（僅切換本服務
  AI 閘門，不啟停共用 Ollama）；負載/溫度自動降載（≥85°C 小模型、≥90°C 延後
  推論且不升級雲端）；讀不到負載/溫度 = `cannot_judge`，不代表閒置/安全。
  AI 輸出需專家最終判斷，不取代專業判斷。
- 證據/PMTiles 標示：`GET /api/evidence` 公布證據類別（observed/satellite/
  model/registry/statistics/cannot_judge）；本套為 GIS 相關，PMTiles 單檔圖磚尚未整合，明示 cannot_judge 不假造，既有圖層維持原狀。
- 離線行為：本機服務（127.0.0.1:8901）可離線啟動；CDN/圖磚/上游即時資料
  需連網，斷網時可能空白、缺漏或過期，不得視為即時或安全結論
  （cannot_judge ≠ 安全）。未提供 service worker（除非本套另有說明）。
  Offline: local service starts offline; CDN/tiles/upstream data need connectivity.
- 截圖：docs/screenshot.png 存在，但為改版前擷取、本批未重拍，日夜主題外觀以實機為準（缺口如實）。
- 授權/作者：MIT · HHHuang。無密鑰、無個資；金鑰一律由使用者本機填入。
