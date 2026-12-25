#!/usr/bin/env python3
"""Telegram bot example for taiwan-water-data (Python standard library only).

Queries the local taiwan-water-data API (default http://127.0.0.1:8901) from
Telegram commands and can push new NCDR alerts / low-storage reservoir
notices to subscribed chats.

Security:
  * The bot token is read ONLY from the TELEGRAM_BOT_TOKEN environment
    variable. Never put it in this repo, in code, or in a committed file.
  * Only chat ids listed in TELEGRAM_ALLOWED_CHAT_IDS may query data or
    subscribe. Everyone else gets a refusal (``/start`` merely echoes the
    sender's own chat id so the owner can fill in the allowlist).
  * The water API stays bound to 127.0.0.1; this bot runs on the same host.

Usage:
  export TELEGRAM_BOT_TOKEN='<your-telegram-bot-token>'
  export TELEGRAM_ALLOWED_CHAT_IDS='<your-chat-id>'
  python3 telegram/bot.py                # long-polling bot + push loop
  python3 telegram/bot.py --push-once    # one push check (cron friendly)
  python3 telegram/bot.py --mock --dry-run '/reservoir' '/alerts'
  python3 telegram/bot.py --self-test    # offline mock checks, no token

Creator: HHHuang. License: MIT.
"""

import argparse
import json
import os
import sys
import threading
import time
import urllib.error
import urllib.parse
import urllib.request

DEFAULT_API_BASE = "http://127.0.0.1:8901"
DEFAULT_STATE_FILE = os.path.join(
    os.path.expanduser("~"), ".local", "state",
    "taiwan-water-data", "telegram-subscriptions.json")
TOPICS = ("alerts", "reservoir")
MAX_MESSAGE_CHARS = 4000

HELP_TEXT = """台灣即時水情 Bot / Taiwan realtime water bot
/health — 服務健康檢查 / service health
/sources — 資料來源狀態 / data source status
/river [縣市|關鍵字] — 河川/區排水位，如 /river 桃園市
/groundwater [縣市|關鍵字] — 地下水位
/watergate [縣市|關鍵字] — 閘門
/reservoir [關鍵字] — 水庫水情（蓄水率低到高），如 /reservoir 石門
/alerts [類別|關鍵字] — NCDR 防災警戒，如 /alerts 水庫放流
/subscribe [alerts|reservoir|all] — 訂閱推播（預設 all）
/unsubscribe [alerts|reservoir|all] — 取消訂閱
/status — 我的訂閱狀態
/help — 本說明
資料為公開即時資料整合，防災決策請以主管機關最新公告為準。"""


# --------------------------------------------------------------------------
# Configuration helpers
# --------------------------------------------------------------------------

def parse_chat_ids(raw):
    """Parse a comma/space separated chat-id list into a set of ints."""
    ids = set()
    for part in (raw or "").replace(",", " ").split():
        try:
            ids.add(int(part))
        except ValueError:
            continue  # ignore placeholders / typos rather than crash
    return ids


def is_allowed(chat_id, allowed_ids):
    return chat_id in allowed_ids


# --------------------------------------------------------------------------
# Local water API client (+ mock for dry-run / tests)
# --------------------------------------------------------------------------

class ApiClient:
    def __init__(self, base=DEFAULT_API_BASE, timeout=30):
        self.base = base.rstrip("/")
        self.timeout = timeout

    def get(self, path, **params):
        url = self.base + path
        params = {k: v for k, v in params.items() if v not in (None, "")}
        if params:
            url += "?" + urllib.parse.urlencode(params)
        with urllib.request.urlopen(url, timeout=self.timeout) as resp:
            return json.load(resp)


