use chrono::Utc;
use hmac::{Hmac, Mac};
use reqwest::Client;
use serde_json::Value;
use sha2::{Digest, Sha512};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use crate::indicators::{calc_vwap, evaluate_timeframe, synthesize_direction};
use crate::models::{
    AssetDirection, Candle, CryptoTicker, DerivativesMetric, MarketSearchItem, PortfolioSnapshot,
    PositionItem, TechnicalSnapshot, WatchedAccountSnapshot, WatchedMonitorSnapshot,
    WatchlistEntry, WhaleRatioItem,
};
use crate::storage::{DecryptedWatchedAccount, StoredCredentials};

type HmacSha512 = Hmac<Sha512>;

const GATE_BASE: &str = "https://api.gateio.ws";

struct MarketCatalogCache {
    fetched_at: i64,
    items: Vec<MarketSearchItem>,
}

fn catalog_cache() -> &'static Mutex<MarketCatalogCache> {
    static CACHE: OnceLock<Mutex<MarketCatalogCache>> = OnceLock::new();
    CACHE.get_or_init(|| {
        Mutex::new(MarketCatalogCache {
            fetched_at: 0,
            items: Vec::new(),
        })
    })
}

pub fn build_http_client(proxy_url: Option<&str>) -> Client {
    let mut builder = Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent("GateDesktopWidget/1.0");
    if let Some(p) = proxy_url {
        let trimmed = p.trim();
        if !trimmed.is_empty() {
            if let Ok(proxy) = reqwest::Proxy::all(trimmed) {
                builder = builder.proxy(proxy);
            }
        }
    }
    builder.build().expect("failed to build reqwest client")
}

fn sign_gate_v4(
    method: &str,
    path: &str,
    query: &str,
    body: &str,
    timestamp: &str,
    secret: &str,
) -> Result<String, String> {
    let mut sha = Sha512::new();
    sha.update(body.as_bytes());
    let body_hash = hex::encode(sha.finalize());

    let payload = format!(
        "{}\n{}\n{}\n{}\n{}",
        method.to_uppercase(),
        path,
        query,
        body_hash,
        timestamp
    );

    let mut mac = HmacSha512::new_from_slice(secret.as_bytes())
        .map_err(|e| format!("HMAC 初始化失败: {e}"))?;
    mac.update(payload.as_bytes());
    Ok(hex::encode(mac.finalize().into_bytes()))
}

async fn gate_signed_get(
    client: &Client,
    creds: &StoredCredentials,
    path: &str,
    query: &str,
) -> Result<Value, String> {
    let ts = Utc::now().timestamp().to_string();
    let sign = sign_gate_v4("GET", path, query, "", &ts, &creds.api_secret)?;
    let url = if query.is_empty() {
        format!("{GATE_BASE}{path}")
    } else {
        format!("{GATE_BASE}{path}?{query}")
    };

    let resp = client
        .get(&url)
        .header("KEY", &creds.api_key)
        .header("Timestamp", &ts)
        .header("SIGN", &sign)
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|e| format!("网络请求失败: {e}"))?;

    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        let lower = text.to_lowercase();
        if lower.contains("timestamp") || lower.contains("expired") {
            return Err("提示签名时间偏差：请检查系统日期时间并同步网络时间".to_string());
        }
        if status.as_u16() == 401 || status.as_u16() == 403 {
            return Err(
                "验证失败或 API 权限不足：请确认是 Gate 正式账户 API v4 且已开启只读权限"
                    .to_string(),
            );
        }
        return Err(format!("Gate 接口返回错误 ({status}): {text}"));
    }

    serde_json::from_str(&text).map_err(|e| format!("解析 Gate 响应失败: {e}"))
}

fn parse_f64(v: Option<&Value>) -> f64 {
    match v {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(Value::String(s)) => s.parse::<f64>().unwrap_or(0.0),
        _ => 0.0,
    }
}

