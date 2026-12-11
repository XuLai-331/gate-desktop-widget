use chrono::{DateTime, Local, Utc};
use regex::Regex;
use reqwest::Client;
use serde_json::Value;
use std::sync::OnceLock;

use crate::gate_api::{fetch_spot_ticker, fetch_watchlist_tickers};
use crate::models::{MarketSnapshot, NewsItem, TraditionalQuote, WatchlistEntry};

async fn fetch_yahoo_quote(
    client: &Client,
    id: &str,
    symbol: &str,
    name: &str,
) -> Option<TraditionalQuote> {
    let encoded = symbol.replace('^', "%5E").replace('=', "%3D");
    let url = format!(
        "https://query1.finance.yahoo.com/v8/finance/chart/{encoded}?interval=1d&range=2d"
    );
    let resp = client.get(&url).send().await.ok()?;
    let json: Value = resp.json().await.ok()?;
    let meta = json
        .get("chart")?
        .get("result")?
        .as_array()?
        .first()?
        .get("meta")?;

    let price = meta.get("regularMarketPrice")?.as_f64()?;
    let prev = meta
        .get("chartPreviousClose")
        .or_else(|| meta.get("previousClose"))
        .and_then(|v| v.as_f64())
        .unwrap_or(price);

    let change_pct = if prev > 0.0 {
        ((price - prev) / prev) * 100.0
    } else {
        0.0
    };

    let state = meta
        .get("marketState")
        .and_then(|v| v.as_str())
        .unwrap_or("CLOSED");
    let market_status = match state {
        "REGULAR" => "交易中",
        "PRE" => "盘前",
        "POST" => "盘后",
        _ => "盘外",
    }
    .to_string();

    Some(TraditionalQuote {
        id: id.to_string(),
        name: name.to_string(),
        price,
        change_pct,
        market_status,
        updated_at: Utc::now().timestamp(),
    })
}

async fn fetch_gold_quote(client: &Client) -> Option<TraditionalQuote> {
    if let Some(q) = fetch_yahoo_quote(client, "XAUUSD", "XAUUSD=X", "黄金 XAU/USD").await {
        return Some(q);
    }
    if let Some(q) = fetch_yahoo_quote(client, "XAUUSD", "GC=F", "黄金 XAU/USD").await {
        return Some(q);
    }
    if let Ok(paxg) = fetch_spot_ticker(client, "PAXG_USDT", "XAU/USD").await {
        return Some(TraditionalQuote {
            id: "XAUUSD".to_string(),
            name: "黄金 XAU/USD".to_string(),
            price: paxg.price,
            change_pct: paxg.change_24h_pct,
            market_status: "交易中".to_string(),
            updated_at: paxg.updated_at,
        });
    }
    None
}

async fn fetch_macro_by_id(client: &Client, id: &str) -> TraditionalQuote {
    let now = Utc::now().timestamp();
    let fallback = |name: &str| TraditionalQuote {
        id: id.to_string(),
        name: name.to_string(),
        price: 0.0,
        change_pct: 0.0,
        market_status: "暂无报价".to_string(),
        updated_at: now,
    };

    match id {
        "DJI" => fetch_yahoo_quote(client, "DJI", "^DJI", "道琼斯")
            .await
            .unwrap_or_else(|| fallback("道琼斯")),
        "SPX" => fetch_yahoo_quote(client, "SPX", "^GSPC", "标普 500")
            .await
            .unwrap_or_else(|| fallback("标普 500")),
        "IXIC" => fetch_yahoo_quote(client, "IXIC", "^IXIC", "纳斯达克综合")
            .await
            .unwrap_or_else(|| fallback("纳斯达克综合")),
        "XAUUSD" => fetch_gold_quote(client)
            .await
            .unwrap_or_else(|| fallback("黄金 XAU/USD")),
        "XAGUSD" => fetch_yahoo_quote(client, "XAGUSD", "SI=F", "白银 XAG/USD")
            .await
            .unwrap_or_else(|| fallback("白银 XAG/USD")),
        "WTI" => fetch_yahoo_quote(client, "WTI", "CL=F", "WTI 原油")
            .await
            .unwrap_or_else(|| fallback("WTI 原油")),
        "BRENT" => fetch_yahoo_quote(client, "BRENT", "BZ=F", "布伦特原油")
            .await
            .unwrap_or_else(|| fallback("布伦特原油")),
        "DXY" => fetch_yahoo_quote(client, "DXY", "DX-Y.NYB", "美元指数 DXY")
            .await
            .unwrap_or_else(|| fallback("美元指数 DXY")),
        "US10Y" => fetch_yahoo_quote(client, "US10Y", "^TNX", "美债 10Y 收益率")
            .await
            .unwrap_or_else(|| fallback("美债 10Y 收益率")),
        _ => fallback(id),
    }
}