class MockApi:
    """Canned responses shaped like the real API, for --mock / tests."""

    def __init__(self):
        self.alerts = [{
            "id": "MOCK_1", "title": "水庫放流", "agency": "WRA",
            "effective": "2026/01/01 上午 08:00:00",
            "expires": "2026/01/01 上午 11:00:00",
            "updated": "2026-01-01T08:00:00+08:00",
            "link": "https://example.invalid/alert/MOCK_1",
        }]
        self.reservoirs = [
            {"name": "石門水庫", "storage_pct": 55.5, "water_level_m": 240.1,
             "effective_storage_10k_m3": 11000.0, "inflow_cms": 12.3,
             "total_outflow_cms": 10.0,
             "observation_time": "2026-01-01T08:00:00"},
            {"name": "範例水庫", "storage_pct": 10.0, "water_level_m": 100.0,
             "effective_storage_10k_m3": 100.0, "inflow_cms": 0.5,
             "total_outflow_cms": 0.4,
             "observation_time": "2026-01-01T08:00:00"},
        ]

    def get(self, path, **params):
        if path == "/api/health":
            return {"status": "ok", "service": "taiwan-water-data",
                    "version": "mock"}
        if path == "/api/sources":
            return {"sources": [{
                "id": "river-level", "name": "河川水位", "status": "ok",
                "count": 1712, "latest_timestamp": "2026-01-01T08:00:00"}]}
        if path in ("/api/river-level", "/api/groundwater", "/api/watergate"):
            return {"total": 1, "returned": 1, "stale": False, "stations": [{
                "name": "範例站", "county": params.get("county") or "桃園市",
                "town": "範例區", "latest_timestamp": "2026-01-01T08:00:00",
                "fresh_1h": True,
                "measurements": [{"name": "水位", "value": 1.23,
                                  "unit": "m",
                                  "timestamp": "2026-01-01T08:00:00"}]}]}
        if path == "/api/reservoir":
            rows = self.reservoirs
            q = params.get("q") or ""
            if q:
                rows = [r for r in rows if q in (r.get("name") or "")]
            return {"total": len(rows), "stale": False,
                    "latest_observation_time": "2026-01-01T08:00:00",
                    "reservoirs": rows}
        if path == "/api/alerts":
            rows = self.alerts
            q = params.get("category") or params.get("q") or ""
            if q:
                rows = [a for a in rows if q in (a.get("title") or "")]
            return {"total": len(rows), "stale": False, "alerts": rows}
        raise ValueError("unknown mock path: " + path)


# --------------------------------------------------------------------------
# Subscription store (state file lives outside the repo by default)
# --------------------------------------------------------------------------

class Store:
    def __init__(self, path=None):
        self.path = path
        self.data = {"subscriptions": {}, "seen_alert_ids": [],
                     "low_reservoirs": [], "alerts_baselined": False}
        if path and os.path.exists(path):
            try:
                with open(path, encoding="utf-8") as fh:
                    loaded = json.load(fh)
                if isinstance(loaded, dict):
                    self.data.update(loaded)
            except (OSError, ValueError):
                pass  # corrupt state: start clean rather than crash

    def save(self):
        if not self.path:
            return
        os.makedirs(os.path.dirname(self.path) or ".", exist_ok=True)
        tmp = self.path + ".tmp"
        with open(tmp, "w", encoding="utf-8") as fh:
            json.dump(self.data, fh, ensure_ascii=False, indent=2)
        os.replace(tmp, self.path)

    def topics_for(self, chat_id):
        return list(self.data["subscriptions"].get(str(chat_id), []))

    def subscribe(self, chat_id, topics):
        current = set(self.topics_for(chat_id)) | set(topics)
        self.data["subscriptions"][str(chat_id)] = sorted(current)
        return sorted(current)

    def unsubscribe(self, chat_id, topics):
        current = set(self.topics_for(chat_id)) - set(topics)
        if current:
            self.data["subscriptions"][str(chat_id)] = sorted(current)
        else:
            self.data["subscriptions"].pop(str(chat_id), None)
        return sorted(current)

    def subscribers(self, topic):
        return [int(cid) for cid, topics in
                self.data["subscriptions"].items() if topic in topics]


# --------------------------------------------------------------------------
# Formatting (plain text; no parse_mode, so API text needs no escaping)
# --------------------------------------------------------------------------

def _fmt(value, suffix=""):
    return "—" if value is None else "%s%s" % (value, suffix)


