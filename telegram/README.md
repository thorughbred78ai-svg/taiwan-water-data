# Telegram Bot 範例 / Telegram Bot Example — taiwan-water-data

[繁體中文](#繁體中文) | [English](#english)

台灣即時水情 API 整合 SDK / Taiwan Realtime Water Data API Integration SDK · Creator: HHHuang · MIT

## 繁體中文

以 Python 標準函式庫（免 pip 安裝）寫成的 Telegram Bot 範例：用 Bot 指令查詢
本機 taiwan-water-data API（預設 `http://127.0.0.1:8901`），並可訂閱推播
新 NCDR 防災警戒與水庫低蓄水通知。Bot 與水情服務跑在同一台機器，
水情服務維持只綁 127.0.0.1，不需對外開埠。

### 安全原則（先讀）

- **Bot token 只放環境變數** `TELEGRAM_BOT_TOKEN`，絕不寫入程式碼、
  README、`.env` 範例或任何 commit；本目錄只提供佔位符範例
  [`.env.example`](.env.example)。
- **chat id 白名單** `TELEGRAM_ALLOWED_CHAT_IDS`（逗號分隔）：只有名單內的
  chat 能查詢資料與訂閱推播；名單外一律拒絕（`/start` 只回覆對方自己的
  chat id，方便管理員填白名單）。未設定白名單時 Bot 仍可啟動，但所有
  資料指令都會被拒絕。
- 訂閱狀態預設存在 repo 外的
  `~/.local/state/taiwan-water-data/telegram-subscriptions.json`
  （可用 `TELEGRAM_STATE_FILE` 改路徑），不會進版控。

### 指令清單

| 指令 | 說明 | 對應本機 API |
|---|---|---|
| `/start`、`/help` | 說明（未授權時 `/start` 回覆自己的 chat id） | — |
| `/health` | 服務健康檢查 | `GET /api/health` |
| `/sources` | 資料來源狀態 | `GET /api/sources` |
| `/river [縣市\|關鍵字]` | 河川/區排水位，如 `/river <縣市名稱>` | `GET /api/river-level` |
| `/groundwater [縣市\|關鍵字]` | 地下水位 | `GET /api/groundwater` |
| `/watergate [縣市\|關鍵字]` | 閘門 | `GET /api/watergate` |
| `/reservoir [關鍵字]` | 水庫水情（蓄水率低到高），如 `/reservoir 石門` | `GET /api/reservoir` |
| `/alerts [類別\|關鍵字]` | NCDR 防災警戒，如 `/alerts 水庫放流` | `GET /api/alerts` |
| `/subscribe [alerts\|reservoir\|all]` | 訂閱推播（預設 `all`） | — |
| `/unsubscribe [alerts\|reservoir\|all]` | 取消訂閱 | — |
| `/status` | 我的訂閱狀態 | — |

測站指令參數以「市/縣」結尾時以縣市篩選，否則以關鍵字搜尋；每次最多
回 10 筆，並標示測值時間、逾 1 小時與舊快取（`stale`）狀態。

### 訂閱推播

- `alerts`：每 `TELEGRAM_POLL_INTERVAL_SECS` 秒（預設 600，與上游快取
  10 分鐘一致）檢查一次，只推**訂閱之後新出現**的警戒（以警戒 id 去重；
  訂閱當下會先把現有警戒設為已讀基準，不會一訂閱就被舊警戒洗版）。
- `reservoir`：水庫蓄水率**跌破** `RESERVOIR_LOW_PCT`（預設 20%）時推播
  一次；持續低水位不重複推，回復到門檻以上後再次跌破才會再推。
- 不想常駐 Bot 時可用 cron 模式單次檢查（收件者為已訂閱者，加上
  `TELEGRAM_PUSH_CHAT_IDS` 指定的 chat，仍受白名單約束；首次執行只建立已讀基準、不推播既有警戒）：

```bash
TELEGRAM_BOT_TOKEN='<your-telegram-bot-token>' \
TELEGRAM_ALLOWED_CHAT_IDS='<your-chat-id>' \
TELEGRAM_PUSH_CHAT_IDS='<your-chat-id>' \
python3 telegram/bot.py --push-once
# crontab 範例（每 10 分鐘；token 請放在權限 600 的環境檔由 cron 載入，勿寫進 crontab 明文以外的版控檔案）
# */10 * * * * cd /path/to/taiwan-water-data && set -a && . ~/.config/taiwan-water-data/telegram.env && python3 telegram/bot.py --push-once
```

### 設定與啟動

1. 在 Telegram 向 **@BotFather** 建立自己的 Bot，取得 token
   （token 只存在你自己的環境，不要貼到任何 repo 或公開對話）。
2. 啟動本機水情服務：`cargo run --release`（`http://127.0.0.1:8901`）。
3. 設定環境變數並啟動 Bot（先不設白名單也可以）：

```bash
export TELEGRAM_BOT_TOKEN='<your-telegram-bot-token>'
python3 telegram/bot.py
```

4. 在 Telegram 對你的 Bot 傳 `/start`，Bot 會回覆你的 chat id；
   把它填入白名單後重啟：

```bash
export TELEGRAM_ALLOWED_CHAT_IDS='<your-chat-id>'
python3 telegram/bot.py
```

5. 傳 `/help` 確認指令、`/reservoir 石門` 試查詢、`/subscribe all` 訂閱推播。

選填環境變數：`WATER_API_BASE`（預設 `http://127.0.0.1:8901`）、
`TELEGRAM_POLL_INTERVAL_SECS`（預設 600，最小 60）、`RESERVOIR_LOW_PCT`
（預設 20）、`TELEGRAM_STATE_FILE`、`TELEGRAM_PUSH_CHAT_IDS`。
完整佔位符範例見 [`.env.example`](.env.example)；真實值請放在 repo 外
（例如 `~/.config/taiwan-water-data/telegram.env`，權限 600）。

### 離線測試（免 token、免網路）

```bash
python3 telegram/bot.py --self-test
python3 telegram/bot.py --mock --dry-run '/reservoir 石門' '/alerts' '/subscribe all' '/status'
python3 telegram/bot.py --mock --dry-run --push-once
python3 -m unittest discover -s telegram -v
```

`--mock` 使用內建假資料（形狀同真實 API）；`--dry-run` 只印出回覆/推播
內容，不送 Telegram、不寫訂閱狀態。拿掉 `--mock` 後 `--dry-run` 會查
本機真實 API 但仍不送出，可用來驗證查詢格式。

### 限制

- 單一程序 long polling 範例：同一 token 同時只能跑一個 Bot 實例。
- 推播頻率受上游快取（10 分鐘）限制；警戒/水庫資料為公開即時資料整合，
  防災決策請以主管機關最新公告為準並經專業判斷。
- Bot 只查詢本機 API，不提供 CWA 自填金鑰查詢（金鑰不經 Telegram 傳送）。

## English

A Telegram bot example in pure Python standard library (no pip installs):
query the local taiwan-water-data API (default `http://127.0.0.1:8901`)
from bot commands, and subscribe to push notifications for new NCDR
disaster alerts and low-storage reservoirs. The bot runs on the same host
as the water service, which stays bound to 127.0.0.1 — no inbound port
needs to be opened.

### Security first

- **The bot token lives only in the `TELEGRAM_BOT_TOKEN` environment
  variable.** Never put it in code, docs, or any commit; this directory
  ships placeholders only ([`.env.example`](.env.example)).
- **Chat-id allowlist** `TELEGRAM_ALLOWED_CHAT_IDS` (comma separated):
  only listed chats may query data or subscribe. Everyone else is refused
  (`/start` merely echoes the sender's own chat id so the owner can fill
  in the allowlist). With no allowlist set the bot still starts, but every
  data command is refused.
- Subscription state defaults to
  `~/.local/state/taiwan-water-data/telegram-subscriptions.json`
  (override with `TELEGRAM_STATE_FILE`), outside the repo.

### Commands

| Command | Description | Local API |
|---|---|---|
| `/start`, `/help` | Help (unauthorized `/start` echoes your chat id) | — |
| `/health` | Service health | `GET /api/health` |
| `/sources` | Data source status | `GET /api/sources` |
| `/river [county\|keyword]` | River/drainage level, e.g. `/river <county>` | `GET /api/river-level` |
| `/groundwater [county\|keyword]` | Groundwater level | `GET /api/groundwater` |
| `/watergate [county\|keyword]` | Water gates | `GET /api/watergate` |
| `/reservoir [keyword]` | Reservoir status, lowest storage first | `GET /api/reservoir` |
| `/alerts [category\|keyword]` | NCDR disaster alerts | `GET /api/alerts` |
| `/subscribe [alerts\|reservoir\|all]` | Subscribe to pushes (default `all`) | — |
| `/unsubscribe [alerts\|reservoir\|all]` | Unsubscribe | — |
| `/status` | My subscriptions | — |

Station arguments ending in 市/縣 filter by county; anything else is a
keyword search. Replies show at most 10 rows with measurement times,
older-than-1-hour markers, and stale-cache flags.

### Subscription pushes

- `alerts`: checked every `TELEGRAM_POLL_INTERVAL_SECS` seconds (default
  600, matching the 10-minute upstream cache). Only alerts that appear
  **after** subscribing are pushed (deduplicated by alert id; subscribing
  baselines existing alerts as seen, so you are not flooded with old ones).
- `reservoir`: pushed once when a reservoir's storage **drops below**
  `RESERVOIR_LOW_PCT` (default 20%). Staying low does not re-notify;
  recovering above the threshold re-arms it.
- Prefer cron over a resident bot? Run one check at a time (recipients:
  subscribers plus `TELEGRAM_PUSH_CHAT_IDS`, still allowlist-checked;
  the first run only baselines existing alerts and pushes nothing):

```bash
TELEGRAM_BOT_TOKEN='<your-telegram-bot-token>' \
TELEGRAM_ALLOWED_CHAT_IDS='<your-chat-id>' \
TELEGRAM_PUSH_CHAT_IDS='<your-chat-id>' \
python3 telegram/bot.py --push-once
```

### Setup

1. Create your own bot with **@BotFather** on Telegram and get its token
   (keep the token in your own environment only).
2. Start the local water service: `cargo run --release`
   (`http://127.0.0.1:8901`).
3. Set the token and start the bot (allowlist may come later):

```bash
export TELEGRAM_BOT_TOKEN='<your-telegram-bot-token>'
python3 telegram/bot.py
```

4. Send `/start` to your bot; it replies with your chat id. Put it in the
   allowlist and restart:

```bash
export TELEGRAM_ALLOWED_CHAT_IDS='<your-chat-id>'
python3 telegram/bot.py
```

5. Try `/help`, `/reservoir 石門`, and `/subscribe all`.

Optional environment variables: `WATER_API_BASE` (default
`http://127.0.0.1:8901`), `TELEGRAM_POLL_INTERVAL_SECS` (default 600,
minimum 60), `RESERVOIR_LOW_PCT` (default 20), `TELEGRAM_STATE_FILE`,
`TELEGRAM_PUSH_CHAT_IDS`. See [`.env.example`](.env.example) for
placeholders; keep real values outside the repo (e.g.
`~/.config/taiwan-water-data/telegram.env`, mode 600).

### Offline tests (no token, no network)

```bash
python3 telegram/bot.py --self-test
python3 telegram/bot.py --mock --dry-run '/reservoir 石門' '/alerts' '/subscribe all' '/status'
python3 telegram/bot.py --mock --dry-run --push-once
python3 -m unittest discover -s telegram -v
```

`--mock` uses built-in canned data shaped like the real API; `--dry-run`
prints replies/pushes without sending anything or writing state. Dropping
`--mock` makes `--dry-run` query the real local API (still not sending),
which is handy for checking reply formats.

### Limitations

- Single-process long-polling example: one bot instance per token.
- Push cadence is bounded by the 10-minute upstream cache. Alert and
  reservoir data are integrated public realtime data; disaster decisions
  must follow the latest official announcements and professional judgment.
- The bot only queries the local API; it intentionally offers no CWA
  bring-your-own-key query (keys should not travel through Telegram).
