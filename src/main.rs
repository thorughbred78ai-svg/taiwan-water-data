// 台灣即時水情 API 整合 SDK / Taiwan Realtime Water Data API Integration SDK
// Creator: HHHuang. License: MIT.
//
// 統一整合免金鑰公開資料（2026-12-25 實測可用才列入）：
//   - 經濟部水利署水資源物聯網 IoW（iot.wra.gov.tw）河川/區排水位、地下水位、閘門
//   - 國家災害防救科技中心 NCDR 即時防災資訊 Atom/CAP feed（alerts.ncdr.nat.gov.tw）
//   - 水利署開放資料平台（opendata.wra.gov.tw）水庫水情 + 水庫營運資料（名稱/容量對照）
// 需金鑰來源：中央氣象署 CWA 開放資料（opendata.cwa.gov.tw，無金鑰實測回 401）。
//   使用者於前端自填金鑰，經 POST body 轉送查詢；金鑰不寫入檔案、不寫 log、
//   不經命令列參數（以 curl stdin 設定傳入，避免出現在 process list）。
//
// 上游抓取以系統 curl 子程序進行（與同系列專案一致，免額外 HTTP 相依）；
// 服務端快取 10 分鐘，抓取失敗回舊快取（若有）並標示 stale。

// 全域記憶體分配器：mimalloc（可用 --no-default-features 關閉）。
#[cfg(feature = "mimalloc")]
service_core::define_global_allocator!();

use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::{Html, IntoResponse, Json},
    routing::{get, post},
    Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const INDEX: &str = include_str!("index.html");
const CACHE_TTL_SECS: u64 = 600;

const IOW_RIVER: &str = "https://iot.wra.gov.tw/river/stations";
const IOW_GROUNDWATER: &str = "https://iot.wra.gov.tw/groundwaterlevel/stations";
const IOW_WATERGATE: &str = "https://iot.wra.gov.tw/watergate/stations";
const NCDR_FEED: &str = "https://alerts.ncdr.nat.gov.tw/RssAtomFeed.ashx";
// 水利署開放資料：水庫水情（即時水位/有效蓄水量/進出流量，僅代碼無名稱）
const WRA_RESERVOIR: &str =
    "https://opendata.wra.gov.tw/api/v2/2be9044c-6e44-4856-aad5-dd108c2e6679?format=JSON";
// 水利署開放資料：水庫營運資料（名稱/總容量/滿水位等對照）
const WRA_RESERVOIR_OPS: &str =
    "https://opendata.wra.gov.tw/api/v2/51023e88-4c76-4dbc-bbb9-470da690d539?format=JSON&size=1000";

#[derive(Clone)]
struct App {
    // url -> (fetched_at, body)
    cache: Arc<Mutex<HashMap<String, (Instant, String)>>>,
}

// ---------- upstream fetch (curl subprocess, cached) ----------