pub async fn search_gate_markets(
    client: &Client,
    query: &str,
    market_filter: &str,
) -> Result<Vec<MarketSearchItem>, String> {
    let now = Utc::now().timestamp();
    let need_refresh = {
        let guard = catalog_cache().lock().unwrap();
        guard.items.is_empty() || (now - guard.fetched_at) > 30
    };

    if need_refresh {
        let mut catalog = Vec::new();
        let spot_url = format!("{GATE_BASE}/api/v4/spot/tickers");
        let fut_url = format!("{GATE_BASE}/api/v4/futures/usdt/tickers");

        let (spot_res, fut_res) = tokio::join!(client.get(&spot_url).send(), client.get(&fut_url).send());

        if let Ok(resp) = spot_res {
            if let Ok(rows) = resp.json::<Vec<Value>>().await {
                for row in rows {
                    let Some(pair) = row.get("currency_pair").and_then(|v| v.as_str()) else {
                        continue;
                    };
                    if !pair.ends_with("_USDT") {
                        continue;
                    }
                    let price = parse_f64(row.get("last"));
                    if price <= 0.0 {
                        continue;
                    }
                    let base = pair.trim_end_matches("_USDT").to_string();
                    let change_24h_pct = parse_f64(row.get("change_percentage"));
                    let volume_24h = parse_f64(row.get("quote_volume"));
                    catalog.push(MarketSearchItem {
                        id: format!("spot:{pair}"),
                        symbol: base.clone(),
                        pair: pair.to_string(),
                        market_type: "spot".to_string(),
                        display_name: format!("{base}/USDT"),
                        price,
                        change_24h_pct,
                        volume_24h,
                    });
                }
            }
        }

        if let Ok(resp) = fut_res {
            if let Ok(rows) = resp.json::<Vec<Value>>().await {
                for row in rows {
                    let Some(name) = row.get("contract").and_then(|v| v.as_str()) else {
                        continue;
                    };
                    let price = parse_f64(row.get("last"));
                    if price <= 0.0 {
                        continue;
                    }
                    let base = name.trim_end_matches("_USDT").to_string();
                    let change_24h_pct = parse_f64(row.get("change_percentage"));
                    let volume_24h = parse_f64(row.get("volume_24h_settle"));
                    catalog.push(MarketSearchItem {
                        id: format!("futures:{name}"),
                        symbol: base.clone(),
                        pair: name.to_string(),
                        market_type: "futures".to_string(),
                        display_name: format!("{base}USDT"),
                        price,
                        change_24h_pct,
                        volume_24h,
                    });
                }
            }
        }

        // Sort entire catalog by 24h USDT volume descending (like Gate hot markets)
        catalog.sort_by(|a, b| {
            b.volume_24h
                .partial_cmp(&a.volume_24h)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        if !catalog.is_empty() {
            let mut guard = catalog_cache().lock().unwrap();
            guard.fetched_at = now;
            guard.items = catalog;
        }
    }

    let q = query.trim().to_ascii_uppercase();
    let guard = catalog_cache().lock().unwrap();
    let mut exact = Vec::new();
    let mut prefix = Vec::new();
    let mut contains = Vec::new();

    for item in &guard.items {
        if market_filter != "all" && item.market_type != market_filter {
            continue;
        }
        if q.is_empty() {
            contains.push(item.clone());
            if contains.len() >= 40 {
                break;
            }
            continue;
        }
        let sym_u = item.symbol.to_ascii_uppercase();
        let pair_u = item.pair.to_ascii_uppercase();
        if sym_u == q || pair_u == q {
            exact.push(item.clone());
        } else if sym_u.starts_with(&q) || pair_u.starts_with(&q) {
            prefix.push(item.clone());
        } else if sym_u.contains(&q) || pair_u.contains(&q) {
            contains.push(item.clone());
        }
    }

    let mut out = exact;
    out.extend(prefix);
    out.extend(contains);
    out.truncate(40);
    Ok(out)
}

pub async fn fetch_spot_ticker(
    client: &Client,
    pair: &str,
    symbol: &str,
) -> Result<CryptoTicker, String> {
    let url = format!("{GATE_BASE}/api/v4/spot/tickers?currency_pair={pair}");
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("获取 {symbol} 现货行情失败: {e}"))?;
    let arr: Vec<Value> = resp
        .json()
        .await
        .map_err(|e| format!("解析 {symbol} 现货行情失败: {e}"))?;
    let item = arr
        .first()
        .ok_or_else(|| format!("未找到 {pair} 现货行情数据"))?;

    Ok(CryptoTicker {
        id: format!("spot:{pair}"),
        symbol: symbol.to_string(),
        market_type: "spot".to_string(),
        price: parse_f64(item.get("last")),
        change_24h_pct: parse_f64(item.get("change_percentage")),
        high_24h: parse_f64(item.get("high_24h")),
        low_24h: parse_f64(item.get("low_24h")),
        quote_volume: parse_f64(item.get("quote_volume")),
        status: "实时".to_string(),
        updated_at: Utc::now().timestamp(),
    })
}

pub async fn fetch_futures_ticker(
    client: &Client,
    contract: &str,
    symbol: &str,
) -> Result<CryptoTicker, String> {
    let url = format!("{GATE_BASE}/api/v4/futures/usdt/tickers?contract={contract}");
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("获取 {symbol} 合约行情失败: {e}"))?;
    let arr: Vec<Value> = resp
        .json()
        .await
        .map_err(|e| format!("解析 {symbol} 合约行情失败: {e}"))?;
    let item = arr
        .first()
        .ok_or_else(|| format!("未找到 {contract} 合约行情数据"))?;

    Ok(CryptoTicker {
        id: format!("futures:{contract}"),
        symbol: symbol.to_string(),
        market_type: "futures".to_string(),
        price: parse_f64(item.get("last")),
        change_24h_pct: parse_f64(item.get("change_percentage")),
        high_24h: parse_f64(item.get("high_24h")),
        low_24h: parse_f64(item.get("low_24h")),
        quote_volume: parse_f64(item.get("volume_24h_settle")),
        status: "实时".to_string(),
        updated_at: Utc::now().timestamp(),
    })
}