def format_stations(title, data):
    lines = ["%s（共 %s 站，顯示 %s%s）" % (
        title, data.get("total", "?"), data.get("returned", "?"),
        "，舊快取 stale" if data.get("stale") else "")]
    for st in data.get("stations", []):
        meas = "；".join(
            "%s %s%s" % (m.get("name", ""), _fmt(m.get("value")),
                         m.get("unit") or "")
            for m in st.get("measurements", [])) or "無測值"
        lines.append("・%s（%s%s）%s｜%s%s" % (
            st.get("name") or "?", st.get("county") or "",
            st.get("town") or "", meas,
            st.get("latest_timestamp") or "無時間",
            "" if st.get("fresh_1h") else "（逾1小時）"))
    if not data.get("stations"):
        lines.append("查無測站，請換縣市或關鍵字。")
    return "\n".join(lines)


def format_reservoirs(data):
    lines = ["水庫水情（蓄水率低到高，共 %s 座%s）" % (
        data.get("total", "?"), "，舊快取 stale" if data.get("stale") else "")]
    for r in data.get("reservoirs", []):
        lines.append("・%s 蓄水率 %s｜水位 %s m｜有效蓄水量 %s 萬m³｜"
                     "進 %s / 出 %s cms｜%s" % (
                         r.get("name") or r.get("reservoir_id") or "?",
                         _fmt(r.get("storage_pct"), "%"),
                         _fmt(r.get("water_level_m")),
                         _fmt(r.get("effective_storage_10k_m3")),
                         _fmt(r.get("inflow_cms")),
                         _fmt(r.get("total_outflow_cms")),
                         r.get("observation_time") or ""))
    if not data.get("reservoirs"):
        lines.append("查無水庫，請換關鍵字。")
    return "\n".join(lines)


def format_alerts(data):
    lines = ["NCDR 防災警戒（共 %s 則%s）" % (
        data.get("total", "?"), "，舊快取 stale" if data.get("stale") else "")]
    for a in data.get("alerts", []):
        lines.append("・[%s] %s（%s）生效 %s ～ 失效 %s\n  %s" % (
            a.get("title") or "?", a.get("agency") or "",
            a.get("updated") or "", a.get("effective") or "",
            a.get("expires") or "", a.get("link") or ""))
    if not data.get("alerts"):
        lines.append("目前無符合的警戒。")
    return "\n".join(lines)


def format_sources(data):
    lines = ["資料來源狀態"]
    for s in data.get("sources", []):
        lines.append("・%s：%s，%s 筆，最新 %s" % (
            s.get("name") or s.get("id") or "?", s.get("status") or "?",
            _fmt(s.get("count")), s.get("latest_timestamp") or "—"))
    return "\n".join(lines)


# --------------------------------------------------------------------------
# Command handling
# --------------------------------------------------------------------------

def _station_params(arg):
    """A county/city name filters by county; anything else is a keyword."""
    if not arg:
        return {"limit": 10}
    if arg.endswith(("市", "縣")):
        return {"county": arg, "limit": 10}
    return {"q": arg, "limit": 10}


def _parse_topics(arg):
    arg = (arg or "all").strip().lower()
    if arg in ("all", ""):
        return list(TOPICS)
    if arg in TOPICS:
        return [arg]
    return None


def _seed_push_baseline(api, store, topics, low_pct):
    """Mark current alerts / low reservoirs as seen so subscribing does
    not immediately flood the chat with pre-existing items."""
    try:
        if "alerts" in topics:
            data = api.get("/api/alerts", limit=100)
            seen = set(store.data["seen_alert_ids"])
            seen.update(a["id"] for a in data.get("alerts", []) if a.get("id"))
            store.data["seen_alert_ids"] = sorted(seen)[-500:]
            store.data["alerts_baselined"] = True
        if "reservoir" in topics:
            data = api.get("/api/reservoir", limit=100)
            low = set(store.data["low_reservoirs"])
            low.update(r.get("name") or r.get("reservoir_id")
                       for r in data.get("reservoirs", [])
                       if r.get("storage_pct") is not None
                       and r["storage_pct"] < low_pct)
            store.data["low_reservoirs"] = sorted(x for x in low if x)
    except Exception:
        pass  # baseline is best-effort; the push loop dedups anyway


