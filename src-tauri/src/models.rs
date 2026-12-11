use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HyperliquidWalletConfig {
    pub id: String,
    pub label: String,
    pub address: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HyperliquidPosition {
    pub coin: String,
    pub side: String,
    pub size: f64,
    pub entry_px: f64,
    pub position_value: f64,
    pub unrealized_pnl: f64,
    pub liquidation_px: Option<f64>,
    pub leverage: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HyperliquidWalletSnapshot {
    pub id: String,
    pub label: String,
    pub address: String,
    pub account_value: f64,
    pub total_unrealized_pnl: f64,
    pub positions: Vec<HyperliquidPosition>,
    pub warning: Option<String>,
    pub updated_at: i64,
}

pub fn default_hyperliquid_wallets() -> Vec<HyperliquidWalletConfig> {
    vec![HyperliquidWalletConfig {
        id: "hl-machi".to_string(),
        label: "麻吉大哥 (machibigbrother.eth)".to_string(),
        address: "0x020ca66c30bec2c4fe3861a94e4db4a498a35872".to_string(),
        enabled: true,
    }]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchlistEntry {
    pub id: String,
    pub symbol: String,
    pub pair: String,
    pub market_type: String, // "spot" | "futures"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketSearchItem {
    pub id: String,
    pub symbol: String,
    pub pair: String,
    pub market_type: String,
    pub display_name: String,
    pub price: f64,
    pub change_24h_pct: f64,
    pub volume_24h: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchedAccountPublic {
    pub id: String,
    pub label: String,
    pub api_key_preview: String,
    pub enable_usdt_perp: bool,
    pub enable_btc_perp: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddWatchedAccountRequest {
    pub label: String,
    pub api_key: String,
    pub api_secret: String,
    pub enable_usdt_perp: bool,
    pub enable_btc_perp: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub background_opacity: u8,
    pub enable_usdt_perp: bool,
    pub enable_btc_perp: bool,
    pub always_on_top: bool,
    #[serde(default = "default_window_layer")]
    pub window_layer: String, // "desktop" | "normal" | "top"
    pub locked: bool,
    pub compact_mode: bool,
    #[serde(default = "default_view_mode")]
    pub view_mode: String, // "full" | "compact" | "mini"
    #[serde(default = "default_true")]
    pub auto_compact_on_fullscreen: bool,
    #[serde(default)]
    pub auto_start: bool,
    #[serde(default = "default_true")]
    pub first_run: bool,
    #[serde(default = "default_true")]
    pub enable_sound: bool,
    #[serde(default = "default_true")]
    pub enable_os_notify: bool,
    pub telegram_channel: String,
    #[serde(default = "default_watchlist")]
    pub watchlist: Vec<String>,
    #[serde(default = "default_watchlist_entries")]
    pub watchlist_entries: Vec<WatchlistEntry>,
    #[serde(default = "default_macro_ids")]
    pub enabled_macros: Vec<String>,
    #[serde(default)]
    pub proxy_url: String,
    pub has_credentials: bool,
    pub api_key_preview: Option<String>,
    #[serde(default)]
    pub watched_accounts: Vec<WatchedAccountPublic>,
    #[serde(default = "default_hyperliquid_wallets")]
    pub hyperliquid_wallets: Vec<HyperliquidWalletConfig>,
}

fn default_true() -> bool {
    true
}

fn default_window_layer() -> String {
    "normal".to_string()
}

fn default_view_mode() -> String {
    "full".to_string()
}

pub fn default_watchlist() -> Vec<String> {
    vec!["BTC".to_string(), "ETH".to_string()]
}

pub fn default_watchlist_entries() -> Vec<WatchlistEntry> {
    vec![
        WatchlistEntry {
            id: "spot:BTC_USDT".to_string(),
            symbol: "BTC".to_string(),
            pair: "BTC_USDT".to_string(),
            market_type: "spot".to_string(),
        },
        WatchlistEntry {
            id: "spot:ETH_USDT".to_string(),
            symbol: "ETH".to_string(),
            pair: "ETH_USDT".to_string(),
            market_type: "spot".to_string(),
        },
    ]
}

pub fn default_macro_ids() -> Vec<String> {
    vec![
        "DJI".to_string(),
        "SPX".to_string(),
        "IXIC".to_string(),
        "XAUUSD".to_string(),
        "WTI".to_string(),
        "BRENT".to_string(),
    ]
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            background_opacity: 92,
            enable_usdt_perp: true,
            enable_btc_perp: false,
            always_on_top: false,
            window_layer: default_window_layer(),
            locked: false,
            compact_mode: false,
            view_mode: default_view_mode(),
            auto_compact_on_fullscreen: true,
            auto_start: false,
            first_run: true,
            enable_sound: true,
            enable_os_notify: true,
            telegram_channel: "jin10data".to_string(),
            watchlist: default_watchlist(),
            watchlist_entries: default_watchlist_entries(),
            enabled_macros: default_macro_ids(),
            proxy_url: String::new(),
            has_credentials: false,
            api_key_preview: None,
            watched_accounts: Vec::new(),
            hyperliquid_wallets: default_hyperliquid_wallets(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveSettingsRequest {
    pub background_opacity: u8,
    pub enable_usdt_perp: bool,
    pub enable_btc_perp: bool,
    pub api_key: Option<String>,
    pub api_secret: Option<String>,
    pub telegram_channel: Option<String>,
    pub proxy_url: Option<String>,
    pub auto_start: Option<bool>,
    pub auto_compact_on_fullscreen: Option<bool>,
    pub enable_sound: Option<bool>,
    pub enable_os_notify: Option<bool>,
    pub enabled_macros: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedKeyFile {
    pub api_key: String,
    pub api_secret: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CryptoTicker {
    pub id: String,
    pub symbol: String,
    pub market_type: String,
    pub price: f64,
    pub change_24h_pct: f64,
    pub high_24h: f64,
    pub low_24h: f64,
    pub quote_volume: f64,
    pub status: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TraditionalQuote {
    pub id: String,
    pub name: String,
    pub price: f64,
    pub change_pct: f64,
    pub market_status: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketSnapshot {
    pub tickers: Vec<CryptoTicker>,
    pub btc: Option<CryptoTicker>,
    pub eth: Option<CryptoTicker>,
    pub indices: Vec<TraditionalQuote>,
    pub gold: Option<TraditionalQuote>,
    pub macros: Vec<TraditionalQuote>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionItem {
    pub category: String,
    pub symbol: String,
    pub side: String,
    pub size: f64,
    pub size_unit: String,
    pub entry_price: f64,
    pub mark_price: f64,
    pub unrealized_pnl: f64,
    pub liq_price: Option<f64>,
    pub liq_distance_pct: Option<f64>,
    pub stop_loss_price: Option<f64>,
    pub take_profit_price: Option<f64>,
    pub leverage: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortfolioSnapshot {
    pub connected: bool,
    pub verified: bool,
    pub positions: Vec<PositionItem>,
    pub total_unrealized_pnl: f64,
    pub warning: Option<String>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchedAccountSnapshot {
    pub id: String,
    pub label: String,
    pub verified: bool,
    pub positions: Vec<PositionItem>,
    pub total_unrealized_pnl: f64,
    pub warning: Option<String>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WhaleRatioItem {
    pub symbol: String,
    pub top_lsr_account: Option<f64>,
    pub top_lsr_size: Option<f64>,
    pub lsr_taker: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchedMonitorSnapshot {
    pub accounts: Vec<WatchedAccountSnapshot>,
    pub whale_ratios: Vec<WhaleRatioItem>,
    pub hyperliquid_wallets: Vec<HyperliquidWalletSnapshot>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeframeSignal {
    pub interval: String,
    pub label: String,
    pub bias: String,
    pub score: i32,
    pub rsi14: f64,
    pub ema12: f64,
    pub ema26: f64,
    pub macd_dif: f64,
    pub macd_dea: f64,
    pub macd_hist: f64,
    pub bb_upper: f64,
    pub bb_mid: f64,
    pub bb_lower: f64,
    pub adx14: f64,
    pub atr14: f64,
    pub rel_volume: f64,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetDirection {
    pub symbol: String,
    pub overall: String,
    pub aligned_count: usize,
    pub summary: String,
    pub timeframes: Vec<TimeframeSignal>,
    pub stale: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DerivativesMetric {
    pub symbol: String,
    pub funding_rate: f64,
    pub next_funding_time: i64,
    pub oi_current: f64,
    pub oi_change_15m_pct: Option<f64>,
    pub oi_change_1h_pct: Option<f64>,
    pub spot_vwap: Option<f64>,
    pub mark_price: f64,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TechnicalSnapshot {
    pub directions: Vec<AssetDirection>,
    pub derivatives: Vec<DerivativesMetric>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewsItem {
    pub id: String,
    pub timestamp: String,
    pub text: String,
    pub sentiment: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PriceAlertRule {
    pub id: String,
    pub symbol: String,
    pub condition: String,
    pub target_price: f64,
    pub enabled: bool,
    pub triggered_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RiskConfig {
    pub price_rules: Vec<PriceAlertRule>,
    pub liq_distance_warn_pct: f64,
    pub enable_liq_warn: bool,
    pub enable_direction_alert: bool,
    #[serde(default = "default_true")]
    pub enable_watched_pos_alert: bool,
}

impl Default for RiskConfig {
    fn default() -> Self {
        Self {
            price_rules: Vec::new(),
            liq_distance_warn_pct: 8.0,
            enable_liq_warn: true,
            enable_direction_alert: true,
            enable_watched_pos_alert: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Candle {
    pub ts: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
}