pub async fn fetch_entry_ticker(client: &Client, entry: &WatchlistEntry) -> Result<CryptoTicker, String> {
    if entry.market_type == "futures" {
        fetch_futures_ticker(client, &entry.pair, &entry.symbol).await
    } else {
        fetch_spot_ticker(client, &entry.pair, &entry.symbol).await
    }
}

pub async fn fetch_spot_candles(
    client: &Client,
    pair: &str,
    interval: &str,
    limit: usize,
) -> Result<Vec<Candle>, String> {
    let url = format!(
        "{GATE_BASE}/api/v4/spot/candlesticks?currency_pair={pair}&interval={interval}&limit={limit}"
    );
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("获取 K 线失败: {e}"))?;
    let rows: Vec<Vec<Value>> = resp
        .json()
        .await
        .map_err(|e| format!("解析 K 线失败: {e}"))?;

    let mut candles = Vec::with_capacity(rows.len());
    for row in rows {
        if row.len() < 7 {
            continue;
        }
        let ts = row[0]
            .as_str()
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(0);
        let close = parse_f64(row.get(2));
        let high = parse_f64(row.get(3));
        let low = parse_f64(row.get(4));
        let open = parse_f64(row.get(5));
        let volume = parse_f64(row.get(6));
        candles.push(Candle {
            ts,
            open,
            high,
            low,
            close,
            volume,
        });
    }
    candles.sort_by_key(|c| c.ts);
    Ok(candles)
}

async fn fetch_asset_direction(client: &Client, pair: &str, symbol: &str) -> AssetDirection {
    let specs = [
        ("5m", "5分钟"),
        ("15m", "15分钟"),
        ("1h", "1小时"),
        ("1d", "日线"),
    ];
    let mut signals = Vec::new();
    for (interval, label) in specs {
        if let Ok(candles) = fetch_spot_candles(client, pair, interval, 100).await {
            if candles.len() >= 30 {
                let closed = &candles[..candles.len() - 1];
                signals.push(evaluate_timeframe(interval, label, closed));
            }
        }
    }
    synthesize_direction(symbol, signals)
}