def handle_command(text, chat_id, api, store, allowed_ids, low_pct=20.0):
    """Return the reply text for one incoming message (never sends)."""
    parts = (text or "").strip().split(None, 1)
    if not parts:
        return None
    command = parts[0].lower().split("@", 1)[0]  # strip @botname in groups
    arg = parts[1].strip() if len(parts) > 1 else ""

    if command == "/start":
        if is_allowed(chat_id, allowed_ids):
            return HELP_TEXT
        return ("你的 chat id 是 %s。\n請管理員把此 id 加入環境變數 "
                "TELEGRAM_ALLOWED_CHAT_IDS 後重啟 Bot；未列入白名單前"
                "無法查詢資料或訂閱推播。" % chat_id)
    if not is_allowed(chat_id, allowed_ids):
        return "未授權：此 chat id 不在白名單（TELEGRAM_ALLOWED_CHAT_IDS）。"

    try:
        if command == "/help":
            return HELP_TEXT
        if command == "/health":
            d = api.get("/api/health")
            return "服務狀態：%s（%s v%s）" % (
                d.get("status"), d.get("service"), d.get("version"))
        if command == "/sources":
            return format_sources(api.get("/api/sources"))
        if command == "/river":
            return format_stations(
                "河川/區排水位",
                api.get("/api/river-level", **_station_params(arg)))
        if command == "/groundwater":
            return format_stations(
                "地下水位", api.get("/api/groundwater", **_station_params(arg)))
        if command == "/watergate":
            return format_stations(
                "閘門", api.get("/api/watergate", **_station_params(arg)))
        if command == "/reservoir":
            return format_reservoirs(api.get("/api/reservoir", q=arg, limit=10))
        if command == "/alerts":
            return format_alerts(api.get("/api/alerts", category=arg, limit=10))
        if command in ("/subscribe", "/unsubscribe"):
            topics = _parse_topics(arg)
            if topics is None:
                return "主題請用 alerts、reservoir 或 all。"
            if command == "/subscribe":
                _seed_push_baseline(api, store, topics, low_pct)
                current = store.subscribe(chat_id, topics)
                verb = "已訂閱"
            else:
                current = store.unsubscribe(chat_id, topics)
                verb = "已取消訂閱"
            store.save()
            return "%s：%s。目前訂閱：%s" % (
                verb, "、".join(topics), "、".join(current) or "（無）")
        if command == "/status":
            current = store.topics_for(chat_id)
            return "目前訂閱：%s" % ("、".join(current) or "（無）")
    except Exception as exc:  # API down etc.: report, never fabricate data
        return "查詢失敗：%s（請確認本機 taiwan-water-data 服務已啟動）" % exc
    return "不認識的指令，輸入 /help 查看清單。"


# --------------------------------------------------------------------------
# Subscription push check (used by the polling loop and --push-once)
# --------------------------------------------------------------------------

def check_pushes(api, store, low_pct=20.0, extra_alert_chat_ids=()):
    """Return [(chat_id, text), ...] for NEW alerts / newly-low reservoirs.

    Mutates the store's seen/low sets; the caller decides whether to save
    (dry-run callers do not). Recipients come from subscriptions, plus
    ``extra_alert_chat_ids`` for cron-style --push-once runs.
    """
    messages = []

    alert_recipients = sorted(set(store.subscribers("alerts"))
                              | set(extra_alert_chat_ids))
    if alert_recipients:
        data = api.get("/api/alerts", limit=100)
        seen = set(store.data["seen_alert_ids"])
        # First ever check (e.g. cron --push-once with no prior subscribe)
        # only baselines existing alerts instead of flooding the chat.
        fresh = [a for a in data.get("alerts", [])
                 if a.get("id") and a["id"] not in seen] \
            if store.data.get("alerts_baselined") else []
        store.data["alerts_baselined"] = True
        seen.update(a["id"] for a in data.get("alerts", []) if a.get("id"))
        store.data["seen_alert_ids"] = sorted(seen)[-500:]
        for alert in fresh:
            text = "【新警戒】%s" % format_alerts(
                {"total": 1, "alerts": [alert]})
            messages.extend((cid, text) for cid in alert_recipients)

    reservoir_recipients = store.subscribers("reservoir")
    if reservoir_recipients:
        data = api.get("/api/reservoir", limit=100)
        previously_low = set(store.data["low_reservoirs"])
        now_low = {}
        for r in data.get("reservoirs", []):
            name = r.get("name") or r.get("reservoir_id")
            if (name and r.get("storage_pct") is not None
                    and r["storage_pct"] < low_pct):
                now_low[name] = r
        store.data["low_reservoirs"] = sorted(now_low)
        for name, r in sorted(now_low.items()):
            if name in previously_low:
                continue  # already notified; re-arm only after recovery
            text = ("【水庫低蓄水】%s 蓄水率 %s（門檻 %s%%）｜水位 %s m｜%s"
                    % (name, _fmt(r.get("storage_pct"), "%"), low_pct,
                       _fmt(r.get("water_level_m")),
                       r.get("observation_time") or ""))
            messages.extend((cid, text) for cid in reservoir_recipients)
    return messages