pub async fn fetch_market_snapshot(
    client: &Client,
    entries: &[WatchlistEntry],
    enabled_macros: &[String],
) -> MarketSnapshot {
    let tickers_fut = fetch_watchlist_tickers(client, entries);

    let mut macro_handles = Vec::with_capacity(enabled_macros.len());
    for id in enabled_macros {
        let c = client.clone();
        let id_owned = id.clone();
        macro_handles.push(tokio::spawn(async move {
            fetch_macro_by_id(&c, &id_owned).await
        }));
    }

    let tickers = tickers_fut.await;
    let mut macros = Vec::with_capacity(macro_handles.len());
    for h in macro_handles {
        if let Ok(q) = h.await {
            macros.push(q);
        }
    }

    let now = Utc::now().timestamp();
    let btc = tickers.iter().find(|t| t.symbol == "BTC").cloned();
    let eth = tickers.iter().find(|t| t.symbol == "ETH").cloned();
    let gold = macros.iter().find(|m| m.id == "XAUUSD").cloned();
    let indices: Vec<TraditionalQuote> = macros
        .iter()
        .filter(|m| matches!(m.id.as_str(), "DJI" | "SPX" | "IXIC"))
        .cloned()
        .collect();

    MarketSnapshot {
        tickers,
        btc,
        eth,
        indices,
        gold,
        macros,
        updated_at: now,
    }
}

fn classify_news_sentiment(text: &str) -> String {
    let bullish = [
        "降息", "利多", "大涨", "突破", "流入", "增持", "批准", "通过", "回购", "鸽派",
        "低于预期", "通胀放缓", "反弹", "创历史新高",
    ];
    let bearish = [
        "加息", "利空", "暴跌", "跌破", "流出", "减持", "起诉", "调查", "监管", "鹰派",
        "高于预期", "通胀反弹", "爆仓", "清算", "暂停提现",
    ];

    let bull_hits = bullish.iter().filter(|k| text.contains(**k)).count();
    let bear_hits = bearish.iter().filter(|k| text.contains(**k)).count();

    if bull_hits > bear_hits {
        "偏利多".to_string()
    } else if bear_hits > bull_hits {
        "偏利空".to_string()
    } else {
        "待观察".to_string()
    }
}

fn strip_html_tags(input: &str) -> String {
    static BR_RE: OnceLock<Regex> = OnceLock::new();
    static TAG_RE: OnceLock<Regex> = OnceLock::new();
    let br_re = BR_RE.get_or_init(|| Regex::new(r"(?i)<br\s*/?>").unwrap());
    let tag_re = TAG_RE.get_or_init(|| Regex::new(r"<[^>]+>").unwrap());
    let s = br_re.replace_all(input, " ");
    let s = tag_re.replace_all(&s, "");
    s.replace("&quot;", "\"")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn format_local_hhmm(rfc3339: &str) -> String {
    if let Ok(dt) = DateTime::parse_from_rfc3339(rfc3339) {
        return dt.with_timezone(&Local).format("%H:%M").to_string();
    }
    if rfc3339.len() >= 16 {
        rfc3339[11..16].to_string()
    } else {
        "--:--".to_string()
    }
}

pub async fn fetch_telegram_flash_news(client: &Client, channel: &str) -> Vec<NewsItem> {
    static POST_RE: OnceLock<Regex> = OnceLock::new();
    static TEXT_RE: OnceLock<Regex> = OnceLock::new();
    static TIME_RE: OnceLock<Regex> = OnceLock::new();

    let clean_channel = channel.trim().trim_start_matches('@');
    let channel_name = if clean_channel.is_empty() {
        "jin10data"
    } else {
        clean_channel
    };
    let url = format!("https://t.me/s/{channel_name}");
    let Ok(resp) = client.get(&url).send().await else {
        return Vec::new();
    };
    let Ok(html) = resp.text().await else {
        return Vec::new();
    };

    let post_re = POST_RE.get_or_init(|| Regex::new(r#"data-post="([^"]+)""#).unwrap());
    let text_re = TEXT_RE.get_or_init(|| {
        Regex::new(r#"(?s)<div class="tgme_widget_message_text[^"]*"[^>]*>(.*?)</div>"#).unwrap()
    });
    let time_re = TIME_RE.get_or_init(|| Regex::new(r#"datetime="([^"]+)""#).unwrap());

    let blocks: Vec<&str> = html.split("tgme_widget_message_wrap").skip(1).collect();
    let mut items = Vec::new();

    for block in blocks {
        let Some(post_cap) = post_re.captures(block) else {
            continue;
        };
        let Some(text_cap) = text_re.captures(block) else {
            continue;
        };
        let post_id = post_cap[1].to_string();
        let cleaned = strip_html_tags(&text_cap[1]);
        if cleaned.is_empty() {
            continue;
        }
        let timestamp = time_re
            .captures(block)
            .and_then(|c| c.get(1))
            .map(|m| format_local_hhmm(m.as_str()))
            .unwrap_or_else(|| "--:--".to_string());

        let sentiment = classify_news_sentiment(&cleaned);
        items.push(NewsItem {
            id: post_id.clone(),
            timestamp,
            text: cleaned,
            sentiment,
            url: format!("https://t.me/{post_id}"),
        });
    }

    items.reverse();
    items.truncate(20);
    items
}