async fn fetch_derivatives_metric(
    client: &Client,
    contract: &str,
    symbol: &str,
) -> DerivativesMetric {
    let mut funding_rate = 0.0;
    let mut next_funding_time = 0_i64;
    let mut mark_price = 0.0;
    let mut oi_current = 0.0;
    let mut oi_change_15m_pct = None;
    let mut oi_change_1h_pct = None;
    let mut status = "实时".to_string();

    let contract_url = format!("{GATE_BASE}/api/v4/futures/usdt/contracts/{contract}");
    if let Ok(resp) = client.get(&contract_url).send().await {
        if let Ok(v) = resp.json::<Value>().await {
            funding_rate = parse_f64(v.get("funding_rate"));
            next_funding_time = v
                .get("funding_next_apply")
                .and_then(|x| x.as_i64())
                .unwrap_or(0);
            mark_price = parse_f64(v.get("mark_price"));
            oi_current = parse_f64(v.get("position_size"));
        } else {
            status = "数据等待".to_string();
        }
    } else {
        status = "延迟".to_string();
    }

    let stats_url = format!(
        "{GATE_BASE}/api/v4/futures/usdt/contract_stats?contract={contract}&interval=15m&limit=8"
    );
    if let Ok(resp) = client.get(&stats_url).send().await {
        if let Ok(rows) = resp.json::<Vec<Value>>().await {
            if let Some(latest) = rows.last() {
                let latest_oi = parse_f64(latest.get("open_interest"));
                if latest_oi > 0.0 {
                    oi_current = latest_oi;
                }
                if rows.len() >= 2 {
                    let prev_15m = parse_f64(rows[rows.len() - 2].get("open_interest"));
                    if prev_15m > 0.0 {
                        oi_change_15m_pct = Some(((latest_oi - prev_15m) / prev_15m) * 100.0);
                    }
                }
                if rows.len() >= 5 {
                    let prev_1h = parse_f64(rows[rows.len() - 5].get("open_interest"));
                    if prev_1h > 0.0 {
                        oi_change_1h_pct = Some(((latest_oi - prev_1h) / prev_1h) * 100.0);
                    }
                }
            }
        }
    }

    let spot_vwap = match fetch_spot_candles(client, contract, "15m", 96).await {
        Ok(candles) => {
            let today_start = Utc::now()
                .date_naive()
                .and_hms_opt(0, 0, 0)
                .map(|dt| dt.and_utc().timestamp())
                .unwrap_or(0);
            let today_candles: Vec<Candle> = candles
                .into_iter()
                .filter(|c| c.ts >= today_start)
                .collect();
            if today_candles.is_empty() {
                None
            } else {
                calc_vwap(&today_candles)
            }
        }
        Err(_) => None,
    };

    DerivativesMetric {
        symbol: symbol.to_string(),
        funding_rate,
        next_funding_time,
        oi_current,
        oi_change_15m_pct,
        oi_change_1h_pct,
        spot_vwap,
        mark_price,
        status,
    }
}

pub async fn fetch_technical_snapshot(client: &Client, symbols: &[String]) -> TechnicalSnapshot {
    let mut unique = Vec::new();
    for s in symbols {
        let up = s.trim().to_ascii_uppercase();
        if !up.is_empty() && !unique.contains(&up) {
            unique.push(up);
        }
        if unique.len() >= 6 {
            break;
        }
    }
    if unique.is_empty() {
        unique = vec!["BTC".to_string(), "ETH".to_string()];
    }

    let mut dir_handles = Vec::new();
    let mut deriv_handles = Vec::new();
    for sym in &unique {
        let pair = format!("{sym}_USDT");
        let c1 = client.clone();
        let s1 = sym.clone();
        let p1 = pair.clone();
        dir_handles.push(tokio::spawn(async move {
            fetch_asset_direction(&c1, &p1, &s1).await
        }));

        let c2 = client.clone();
        let s2 = sym.clone();
        deriv_handles.push(tokio::spawn(async move {
            fetch_derivatives_metric(&c2, &pair, &s2).await
        }));
    }

    let mut directions = Vec::new();
    for h in dir_handles {
        if let Ok(d) = h.await {
            directions.push(d);
        }
    }
    let mut derivatives = Vec::new();
    for h in deriv_handles {
        if let Ok(m) = h.await {
            derivatives.push(m);
        }
    }

    TechnicalSnapshot {
        directions,
        derivatives,
        updated_at: Utc::now().timestamp(),
    }
}