# --------------------------------------------------------------------------
# Telegram transport (token only from the environment, never logged)
# --------------------------------------------------------------------------

class TelegramClient:
    def __init__(self, token, timeout=35):
        self._base = "https://api.telegram.org/bot" + token
        self.timeout = timeout

    def call(self, method, **params):
        body = urllib.parse.urlencode(params).encode()
        req = urllib.request.Request(self._base + "/" + method, data=body)
        try:
            with urllib.request.urlopen(req, timeout=self.timeout) as resp:
                payload = json.load(resp)
        except urllib.error.HTTPError as exc:
            # Do not include the URL: it contains the token.
            raise RuntimeError("Telegram %s HTTP %s" % (method, exc.code))
        if not payload.get("ok"):
            raise RuntimeError("Telegram %s failed: %s"
                               % (method, payload.get("description")))
        return payload.get("result")

    def send(self, chat_id, text):
        self.call("sendMessage", chat_id=chat_id,
                  text=text[:MAX_MESSAGE_CHARS],
                  disable_web_page_preview="true")


def run_bot(token, api, store, allowed_ids, low_pct, poll_interval):
    tg = TelegramClient(token)
    if not allowed_ids:
        print("警告：TELEGRAM_ALLOWED_CHAT_IDS 未設定，僅 /start 會回覆"
              " chat id，其餘指令一律拒絕。", file=sys.stderr)

    def push_loop():
        while True:
            time.sleep(poll_interval)
            try:
                for chat_id, text in check_pushes(api, store, low_pct):
                    if is_allowed(chat_id, allowed_ids):
                        tg.send(chat_id, text)
                store.save()
            except Exception as exc:
                print("推播檢查失敗：%s" % exc, file=sys.stderr)

    threading.Thread(target=push_loop, daemon=True).start()
    offset = None
    print("Bot 啟動，long polling 中（Ctrl+C 結束）")
    while True:
        try:
            updates = tg.call("getUpdates", timeout=30,
                              **({"offset": offset} if offset else {}))
        except Exception as exc:
            print("getUpdates 失敗：%s" % exc, file=sys.stderr)
            time.sleep(5)
            continue
        for update in updates or []:
            offset = update["update_id"] + 1
            message = update.get("message") or {}
            chat_id = (message.get("chat") or {}).get("id")
            if chat_id is None or not message.get("text"):
                continue
            reply = handle_command(message["text"], chat_id, api, store,
                                   allowed_ids, low_pct)
            if reply:
                try:
                    tg.send(chat_id, reply)
                except Exception as exc:
                    print("sendMessage 失敗：%s" % exc, file=sys.stderr)


# --------------------------------------------------------------------------
# CLI
# --------------------------------------------------------------------------

