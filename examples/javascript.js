// Taiwan realtime water data SDK - JavaScript example (Node 18+ / browser fetch).
// Start the service first:  cargo run --release   (http://127.0.0.1:8901)
const BASE = "http://127.0.0.1:8901";

async function get(path, params = {}) {
  const qs = new URLSearchParams(params).toString();
  const resp = await fetch(BASE + path + (qs ? `?${qs}` : ""));
  if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
  return resp.json();
}

const sources = await get("/api/sources");
for (const s of sources.sources) console.log(s.id, s.status, s.count);

const river = await get("/api/river-level", { county: "桃園市", limit: 5 });
for (const st of river.stations) {
  console.log(st.name, st.county, st.measurements, st.latest_timestamp);
}

const reservoir = await get("/api/reservoir");
for (const r of reservoir.reservoirs.slice(0, 5)) {
  console.log(r.name, r.storage_pct, "%");
}

const alerts = await get("/api/alerts", { limit: 5 });
for (const a of alerts.alerts) console.log(a.title, a.updated, a.link);

// CWA needs your own key; it is forwarded per request and never stored.
async function cwaRainfall(yourCwaKey) {
  const resp = await fetch(`${BASE}/api/cwa`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ authorization: yourCwaKey, dataset: "O-A0002-001", limit: 5 }),
  });
  return resp.json();
}