async fn curl_text(url: &str) -> Result<String, String> {
    let out = tokio::process::Command::new("curl")
        .args([
            "-sL",
            "-m",
            "30",
            "-A",
            "taiwan-water-data/1.0 (+https://github.com/thorughbred78ai-svg/taiwan-water-data)",
            url,
        ])
        .output()
        .await
        .map_err(|e| format!("curl spawn failed: {e}"))?;
    if out.stdout.is_empty() {
        return Err(format!(
            "upstream empty response (curl exit {:?})",
            out.status.code()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Returns (body, stale, cache_age_secs).
async fn fetch_cached(app: &App, url: &str) -> Result<(String, bool, u64), String> {
    {
        let cache = app.cache.lock().unwrap();
        if let Some((at, body)) = cache.get(url) {
            let age = at.elapsed().as_secs();
            if age < CACHE_TTL_SECS {
                return Ok((body.clone(), false, age));
            }
        }
    }
    match curl_text(url).await {
        Ok(body) => {
            app.cache
                .lock()
                .unwrap()
                .insert(url.to_string(), (Instant::now(), body.clone()));
            Ok((body, false, 0))
        }
        Err(e) => {
            let cache = app.cache.lock().unwrap();
            if let Some((at, body)) = cache.get(url) {
                Ok((body.clone(), true, at.elapsed().as_secs()))
            } else {
                Err(e)
            }
        }
    }
}

fn percent_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn now_epoch() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    tw_data_utils::days_from_civil(y, m as u32, d as u32)
}

/// ISO8601 "2026-12-25T11:00:00+08:00" (or without offset, treated as +08:00) -> epoch.
fn parse_iso8601_epoch(s: &str) -> Option<i64> {
    let d: Vec<i64> = s.get(0..10)?.split('-').filter_map(|x| x.parse().ok()).collect();
    let t: Vec<i64> = s.get(11..19)?.split(':').filter_map(|x| x.parse().ok()).collect();
    if d.len() != 3 || t.len() != 3 {
        return None;
    }
    Some(days_from_civil(d[0], d[1], d[2]) * 86400 + t[0] * 3600 + t[1] * 60 + t[2] - 8 * 3600)
}

fn is_fresh(ts: &str, within_secs: i64) -> bool {
    parse_iso8601_epoch(ts)
        .map(|e| {
            let diff = now_epoch() - e;
            diff < within_secs && diff > -within_secs
        })
        .unwrap_or(false)
}

fn err_json(status: StatusCode, msg: &str) -> axum::response::Response {
    (status, Json(json!({ "error": msg }))).into_response()
}

// ---------- IoW stations (river / groundwater / watergate) ----------

fn normalize_station(st: &Value) -> Value {
    let mut meas = Vec::new();
    let mut latest = String::new();
    for m in st["Measurements"].as_array().cloned().unwrap_or_default() {
        let ts = m["TimeStamp"].as_str().unwrap_or("").to_string();
        if ts.starts_with("0001") {
            continue; // 無測值站的佔位時間戳
        }
        if ts > latest {
            latest = ts.clone();
        }
        meas.push(json!({
            "name": m["Name"],
            "value": m["Value"],
            "unit": m["SIUnit"],
            "timestamp": ts,
        }));
    }
    json!({
        "station_id": st["StationId"],
        "name": st["Name"],
        "county": st["CountyName"],
        "town": st["TownName"],
        "basin": st["BasinName"],
        "lat": st["Latitude"],
        "lon": st["Longtiude"], // 上游欄位拼字即 Longtiude
        "admin": st["AdminName"],
        "measurements": meas,
        "latest_timestamp": if latest.is_empty() { Value::Null } else { json!(latest) },
        "fresh_1h": is_fresh(&latest, 3600),
    })
}

#[derive(Deserialize)]
struct StationQ {
    county: Option<String>,
    q: Option<String>,
    limit: Option<usize>,
}

async fn stations_api(
    app: &App,
    base_url: &str,
    kind: &str,
    source_label: &str,
    params: &StationQ,
) -> axum::response::Response {
    let county = params.county.as_deref().unwrap_or("").trim().to_string();
    let url = if county.is_empty() {
        base_url.to_string()
    } else {
        format!("{base_url}?countyName={}", percent_encode(&county))
    };
    let (body, stale, age) = match fetch_cached(app, &url).await {
        Ok(v) => v,
        Err(e) => return err_json(StatusCode::BAD_GATEWAY, &format!("upstream fetch failed: {e}")),
    };
    // 查無測站時上游回 {"message": "..."}，視為空清單而非錯誤
    let arr: Vec<Value> = match serde_json::from_str::<Value>(&body) {
        Ok(Value::Array(v)) => v,
        Ok(Value::Object(ref o)) if o.contains_key("message") => Vec::new(),
        _ => return err_json(StatusCode::BAD_GATEWAY, "upstream response is not a station list"),
    };
    let q = params.q.as_deref().unwrap_or("").trim().to_string();
    let mut stations: Vec<Value> = arr
        .iter()
        .map(normalize_station)
        .filter(|s| {
            q.is_empty()
                || s["name"].as_str().unwrap_or("").contains(&q)
                || s["town"].as_str().unwrap_or("").contains(&q)
                || s["basin"].as_str().unwrap_or("").contains(&q)
                || s["station_id"].as_str().unwrap_or("").contains(&q)
        })
        .collect();
    // 最新測值在前
    stations.sort_by(|a, b| {
        b["latest_timestamp"]
            .as_str()
            .unwrap_or("")
            .cmp(a["latest_timestamp"].as_str().unwrap_or(""))
    });
    let total = stations.len();
    let fresh = stations.iter().filter(|s| s["fresh_1h"] == json!(true)).count();
    let latest = stations
        .iter()
        .filter_map(|s| s["latest_timestamp"].as_str())
        .max()
        .unwrap_or("")
        .to_string();
    let limit = params.limit.unwrap_or(200).clamp(1, 5000);
    stations.truncate(limit);
    Json(json!({
        "kind": kind,
        "source": source_label,
        "upstream_url": url,
        "county": if county.is_empty() { Value::Null } else { json!(county) },
        "total": total,
        "returned": stations.len(),
        "fresh_1h": fresh,
        "latest_timestamp": if latest.is_empty() { Value::Null } else { json!(latest) },
        "stale": stale,
        "cache_age_secs": age,
        "stations": stations,
    }))
    .into_response()
}

async fn river_level(State(app): State<App>, Query(p): Query<StationQ>) -> impl IntoResponse {
    stations_api(&app, IOW_RIVER, "river-level",
        "經濟部水利署水資源物聯網 IoW 河川/區排水位站 (iot.wra.gov.tw)", &p).await
}
async fn groundwater(State(app): State<App>, Query(p): Query<StationQ>) -> impl IntoResponse {
    stations_api(&app, IOW_GROUNDWATER, "groundwater",
        "經濟部水利署水資源物聯網 IoW 地下水位站 (iot.wra.gov.tw)", &p).await
}
async fn watergate(State(app): State<App>, Query(p): Query<StationQ>) -> impl IntoResponse {
    stations_api(&app, IOW_WATERGATE, "watergate",
        "經濟部水利署水資源物聯網 IoW 閘門站 (iot.wra.gov.tw)", &p).await
}

// ---------- NCDR alerts (Atom/CAP feed) ----------

fn xml_tag(block: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = block.find(&open)? + open.len();
    let end = block[start..].find(&close)? + start;
    Some(
        block[start..end]
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&amp;", "&")
            .trim()
            .to_string(),
    )
}

fn parse_ncdr_feed(xml: &str) -> Vec<Value> {
    let mut out = Vec::new();
    for chunk in xml.split("<entry>").skip(1) {
        let entry = chunk.split("</entry>").next().unwrap_or("");
        let id = xml_tag(entry, "id").unwrap_or_default();
        let title = xml_tag(entry, "title").unwrap_or_default();
        let link = entry
            .split("href=\"")
            .nth(1)
            .and_then(|s| s.split('"').next())
            .unwrap_or("")
            .to_string();
        // 來源機關由 id 前綴判讀（CWA / WRA / ...），不另行臆測
        let agency = id.split(['-', '_']).next().unwrap_or("").to_string();
        out.push(json!({
            "id": id,
            "title": title,
            "agency": agency,
            "updated": xml_tag(entry, "updated"),
            "status": xml_tag(entry, "cap:status"),
            "msg_type": xml_tag(entry, "cap:msgType"),
            "effective": xml_tag(entry, "cap:effective"),
            "expires": xml_tag(entry, "cap:expires"),
            "link": link,
        }));
    }
    out
}

#[derive(Deserialize)]
struct AlertsQ {
    category: Option<String>,
    q: Option<String>,
    limit: Option<usize>,
}

async fn alerts(State(app): State<App>, Query(p): Query<AlertsQ>) -> impl IntoResponse {
    let (body, stale, age) = match fetch_cached(&app, NCDR_FEED).await {
        Ok(v) => v,
        Err(e) => return err_json(StatusCode::BAD_GATEWAY, &format!("upstream fetch failed: {e}")),
    };
    let mut items = parse_ncdr_feed(&body);
    let feed_updated = xml_tag(&body, "updated");
    let category = p.category.as_deref().unwrap_or("").trim().to_string();
    let q = p.q.as_deref().unwrap_or("").trim().to_string();
    items.retain(|it| {
        (category.is_empty() || it["title"].as_str().unwrap_or("") == category)
            && (q.is_empty()
                || it["title"].as_str().unwrap_or("").contains(&q)
                || it["id"].as_str().unwrap_or("").contains(&q))
    });
    let total = items.len();
    let limit = p.limit.unwrap_or(100).clamp(1, 1000);
    items.truncate(limit);
    Json(json!({
        "source": "國家災害防救科技中心 NCDR 即時防災資訊 (alerts.ncdr.nat.gov.tw)",
        "upstream_url": NCDR_FEED,
        "feed_updated": feed_updated,
        "total": total,
        "returned": items.len(),
        "stale": stale,
        "cache_age_secs": age,
        "alerts": items,
    }))
    .into_response()
}

// ---------- WRA reservoir ----------

fn fnum(v: &Value) -> Option<f64> {
    v.as_str().and_then(|s| s.trim().parse::<f64>().ok())
}

#[derive(Deserialize)]
struct ReservoirQ {
    q: Option<String>,
    limit: Option<usize>,
}

async fn reservoir(State(app): State<App>, Query(p): Query<ReservoirQ>) -> impl IntoResponse {
    let (main_body, stale1, age1) = match fetch_cached(&app, WRA_RESERVOIR).await {
        Ok(v) => v,
        Err(e) => return err_json(StatusCode::BAD_GATEWAY, &format!("upstream fetch failed: {e}")),
    };
    // 營運資料（名稱/容量對照）失敗時仍回水情，名稱留空並註明
    let ops = fetch_cached(&app, WRA_RESERVOIR_OPS).await;
    let (ops_body, stale2, age2) = match &ops {
        Ok((b, s, a)) => (Some(b.clone()), *s, *a),
        Err(_) => (None, false, 0),
    };
    let main: Vec<Value> = serde_json::from_str(&main_body).unwrap_or_default();
    let ops_arr: Vec<Value> = ops_body
        .as_deref()
        .and_then(|b| serde_json::from_str(b).ok())
        .unwrap_or_default();
    let mut ops_by_id: HashMap<String, Value> = HashMap::new();
    for r in &ops_arr {
        if let Some(id) = r["reservoiridentifier"].as_str() {
            ops_by_id.insert(id.to_string(), r.clone());
        }
    }
    // 每座水庫取最新一筆觀測
    let mut latest_by_id: HashMap<String, Value> = HashMap::new();
    for r in &main {
        let Some(id) = r["reservoiridentifier"].as_str() else { continue };
        let t = r["observationtime"].as_str().unwrap_or("");
        let replace = latest_by_id
            .get(id)
            .map(|old| t > old["observationtime"].as_str().unwrap_or(""))
            .unwrap_or(true);
        if replace {
            latest_by_id.insert(id.to_string(), r.clone());
        }
    }
    let q = p.q.as_deref().unwrap_or("").trim().to_string();
    let mut rows: Vec<Value> = latest_by_id
        .iter()
        .map(|(id, r)| {
            let o = ops_by_id.get(id);
            let storage = fnum(&r["effectivewaterstoragecapacity"]);
            let capacity = o.and_then(|o| fnum(&o["capacity"]));
            let pct = match (storage, capacity) {
                (Some(s), Some(c)) if c > 0.0 => Some((s / c * 1000.0).round() / 10.0),
                _ => None,
            };
            json!({
                "reservoir_id": id,
                "name": o.and_then(|o| o["reservoirname"].as_str()),
                "observation_time": r["observationtime"],
                "water_level_m": fnum(&r["waterlevel"]),
                "effective_storage_10k_m3": storage,
                "capacity_10k_m3": capacity,
                "storage_pct": pct,
                "inflow_cms": fnum(&r["inflowdischarge"]),
                "total_outflow_cms": fnum(&r["totaloutflow"]),
                "catchment_rainfall_mm": fnum(&r["accumulaterainfallincatchment"]),
                "full_water_level_m": o.and_then(|o| fnum(&o["nwlmax"])),
                "dead_water_level_m": o.and_then(|o| fnum(&o["dwl"])),
            })
        })
        .filter(|r| {
            q.is_empty()
                || r["name"].as_str().unwrap_or("").contains(&q)
                || r["reservoir_id"].as_str().unwrap_or("").contains(&q)
        })
        .collect();
    // 蓄水率低到高（無蓄水率者排最後），供枯水關注
    rows.sort_by(|a, b| {
        let pa = a["storage_pct"].as_f64().unwrap_or(f64::MAX);
        let pb = b["storage_pct"].as_f64().unwrap_or(f64::MAX);
        pa.partial_cmp(&pb).unwrap_or(std::cmp::Ordering::Equal)
    });
    let total = rows.len();
    let latest = rows
        .iter()
        .filter_map(|r| r["observation_time"].as_str())
        .max()
        .unwrap_or("")
        .to_string();
    let limit = p.limit.unwrap_or(100).clamp(1, 1000);
    rows.truncate(limit);
    Json(json!({
        "source": "經濟部水利署開放資料平台 水庫水情 + 水庫營運資料 (opendata.wra.gov.tw)",
        "upstream_urls": [WRA_RESERVOIR, WRA_RESERVOIR_OPS],
        "total": total,
        "returned": rows.len(),
        "latest_observation_time": if latest.is_empty() { Value::Null } else { json!(latest) },
        "names_available": !ops_arr.is_empty(),
        "stale": stale1 || stale2,
        "cache_age_secs": age1.max(age2),
        "reservoirs": rows,
    }))
    .into_response()
}

// ---------- CWA (user-supplied key, never stored) ----------

const CWA_DATASETS: &[(&str, &str)] = &[
    ("O-A0002-001", "自動雨量站-雨量觀測資料"),
    ("O-A0001-001", "自動氣象站-氣象觀測資料"),
    ("W-C0033-001", "天氣特報-各別天候狀況之地區及所影響之區域"),
    ("W-C0033-002", "天氣特報-各別天候狀況之地區及所影響之區域(細分)"),
];

#[derive(Deserialize)]
struct CwaReq {
    authorization: String,
    dataset: Option<String>,
    limit: Option<usize>,
}

async fn cwa_query(Json(req): Json<CwaReq>) -> impl IntoResponse {
    let key = req.authorization.trim().to_string();
    if key.is_empty() {
        return err_json(StatusCode::BAD_REQUEST, "authorization (your own CWA API key) is required");
    }
    // 金鑰格式白名單，避免注入 curl 設定檔
    if !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') || key.len() > 200 {
        return err_json(StatusCode::BAD_REQUEST, "authorization format not accepted");
    }
    let dataset = req.dataset.as_deref().unwrap_or("O-A0002-001").trim().to_string();
    if !CWA_DATASETS.iter().any(|(id, _)| *id == dataset) {
        return err_json(
            StatusCode::BAD_REQUEST,
            "dataset not in allowlist (O-A0002-001, O-A0001-001, W-C0033-001, W-C0033-002)",
        );
    }
    let limit = req.limit.unwrap_or(20).clamp(1, 100);
    let url = format!(
        "https://opendata.cwa.gov.tw/api/v1/rest/datastore/{dataset}?Authorization={key}&limit={limit}"
    );
    // 金鑰經 stdin 設定檔傳給 curl，不出現在命令列參數 / process list；不寫 log、不落地。
    let config = format!("url = \"{url}\"\nsilent\nlocation\nmax-time = 30\n");
    let mut child = match tokio::process::Command::new("curl")
        .args(["-K", "-"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => return err_json(StatusCode::BAD_GATEWAY, &format!("curl spawn failed: {e}")),
    };
    {
        use tokio::io::AsyncWriteExt;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(config.as_bytes()).await;
        }
    }
    let out = match child.wait_with_output().await {
        Ok(o) => o,
        Err(e) => return err_json(StatusCode::BAD_GATEWAY, &format!("curl failed: {e}")),
    };
    let body = String::from_utf8_lossy(&out.stdout).into_owned();
    match serde_json::from_str::<Value>(&body) {
        Ok(v) => {
            let success = v["success"].as_str().unwrap_or("");
            Json(json!({
                "source": "中央氣象署 CWA 開放資料 (opendata.cwa.gov.tw)，以使用者自填金鑰查詢",
                "dataset": dataset,
                "success": success,
                "note": "API key was forwarded for this request only; it is not stored or logged by this service.",
                "data": v,
            }))
            .into_response()
        }
        Err(_) => err_json(
            StatusCode::BAD_GATEWAY,
            "CWA upstream returned non-JSON (check your API key and dataset permission)",
        ),
    }
}

// ---------- sources status ----------

async fn source_probe(app: &App, url: &str, count: fn(&str) -> (usize, String)) -> (bool, usize, String, bool, u64, String) {
    match fetch_cached(app, url).await {
        Ok((body, stale, age)) => {
            let (n, latest) = count(&body);
            (n > 0, n, latest, stale, age, String::new())
        }
        Err(e) => (false, 0, String::new(), false, 0, e),
    }
}

fn count_stations(body: &str) -> (usize, String) {
    let arr: Vec<Value> = serde_json::from_str(body).unwrap_or_default();
    let latest = arr
        .iter()
        .flat_map(|st| st["Measurements"].as_array().cloned().unwrap_or_default())
        .filter_map(|m| m["TimeStamp"].as_str().map(|s| s.to_string()))
        .filter(|t| !t.starts_with("0001"))
        .max()
        .unwrap_or_default();
    (arr.len(), latest)
}

async fn sources(State(app): State<App>) -> impl IntoResponse {
    let (river_ok, river_n, river_latest, river_stale, river_age, river_err) =
        source_probe(&app, IOW_RIVER, count_stations).await;
    let (gw_ok, gw_n, gw_latest, gw_stale, gw_age, gw_err) =
        source_probe(&app, IOW_GROUNDWATER, count_stations).await;
    let (wg_ok, wg_n, wg_latest, wg_stale, wg_age, wg_err) =
        source_probe(&app, IOW_WATERGATE, count_stations).await;
    let (ncdr_ok, ncdr_n, ncdr_latest, ncdr_stale, ncdr_age, ncdr_err) =
        source_probe(&app, NCDR_FEED, |body| {
            let items = parse_ncdr_feed(body);
            let latest = items
                .iter()
                .filter_map(|i| i["updated"].as_str().map(|s| s.to_string()))
                .max()
                .unwrap_or_default();
            (items.len(), latest)
        })
        .await;
    let (res_ok, res_n, res_latest, res_stale, res_age, res_err) =
        source_probe(&app, WRA_RESERVOIR, |body| {
            let arr: Vec<Value> = serde_json::from_str(body).unwrap_or_default();
            let mut ids = std::collections::HashSet::new();
            let mut latest = String::new();
            for r in &arr {
                if let Some(id) = r["reservoiridentifier"].as_str() {
                    ids.insert(id.to_string());
                }
                let t = r["observationtime"].as_str().unwrap_or("");
                if t > latest.as_str() {
                    latest = t.to_string();
                }
            }
            (ids.len(), latest)
        })
        .await;

    let mk = |id: &str, name_zh: &str, name_en: &str, url: &str, auth: &str, api: &str,
              ok: bool, n: usize, latest: String, stale: bool, age: u64, err: String| {
        json!({
            "id": id, "name_zh": name_zh, "name_en": name_en,
            "upstream_url": url, "auth": auth, "api": api,
            "status": if ok { "ok" } else { "error" },
            "count": n,
            "latest_timestamp": if latest.is_empty() { Value::Null } else { json!(latest) },
            "stale": stale, "cache_age_secs": age,
            "error": if err.is_empty() { Value::Null } else { json!(err) },
        })
    };
    Json(json!({
        "service": "taiwan-water-data",
        "version": env!("CARGO_PKG_VERSION"),
        "cache_ttl_secs": CACHE_TTL_SECS,
        "sources": [
            mk("iow-river", "水利署 IoW 河川/區排水位", "WRA IoW river/drainage water level",
               IOW_RIVER, "none", "/api/river-level",
               river_ok, river_n, river_latest, river_stale, river_age, river_err),
            mk("iow-groundwater", "水利署 IoW 地下水位", "WRA IoW groundwater level",
               IOW_GROUNDWATER, "none", "/api/groundwater",
               gw_ok, gw_n, gw_latest, gw_stale, gw_age, gw_err),
            mk("iow-watergate", "水利署 IoW 閘門", "WRA IoW water gates",
               IOW_WATERGATE, "none", "/api/watergate",
               wg_ok, wg_n, wg_latest, wg_stale, wg_age, wg_err),
            mk("ncdr-alerts", "NCDR 即時防災警戒", "NCDR realtime disaster alerts",
               NCDR_FEED, "none", "/api/alerts",
               ncdr_ok, ncdr_n, ncdr_latest, ncdr_stale, ncdr_age, ncdr_err),
            mk("wra-reservoir", "水利署開放資料 水庫水情", "WRA open data reservoir status",
               WRA_RESERVOIR, "none", "/api/reservoir",
               res_ok, res_n, res_latest, res_stale, res_age, res_err),
            {
                "id": "cwa", "name_zh": "中央氣象署 CWA 開放資料（雨量/氣象/特報）",
                "name_en": "CWA open data (rainfall / weather / warnings)",
                "upstream_url": "https://opendata.cwa.gov.tw/api/v1/rest/datastore/",
                "auth": "user-key", "api": "POST /api/cwa",
                "status": "requires-key", "count": 0, "latest_timestamp": null,
                "stale": false, "cache_age_secs": 0,
                "error": null,
                "datasets": CWA_DATASETS.iter().map(|(id, name)| json!({"id": id, "name_zh": name})).collect::<Vec<_>>(),
                "note": "Bring your own CWA API key; it is forwarded per request and never stored or logged.",
            },
        ],
    }))
}

async fn health() -> impl IntoResponse {
    Json(json!({ "status": "ok", "service": "taiwan-water-data", "version": env!("CARGO_PKG_VERSION") }))
}

// ---------- systemd socket activation + idle auto-exit (house pattern) ----------



// ---- Batch A flagship parity: local AI gate + evidence labelling ----
// Start/stop toggles only this service's AI gate (shared Ollama untouched).
// Load/temperature: >=90C defers, >=85C downshifts (see ai_status.rs);
// unreadable load/temperature is cannot_judge, never "idle/safe".
mod ai_status;
static AI_GATE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(true);
async fn ai_status_h() -> axum::Json<serde_json::Value> {
    axum::Json(ai_status::status_json(
        AI_GATE.load(std::sync::atomic::Ordering::Relaxed)))
}
async fn ai_start_h() -> axum::Json<serde_json::Value> {
    AI_GATE.store(true, std::sync::atomic::Ordering::Relaxed);
    ai_status_h().await
}
async fn ai_stop_h() -> axum::Json<serde_json::Value> {
    AI_GATE.store(false, std::sync::atomic::Ordering::Relaxed);
    ai_status_h().await
}
async fn evidence_h() -> axum::Json<serde_json::Value> {
    axum::Json(serde_json::json!({
        "schema": "tw-evidence-label/1",
        "evidence_classes": ["observed","satellite","model","registry",
                             "statistics","cannot_judge"],
        "pmtiles": "cannot_judge",
        "pmtiles_note_zh": "本套尚未整合 PMTiles 單檔圖磚，明示 cannot_judge，不假造；既有圖層/格式維持原狀",
        "pmtiles_note_en": "PMTiles single-file tiles are not integrated in this package yet: declared cannot_judge, never fabricated; existing layers/formats unchanged",
        "cannot_judge_note": "cannot_judge 不代表安全/良好；缺資料不臆測",
        "creator": "HHHuang", "license": "MIT"
    }))
}

#[tokio::main]
async fn main() {
    let app_state = App {
        cache: Arc::new(Mutex::new(HashMap::new())),
    };
    let app = Router::new().route("/api/ai/status", axum::routing::get(ai_status_h)).route("/api/ai/start", axum::routing::post(ai_start_h)).route("/api/ai/stop", axum::routing::post(ai_stop_h)).route("/api/evidence", axum::routing::get(evidence_h))
        .route("/", get(|| async { Html(INDEX) }))
        .route("/api/health", get(health))
        .route("/api/sources", get(sources))
        .route("/api/river-level", get(river_level))
        .route("/api/groundwater", get(groundwater))
        .route("/api/watergate", get(watergate))
        .route("/api/alerts", get(alerts))
        .route("/api/reservoir", get(reservoir))
        .route("/api/cwa", post(cwa_query))
        .with_state(app_state)
        ;
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8901);
    let addr = service_core::resolve_bind(std::env::var("BIND_ADDR").ok().as_deref(), None, port);
    println!("taiwan-water-data listening on http://{addr}");
    let listener = match service_core::runtime::make_listener(&addr).await {
        Ok(v) => v,
        Err(e) => { eprintln!("error: cannot bind {addr}: {e} (address already in use or invalid; set PORT or BIND_ADDR to a free address)"); std::process::exit(1); }
    };
    let activity = std::sync::Arc::new(service_core::Activity::new());
    let idle_secs = service_core::idle_secs_from_env();
    let app = service_core::runtime::with_activity_tracking(app, activity.clone());
    if let Err(e) = axum::serve(listener, app)
        .with_graceful_shutdown(service_core::runtime::shutdown_signal(activity, idle_secs))
        .await { eprintln!("error: server failed: {e }"); std::process::exit(1); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_encode_county() {
        assert_eq!(percent_encode("桃園市"), "%E6%A1%83%E5%9C%92%E5%B8%82");
        assert_eq!(percent_encode("abc-1_2"), "abc-1_2");
    }

    #[test]
    fn parse_iso8601() {
        // 2026-12-25T11:00:00+08:00 == 2026-12-25T03:00:00Z
        let e = parse_iso8601_epoch("2026-12-25T11:00:00+08:00").unwrap();
        assert_eq!(e, days_from_civil(2026, 12, 25) * 86400 + 3 * 3600);
        assert!(parse_iso8601_epoch("").is_none());
    }

    #[test]
    fn normalize_station_skips_placeholder() {
        let st = json!({
            "StationId": "X1", "Name": "測試站", "CountyName": "桃園市",
            "TownName": "桃園區", "BasinName": "南崁溪",
            "Latitude": 25.0, "Longtiude": 121.3, "AdminName": "測試機關",
            "Measurements": [
                {"Name": "水位", "Value": null, "SIUnit": "m", "TimeStamp": "0001-01-01T00:00:00+00:00"}
            ]
        });
        let n = normalize_station(&st);
        assert_eq!(n["measurements"].as_array().unwrap().len(), 0);
        assert!(n["latest_timestamp"].is_null());
        assert_eq!(n["fresh_1h"], json!(false));
    }

    #[test]
    fn parse_ncdr_sample() {
        let xml = r#"<feed><updated>2026-12-25T10:52:00+08:00</updated>
        <entry><id>WRA_ReservoirWarn_1</id><title>水庫放流</title>
        <updated>2026-12-25T09:18:40+08:00</updated>
        <link href="https://alerts.ncdr.nat.gov.tw/Capstorage/x.cap"/>
        <cap:status>Actual</cap:status><cap:msgType>Update</cap:msgType>
        <cap:effective>2026/12/25 上午 09:18:40</cap:effective>
        <cap:expires>2026/12/25 下午 12:19:00</cap:expires></entry></feed>"#;
        let items = parse_ncdr_feed(xml);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["title"], json!("水庫放流"));
        assert_eq!(items[0]["agency"], json!("WRA"));
        assert_eq!(items[0]["link"], json!("https://alerts.ncdr.nat.gov.tw/Capstorage/x.cap"));
    }

    #[test]
    fn fnum_parses_strings() {
        assert_eq!(fnum(&json!("244.83")), Some(244.83));
        assert_eq!(fnum(&json!("")), None);
        assert_eq!(fnum(&json!(null)), None);
    }
}
