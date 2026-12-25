#!/usr/bin/env python3
"""Offline unit tests for telegram/bot.py (mock API, no token, no network).

Run:  python3 -m unittest discover -s telegram -v
Creator: HHHuang. License: MIT.
"""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bot  # noqa: E402

ALLOWED = {111}


class BotTest(unittest.TestCase):
    def setUp(self):
        self.api = bot.MockApi()
        self.store = bot.Store()

    def cmd(self, text, chat_id=111):
        return bot.handle_command(text, chat_id, self.api, self.store, ALLOWED)

    def test_allowlist(self):
        self.assertIn("未授權", self.cmd("/reservoir", chat_id=999))
        self.assertIn("999", self.cmd("/start", chat_id=999))
        self.assertIn("/reservoir", self.cmd("/help"))

    def test_queries(self):
        self.assertIn("ok", self.cmd("/health"))
        self.assertIn("河川水位", self.cmd("/sources"))
        self.assertIn("範例站", self.cmd("/river 桃園市"))
        self.assertIn("範例站", self.cmd("/groundwater"))
        self.assertIn("範例站", self.cmd("/watergate 範例"))
        self.assertIn("石門水庫", self.cmd("/reservoir 石門"))
        self.assertIn("水庫放流", self.cmd("/alerts 水庫放流"))
        self.assertIn("不認識", self.cmd("/nope"))

    def test_subscribe_and_push_dedup(self):
        self.assertIn("已訂閱", self.cmd("/subscribe all"))
        # Pre-existing alert / low reservoir were baselined on subscribe.
        self.assertEqual(bot.check_pushes(self.api, self.store), [])
        self.api.alerts.append({
            "id": "MOCK_2", "title": "降雨警戒", "agency": "CWA",
            "effective": "", "expires": "",
            "updated": "2026-01-01T09:00:00+08:00",
            "link": "https://example.invalid/alert/MOCK_2"})
        pushes = bot.check_pushes(self.api, self.store)
        self.assertEqual(len(pushes), 1)
        self.assertEqual(pushes[0][0], 111)
        self.assertEqual(bot.check_pushes(self.api, self.store), [])
        self.assertIn("alerts", self.cmd("/status"))
        self.assertIn("（無）", self.cmd("/unsubscribe all"))

    def test_low_reservoir_crossing_only(self):
        self.cmd("/subscribe reservoir")
        self.api.reservoirs[0]["storage_pct"] = 5.0
        self.assertEqual(len(bot.check_pushes(self.api, self.store)), 1)
        # Still low on the next check: no repeat notification.
        self.assertEqual(bot.check_pushes(self.api, self.store), [])
        # Recovers, then drops again: notifies again.
        self.api.reservoirs[0]["storage_pct"] = 80.0
        self.assertEqual(bot.check_pushes(self.api, self.store), [])
        self.api.reservoirs[0]["storage_pct"] = 5.0
        self.assertEqual(len(bot.check_pushes(self.api, self.store)), 1)

    def test_push_once_first_run_baselines(self):
        # Cron-style recipient with no prior subscription: first check
        # baselines existing alerts, only later new alerts are pushed.
        self.assertEqual(
            bot.check_pushes(self.api, self.store,
                             extra_alert_chat_ids={222}), [])
        self.api.alerts.append({
            "id": "MOCK_3", "title": "強風特報", "agency": "CWA",
            "effective": "", "expires": "",
            "updated": "2026-01-01T10:00:00+08:00",
            "link": "https://example.invalid/alert/MOCK_3"})
        pushes = bot.check_pushes(self.api, self.store,
                                  extra_alert_chat_ids={222})
        self.assertEqual([(cid) for cid, _ in pushes], [222])

    def test_parse_chat_ids_ignores_placeholders(self):
        self.assertEqual(bot.parse_chat_ids("111, 222 <your-chat-id>"),
                         {111, 222})
        self.assertEqual(bot.parse_chat_ids(""), set())


if __name__ == "__main__":
    unittest.main()
