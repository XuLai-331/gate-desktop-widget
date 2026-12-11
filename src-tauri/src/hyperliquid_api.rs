use chrono::Utc;
use reqwest::Client;
use serde_json::{json, Value};

use crate::models::{HyperliquidPosition, HyperliquidWalletConfig, HyperliquidWalletSnapshot};

const HL_INFO_URL: &str = "https://api.hyperliquid.xyz/info";

fn parse_f64(v: Option<&Value>) -> f64 {
    match v {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(Value::String(s)) => s.parse::<f64>().unwrap_or(0.0),
        _ => 0.0,
    }
}

pub async fn fetch_wallet_snapshot(
    client: &Client,
    wallet: &HyperliquidWalletConfig,
) -> HyperliquidWalletSnapshot {
    let now = Utc::now().timestamp();
    let body = json!({
        "type": "clearinghouseState",
        "user": wallet.address
    });

    let resp = match client.post(HL_INFO_URL).json(&body).send().await {
        Ok(r) => r,
        Err(e) => {
            return HyperliquidWalletSnapshot {
                id: wallet.id.clone(),
                label: wallet.label.clone(),
                address: wallet.address.clone(),
                account_value: 0.0,
                total_unrealized_pnl: 0.0,
                positions: Vec::new(),
                warning: Some(format!("拉取 Hyperliquid 失败: {e}")),
                updated_at: now,
            };
        }
    };

    if !resp.status().is_success() {
        let status = resp.status();
        return HyperliquidWalletSnapshot {
            id: wallet.id.clone(),
            label: wallet.label.clone(),
            address: wallet.address.clone(),
            account_value: 0.0,
            total_unrealized_pnl: 0.0,
            positions: Vec::new(),
            warning: Some(format!("Hyperliquid 接口返回 {status}")),
            updated_at: now,
        };
    }

    let val: Value = match resp.json().await {
        Ok(v) => v,
        Err(e) => {
            return HyperliquidWalletSnapshot {
                id: wallet.id.clone(),
                label: wallet.label.clone(),
                address: wallet.address.clone(),
                account_value: 0.0,
                total_unrealized_pnl: 0.0,
                positions: Vec::new(),
                warning: Some(format!("解析 Hyperliquid 响应失败: {e}")),
                updated_at: now,
            };
        }
    };

    let account_value = parse_f64(
        val.get("marginSummary")
            .and_then(|m| m.get("accountValue")),
    );

    let mut positions = Vec::new();
    if let Some(arr) = val.get("assetPositions").and_then(|v| v.as_array()) {
        for item in arr {
            let Some(pos) = item.get("position") else {
                continue;
            };
            let szi = parse_f64(pos.get("szi"));
            if szi.abs() < 1e-9 {
                continue;
            }
            let coin = pos
                .get("coin")
                .and_then(|v| v.as_str())
                .unwrap_or("UNKNOWN")
                .to_string();
            let side = if szi > 0.0 { "多" } else { "空" }.to_string();
            let entry_px = parse_f64(pos.get("entryPx"));
            let position_value = parse_f64(pos.get("positionValue"));
            let unrealized_pnl = parse_f64(pos.get("unrealizedPnl"));
            let liq_raw = parse_f64(pos.get("liquidationPx"));
            let liquidation_px = if liq_raw > 0.0 { Some(liq_raw) } else { None };
            let leverage = pos
                .get("leverage")
                .and_then(|l| l.get("value"))
                .and_then(|v| v.as_u64().map(|n| format!("{n}x")));

            positions.push(HyperliquidPosition {
                coin,
                side,
                size: szi.abs(),
                entry_px,
                position_value,
                unrealized_pnl,
                liquidation_px,
                leverage,
            });
        }
    }

    let total_unrealized_pnl = positions.iter().map(|p| p.unrealized_pnl).sum();

    HyperliquidWalletSnapshot {
        id: wallet.id.clone(),
        label: wallet.label.clone(),
        address: wallet.address.clone(),
        account_value,
        total_unrealized_pnl,
        positions,
        warning: None,
        updated_at: now,
    }
}

pub async fn fetch_all_wallets(
    client: &Client,
    wallets: &[HyperliquidWalletConfig],
) -> Vec<HyperliquidWalletSnapshot> {
    let mut handles = Vec::with_capacity(wallets.len());
    for w in wallets {
        if !w.enabled {
            continue;
        }
        let c = client.clone();
        let w_clone = w.clone();
        handles.push(tokio::spawn(async move {
            fetch_wallet_snapshot(&c, &w_clone).await
        }));
    }

    let mut out = Vec::new();
    for h in handles {
        if let Ok(snap) = h.await {
            out.push(snap);
        }
    }
    out
}
