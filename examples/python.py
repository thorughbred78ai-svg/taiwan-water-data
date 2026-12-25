"""Taiwan realtime water data SDK - Python example (stdlib only).

Start the service first:  cargo run --release   (http://127.0.0.1:8901)
"""
import json
import urllib.parse
import urllib.request

BASE = "http://127.0.0.1:8901"


def get(path, **params):
    url = BASE + path
    if params:
        url += "?" + urllib.parse.urlencode(params)
    with urllib.request.urlopen(url, timeout=30) as resp:
        return json.load(resp)


def main():
    sources = get("/api/sources")
    for s in sources["sources"]:
        print(s["id"], s["status"], s["count"], s["latest_timestamp"])

    river = get("/api/river-level", county="桃園市", limit=5)
    for st in river["stations"]:
        print(st["name"], st["county"], st["measurements"], st["latest_timestamp"])

    groundwater = get("/api/groundwater", limit=5)
    print("groundwater total", groundwater["total"], "fresh_1h", groundwater["fresh_1h"])

    reservoir = get("/api/reservoir")
    for r in reservoir["reservoirs"][:5]:  # lowest storage % first
        print(r["name"], r["storage_pct"], "%", r["observation_time"])

    alerts = get("/api/alerts", limit=5)
    for a in alerts["alerts"]:
        print(a["title"], a["agency"], a["updated"], a["link"])


if __name__ == "__main__":
    main()