def self_test():
    api = MockApi()
    store = Store()
    allowed = {111}
    checks = []

    def expect(name, condition):
        checks.append((name, bool(condition)))

    expect("unauthorized denied",
           "未授權" in handle_command("/reservoir", 999, api, store, allowed))
    expect("start echoes own chat id",
           "999" in handle_command("/start", 999, api, store, allowed))
    expect("help lists commands",
           "/reservoir" in handle_command("/help", 111, api, store, allowed))
    expect("reservoir query",
           "石門水庫" in handle_command("/reservoir 石門", 111, api, store,
                                        allowed))
    expect("river county query",
           "範例站" in handle_command("/river 桃園市", 111, api, store,
                                      allowed))
    expect("alerts query",
           "水庫放流" in handle_command("/alerts", 111, api, store, allowed))
    expect("subscribe",
           "已訂閱" in handle_command("/subscribe all", 111, api, store,
                                      allowed))
    expect("no push for pre-existing items",
           check_pushes(api, store) == [])
    api.alerts.append({
        "id": "MOCK_2", "title": "降雨警戒", "agency": "CWA",
        "effective": "", "expires": "", "updated": "2026-01-01T09:00:00+08:00",
        "link": "https://example.invalid/alert/MOCK_2"})
    api.reservoirs[0]["storage_pct"] = 5.0  # 石門 drops below threshold
    pushes = check_pushes(api, store)
    expect("new alert + low reservoir pushed", len(pushes) == 2)
    expect("push dedup on re-check", check_pushes(api, store) == [])
    expect("unsubscribe",
           "（無）" in handle_command("/unsubscribe all", 111, api, store,
                                     allowed))

    failed = [name for name, ok in checks if not ok]
    for name, ok in checks:
        print("%s %s" % ("PASS" if ok else "FAIL", name))
    if failed:
        print("self-test FAILED: %s" % ", ".join(failed))
        return 1
    print("self-test OK (%d checks)" % len(checks))
    return 0


def main(argv=None):
    parser = argparse.ArgumentParser(
        description="Telegram bot example for taiwan-water-data")
    parser.add_argument("--mock", action="store_true",
                        help="use canned API data (no local service needed)")
    parser.add_argument("--dry-run", action="store_true",
                        help="print replies/pushes instead of sending")
    parser.add_argument("--push-once", action="store_true",
                        help="run one subscription push check and exit")
    parser.add_argument("--self-test", action="store_true",
                        help="offline mock checks; needs no token")
    parser.add_argument("--chat-id", type=int, default=111,
                        help="chat id used by --dry-run commands")
    parser.add_argument("commands", nargs="*",
                        help="commands to run under --dry-run, e.g. '/alerts'")
    args = parser.parse_args(argv)

    if args.self_test:
        return self_test()

    api = MockApi() if args.mock else ApiClient(
        os.environ.get("WATER_API_BASE", DEFAULT_API_BASE))
    allowed_ids = parse_chat_ids(os.environ.get("TELEGRAM_ALLOWED_CHAT_IDS"))
    low_pct = float(os.environ.get("RESERVOIR_LOW_PCT", "20"))
    state_file = os.environ.get("TELEGRAM_STATE_FILE", DEFAULT_STATE_FILE)
    store = Store(None if args.dry_run else state_file)

    if args.dry_run and args.commands:
        allowed_ids = allowed_ids | {args.chat_id}
        for command in args.commands:
            print("> %s" % command)
            print(handle_command(command, args.chat_id, api, store,
                                 allowed_ids, low_pct))
            print()
        return 0

    if args.push_once:
        extra = parse_chat_ids(os.environ.get("TELEGRAM_PUSH_CHAT_IDS"))
        extra = {cid for cid in extra
                 if not allowed_ids or is_allowed(cid, allowed_ids)}
        messages = check_pushes(api, store, low_pct, extra)
        if args.dry_run:
            for chat_id, text in messages:
                print("[dry-run -> %s] %s" % (chat_id, text))
            print("dry-run：%d 則推播（未送出、未寫入狀態）" % len(messages))
            return 0
        token = os.environ.get("TELEGRAM_BOT_TOKEN", "")
        if not token:
            print("錯誤：請先設定環境變數 TELEGRAM_BOT_TOKEN", file=sys.stderr)
            return 2
        tg = TelegramClient(token)
        for chat_id, text in messages:
            tg.send(chat_id, text)
        store.save()
        print("推播完成：%d 則" % len(messages))
        return 0

    token = os.environ.get("TELEGRAM_BOT_TOKEN", "")
    if not token:
        print("錯誤：請先設定環境變數 TELEGRAM_BOT_TOKEN"
              "（勿寫入 repo；見 telegram/README.md）", file=sys.stderr)
        return 2
    poll_interval = max(60, int(os.environ.get(
        "TELEGRAM_POLL_INTERVAL_SECS", "600")))
    try:
        run_bot(token, api, store, allowed_ids, low_pct, poll_interval)
    except KeyboardInterrupt:
        print("已停止")
    return 0


if __name__ == "__main__":
    sys.exit(main())