pub async fn verify_credentials(
    client: &Client,
    creds: &StoredCredentials,
    enable_usdt_perp: bool,
    enable_btc_perp: bool,
) -> Result<(), String> {
    if enable_usdt_perp {
        gate_signed_get(client, creds, "/api/v4/futures/usdt/positions", "").await?;
        return Ok(());
    }
    if enable_btc_perp {
        gate_signed_get(client, creds, "/api/v4/futures/btc/positions", "").await?;
        return Ok(());
    }
    // When both perpetuals are unchecked, verify via TradFi CFD, Stock, or Spot read-only
    if gate_signed_get(client, creds, "/api/v4/tradfi/positions", "")
        .await
        .is_ok()
    {
        return Ok(());
    }
    if gate_signed_get(client, creds, "/api/v4/stock/positions", "")
        .await
        .is_ok()
    {
        return Ok(());
    }
    gate_signed_get(client, creds, "/api/v4/spot/accounts", "").await?;
    Ok(())
}

fn extract_position_array(val: &Value) -> Vec<&Value> {
    if let Some(arr) = val.as_array() {
        return arr.iter().collect();
    }
    for key in ["list", "positions", "items", "data"] {
        if let Some(sub) = val.get(key) {
            if let Some(arr) = sub.as_array() {
                return arr.iter().collect();
            }
            if let Some(inner) = sub.get("list").and_then(|v| v.as_array()) {
                return inner.iter().collect();
            }
            if let Some(inner) = sub.get("positions").and_then(|v| v.as_array()) {
                return inner.iter().collect();
            }
        }
    }
    Vec::new()
}

fn first_f64(item: &Value, keys: &[&str]) -> f64 {
    for k in keys {
        if let Some(v) = item.get(*k) {
            let parsed = parse_f64(Some(v));
            if parsed != 0.0 {
                return parsed;
            }
        }
    }
    0.0
}

fn first_str<'a>(item: &'a Value, keys: &[&str]) -> Option<&'a str> {
    for k in keys {
        if let Some(s) = item.get(*k).and_then(|v| v.as_str()) {
            if !s.is_empty() {
                return Some(s);
            }
        }
    }
    None
}

fn parse_cfd_positions(val: &Value) -> Vec<PositionItem> {
    let mut out = Vec::new();
    for item in extract_position_array(val) {
        let raw_size = first_f64(item, &["volume", "size", "lots", "quantity", "position_size"]);
        if raw_size.abs() < 1e-9 {
            continue;
        }
        let symbol = first_str(item, &["symbol", "instrument", "contract", "name"])
            .unwrap_or("CFD")
            .to_string();
        let dir_str = first_str(item, &["direction", "side", "type"])
            .unwrap_or("")
            .to_ascii_lowercase();
        let side = if dir_str.contains("sell") || dir_str.contains("short") || raw_size < 0.0 {
            "空"
        } else {
            "多"
        }
        .to_string();
        let entry_price = first_f64(item, &["price_open", "open_price", "entry_price", "avg_price"]);
        let mark_price = first_f64(
            item,
            &["price_current", "current_price", "mark_price", "last_price"],
        );
        let unrealized_pnl = first_f64(item, &["unrealized_pnl", "unrealised_pnl", "profit", "pnl"]);
        let liq_raw = first_f64(item, &["liquidation_price", "liq_price"]);
        let liq_price = if liq_raw > 0.0 { Some(liq_raw) } else { None };
        let liq_distance_pct = liq_price.and_then(|liq| {
            if mark_price > 0.0 {
                Some(((mark_price - liq).abs() / mark_price) * 100.0)
            } else {
                None
            }
        });
        let sl_raw = first_f64(item, &["price_sl", "stop_loss", "sl_price"]);
        let tp_raw = first_f64(item, &["price_tp", "take_profit", "tp_price"]);
        let leverage = first_str(item, &["leverage"]).map(|s| format!("{s}x"));

        out.push(PositionItem {
            category: "Gate CFD".to_string(),
            symbol,
            side,
            size: raw_size.abs(),
            size_unit: "手".to_string(),
            entry_price,
            mark_price,
            unrealized_pnl,
            liq_price,
            liq_distance_pct,
            stop_loss_price: if sl_raw > 0.0 { Some(sl_raw) } else { None },
            take_profit_price: if tp_raw > 0.0 { Some(tp_raw) } else { None },
            leverage,
        });
    }
    out
}

fn parse_stock_positions(val: &Value) -> Vec<PositionItem> {
    let mut out = Vec::new();
    for item in extract_position_array(val) {
        let raw_size = first_f64(item, &["quantity", "shares", "size", "available", "position"]);
        if raw_size.abs() < 1e-9 {
            continue;
        }
        let symbol = first_str(item, &["symbol", "ticker", "stock_code", "name"])
            .unwrap_or("STOCK")
            .to_string();
        let side = if raw_size < 0.0 { "空" } else { "多" }.to_string();
        let entry_price = first_f64(item, &["avg_price", "cost_price", "entry_price", "open_price"]);
        let mark_price = first_f64(
            item,
            &["market_price", "last_price", "current_price", "mark_price"],
        );
        let unrealized_pnl = first_f64(item, &["unrealized_pnl", "unrealised_pnl", "pnl", "profit"]);

        out.push(PositionItem {
            category: "Gate 股票".to_string(),
            symbol,
            side,
            size: raw_size.abs(),
            size_unit: "股".to_string(),
            entry_price,
            mark_price,
            unrealized_pnl,
            liq_price: None,
            liq_distance_pct: None,
            stop_loss_price: None,
            take_profit_price: None,
            leverage: None,
        });
    }
    out
}

/// Extract stop-loss & take-profit prices per contract from Gate open price_orders.
fn extract_sl_tp_map(val: &Value) -> HashMap<String, (Option<f64>, Option<f64>)> {
    let mut map: HashMap<String, (Option<f64>, Option<f64>)> = HashMap::new();
    let Some(arr) = val.as_array() else {
        return map;
    };
    for order in arr {
        let contract = order
            .get("initial")
            .and_then(|v| v.get("contract"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if contract.is_empty() {
            continue;
        }
        let trigger_price = parse_f64(order.get("trigger").and_then(|t| t.get("price")));
        if trigger_price <= 0.0 {
            continue;
        }
        let order_type = order
            .get("order_type")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let entry = map.entry(contract.to_string()).or_insert((None, None));
        if order_type.contains("sl") || order_type.contains("stop") || order_type.contains("close") {
            if entry.0.is_none() {
                entry.0 = Some(trigger_price);
            }
        } else if order_type.contains("tp") || order_type.contains("profit") {
            if entry.1.is_none() {
                entry.1 = Some(trigger_price);
            }
        } else if entry.0.is_none() {
            entry.0 = Some(trigger_price);
        }
    }
    map
}

fn parse_futures_positions(
    val: &Value,
    category: &str,
    sl_tp_map: &HashMap<String, (Option<f64>, Option<f64>)>,
) -> Vec<PositionItem> {
    let mut out = Vec::new();
    let Some(arr) = val.as_array() else {
        return out;
    };
    for item in arr {
        let size = parse_f64(item.get("size"));
        if size.abs() < 1e-9 {
            continue;
        }
        let contract = item
            .get("contract")
            .and_then(|v| v.as_str())
            .unwrap_or("UNKNOWN")
            .to_string();
        let side = if size > 0.0 { "多" } else { "空" }.to_string();
        let entry_price = parse_f64(item.get("entry_price"));
        let mark_price = parse_f64(item.get("mark_price"));
        let unrealized_pnl = parse_f64(item.get("unrealised_pnl"));
        let liq_raw = parse_f64(item.get("liq_price"));
        let liq_price = if liq_raw > 0.0 { Some(liq_raw) } else { None };
        let liq_distance_pct = liq_price.and_then(|liq| {
            if mark_price > 0.0 {
                Some(((mark_price - liq).abs() / mark_price) * 100.0)
            } else {
                None
            }
        });
        let leverage = item
            .get("leverage")
            .and_then(|v| v.as_str().map(|s| format!("{s}x")))
            .or_else(|| {
                item.get("cross_leverage_limit")
                    .and_then(|v| v.as_str().map(|s| format!("{s}x")))
            });

        let (stop_loss_price, take_profit_price) =
            sl_tp_map.get(&contract).copied().unwrap_or((None, None));

        out.push(PositionItem {
            category: category.to_string(),
            symbol: contract,
            side,
            size: size.abs(),
            size_unit: "张".to_string(),
            entry_price,
            mark_price,
            unrealized_pnl,
            liq_price,
            liq_distance_pct,
            stop_loss_price,
            take_profit_price,
            leverage,
        });
    }
    out
}

pub async fn fetch_portfolio(
    client: &Client,
    creds: Option<&StoredCredentials>,
    enable_usdt_perp: bool,
    enable_btc_perp: bool,
) -> PortfolioSnapshot {
    let now = Utc::now().timestamp();
    let Some(creds) = creds else {
        return PortfolioSnapshot {
            connected: false,
            verified: false,
            positions: Vec::new(),
            total_unrealized_pnl: 0.0,
            warning: None,
            updated_at: now,
        };
    };

    let mut positions = Vec::new();
    let mut warnings = Vec::new();
    let mut any_ok = false;

    if enable_usdt_perp {
        let (pos_res, sl_res) = tokio::join!(
            gate_signed_get(client, creds, "/api/v4/futures/usdt/positions", ""),
            gate_signed_get(
                client,
                creds,
                "/api/v4/futures/usdt/price_orders",
                "status=open"
            ),
        );
        let sl_map = sl_res
            .as_ref()
            .map(extract_sl_tp_map)
            .unwrap_or_default();
        match pos_res {
            Ok(val) => {
                any_ok = true;
                positions.extend(parse_futures_positions(&val, "USDT 永续", &sl_map));
            }
            Err(e) => warnings.push(format!("USDT 永续: {e}")),
        }
    }

    if enable_btc_perp {
        let (pos_res, sl_res) = tokio::join!(
            gate_signed_get(client, creds, "/api/v4/futures/btc/positions", ""),
            gate_signed_get(
                client,
                creds,
                "/api/v4/futures/btc/price_orders",
                "status=open"
            ),
        );
        let sl_map = sl_res
            .as_ref()
            .map(extract_sl_tp_map)
            .unwrap_or_default();
        match pos_res {
            Ok(val) => {
                any_ok = true;
                positions.extend(parse_futures_positions(&val, "BTC 币本位", &sl_map));
            }
            Err(e) => warnings.push(format!("BTC 币本位: {e}")),
        }
    }

    // Automatically read Gate TradFi CFD & Gate Stock positions when permitted
    let (cfd_res, stock_res) = tokio::join!(
        gate_signed_get(client, creds, "/api/v4/tradfi/positions", ""),
        gate_signed_get(client, creds, "/api/v4/stock/positions", ""),
    );
    if let Ok(val) = cfd_res {
        any_ok = true;
        positions.extend(parse_cfd_positions(&val));
    } else if !enable_usdt_perp && !enable_btc_perp {
        if let Err(e) = cfd_res {
            warnings.push(format!("Gate CFD: {e}"));
        }
    }
    if let Ok(val) = stock_res {
        any_ok = true;
        positions.extend(parse_stock_positions(&val));
    } else if !enable_usdt_perp && !enable_btc_perp && !any_ok {
        if let Err(e) = stock_res {
            warnings.push(format!("Gate 股票: {e}"));
        }
    }

    let total_unrealized_pnl = positions.iter().map(|p| p.unrealized_pnl).sum();
    let warning = if warnings.is_empty() {
        None
    } else {
        Some(warnings.join("；"))
    };

    PortfolioSnapshot {
        connected: true,
        verified: any_ok,
        positions,
        total_unrealized_pnl,
        warning,
        updated_at: now,
    }
}

pub async fn fetch_watchlist_tickers(
    client: &Client,
    entries: &[WatchlistEntry],
) -> Vec<CryptoTicker> {
    let mut handles = Vec::with_capacity(entries.len());
    for entry in entries {
        let e = entry.clone();
        let c = client.clone();
        handles.push((
            e.clone(),
            tokio::spawn(async move { fetch_entry_ticker(&c, &e).await }),
        ));
    }

    let mut out = Vec::new();
    for (entry, handle) in handles {
        match handle.await {
            Ok(Ok(ticker)) => out.push(ticker),
            _ => out.push(CryptoTicker {
                id: entry.id,
                symbol: entry.symbol,
                market_type: entry.market_type,
                price: 0.0,
                change_24h_pct: 0.0,
                high_24h: 0.0,
                low_24h: 0.0,
                quote_volume: 0.0,
                status: "暂无报价".to_string(),
                updated_at: Utc::now().timestamp(),
            }),
        }
    }
    out
}

async fn fetch_whale_ratio(client: &Client, symbol: &str) -> WhaleRatioItem {
    let contract = format!("{}_USDT", symbol.to_ascii_uppercase());
    let url = format!(
        "{GATE_BASE}/api/v4/futures/usdt/contract_stats?contract={contract}&interval=15m&limit=1"
    );
    let mut top_lsr_account = None;
    let mut top_lsr_size = None;
    let mut lsr_taker = None;

    if let Ok(resp) = client.get(&url).send().await {
        if let Ok(rows) = resp.json::<Vec<Value>>().await {
            if let Some(latest) = rows.last() {
                let a = parse_f64(latest.get("top_lsr_account"));
                let s = parse_f64(latest.get("top_lsr_size"));
                let t = parse_f64(latest.get("lsr_taker"));
                if a > 0.0 {
                    top_lsr_account = Some(a);
                }
                if s > 0.0 {
                    top_lsr_size = Some(s);
                }
                if t > 0.0 {
                    lsr_taker = Some(t);
                }
            }
        }
    }

    WhaleRatioItem {
        symbol: symbol.to_ascii_uppercase(),
        top_lsr_account,
        top_lsr_size,
        lsr_taker,
    }
}

pub async fn fetch_watched_monitor(
    client: &Client,
    accounts: &[DecryptedWatchedAccount],
    watchlist: &[String],
) -> WatchedMonitorSnapshot {
    let mut acc_snaps = Vec::new();
    for acc in accounts {
        if !acc.enabled {
            continue;
        }
        let snap = fetch_portfolio(
            client,
            Some(&acc.creds),
            acc.enable_usdt_perp,
            acc.enable_btc_perp,
        )
        .await;
        acc_snaps.push(WatchedAccountSnapshot {
            id: acc.id.clone(),
            label: acc.label.clone(),
            verified: snap.verified,
            positions: snap.positions,
            total_unrealized_pnl: snap.total_unrealized_pnl,
            warning: snap.warning,
            updated_at: snap.updated_at,
        });
    }

    let ratio_symbols: Vec<String> = if watchlist.is_empty() {
        vec!["BTC".to_string(), "ETH".to_string()]
    } else {
        watchlist.iter().take(4).cloned().collect()
    };

    let mut whale_ratios = Vec::new();
    for sym in ratio_symbols {
        whale_ratios.push(fetch_whale_ratio(client, &sym).await);
    }

    WatchedMonitorSnapshot {
        accounts: acc_snaps,
        whale_ratios,
        hyperliquid_wallets: Vec::new(),
        updated_at: Utc::now().timestamp(),
    }
}
