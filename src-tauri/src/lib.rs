mod gate_api;
mod hyperliquid_api;
mod indicators;
mod market_feeds;
mod models;
mod storage;
mod system_ops;

use reqwest::Client;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{
    image::Image,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, LogicalSize, Manager, Size, State,
};

use models::{
    default_watchlist_entries, AddWatchedAccountRequest, AppSettings, HyperliquidWalletConfig,
    MarketSearchItem, MarketSnapshot, NewsItem, ParsedKeyFile, PortfolioSnapshot, RiskConfig,
    SaveSettingsRequest, TechnicalSnapshot, WatchedMonitorSnapshot, WatchlistEntry,
};
use storage::StoredCredentials;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

fn setup_global_shortcuts(app: &tauri::App) {
    #[cfg(target_os = "macos")]
    let (toggle_show, toggle_lock, cycle_mode) = (
        Shortcut::new(Some(Modifiers::SUPER | Modifiers::SHIFT), Code::KeyG),
        Shortcut::new(Some(Modifiers::SUPER | Modifiers::SHIFT), Code::KeyL),
        Shortcut::new(Some(Modifiers::SUPER | Modifiers::SHIFT), Code::KeyM),
    );

    #[cfg(not(target_os = "macos"))]
    let (toggle_show, toggle_lock, cycle_mode) = (
        Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyG),
        Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyL),
        Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyM),
    );

    let gs = app.global_shortcut();
    let _ = gs.on_shortcut(toggle_show, |app, _sc, ev| {
        if ev.state == ShortcutState::Pressed {
            if let Some(win) = app.get_webview_window("main") {
                if win.is_visible().unwrap_or(true) {
                    let _ = win.hide();
                } else {
                    let _ = win.show();
                    let _ = win.set_focus();
                }
            }
        }
    });

    let _ = gs.on_shortcut(toggle_lock, |app, _sc, ev| {
        if ev.state == ShortcutState::Pressed {
            let state = app.state::<AppState>();
            let next = !state.settings.lock().unwrap().locked;
            let _ = set_window_mode(app.clone(), state, None, None, Some(next), None, None);
        }
    });

    let _ = gs.on_shortcut(cycle_mode, |app, _sc, ev| {
        if ev.state == ShortcutState::Pressed {
            let state = app.state::<AppState>();
            let next = match state.settings.lock().unwrap().view_mode.as_str() {
                "full" => "compact",
                "compact" => "mini",
                _ => "full",
            }
            .to_string();
            let _ = set_window_mode(app.clone(), state, None, None, None, None, Some(next));
        }
    });
}

pub struct AppState {
    pub client: Mutex<Client>,
    pub settings: Mutex<AppSettings>,
}

impl AppState {
    fn http_client(&self) -> Client {
        self.client.lock().unwrap().clone()
    }
}

fn apply_window_flags(app: &AppHandle, settings: &AppSettings) {
    if let Some(win) = app.get_webview_window("main") {
        match settings.window_layer.as_str() {
            "top" => {
                let _ = win.set_always_on_bottom(false);
                let _ = win.set_always_on_top(true);
            }
            "desktop" => {
                let _ = win.set_always_on_top(false);
                let _ = win.set_always_on_bottom(true);
            }
            _ => {
                let _ = win.set_always_on_top(false);
                let _ = win.set_always_on_bottom(false);
            }
        }
        let _ = win.set_ignore_cursor_events(settings.locked);

        let target_height = match settings.view_mode.as_str() {
            "mini" => 54.0,
            "compact" => 300.0,
            _ => 740.0,
        };
        let current_width = win
            .inner_size()
            .ok()
            .and_then(|sz| {
                let scale = win.scale_factor().ok()?;
                Some((sz.width as f64 / scale).clamp(320.0, 1200.0))
            })
            .unwrap_or(400.0);
        let _ = win.set_size(Size::Logical(LogicalSize::new(current_width, target_height)));
    }
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> AppSettings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
fn mark_first_run_done(app: AppHandle, state: State<'_, AppState>) -> Result<AppSettings, String> {
    let mut current = state.settings.lock().unwrap().clone();
    current.first_run = false;
    let saved = storage::save_settings_and_creds(current, None)?;
    *state.settings.lock().unwrap() = saved.clone();
    let _ = app.emit("settings-updated", &saved);
    Ok(saved)
}

#[tauri::command]
async fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    req: SaveSettingsRequest,
) -> Result<AppSettings, String> {
    let mut current = state.settings.lock().unwrap().clone();
    current.first_run = false;
    current.background_opacity = req.background_opacity.min(100);
    current.enable_usdt_perp = req.enable_usdt_perp;
    current.enable_btc_perp = req.enable_btc_perp;
    if let Some(ch) = req.telegram_channel {
        if !ch.trim().is_empty() {
            current.telegram_channel = ch.trim().to_string();
        }
    }
    if let Some(v) = req.auto_compact_on_fullscreen {
        current.auto_compact_on_fullscreen = v;
    }
    if let Some(v) = req.enable_sound {
        current.enable_sound = v;
    }
    if let Some(v) = req.enable_os_notify {
        current.enable_os_notify = v;
    }
    if let Some(macros) = req.enabled_macros {
        if !macros.is_empty() {
            current.enabled_macros = macros;
        }
    }
    if let Some(auto_start) = req.auto_start {
        if auto_start != current.auto_start {
            system_ops::set_autostart(auto_start)?;
            current.auto_start = auto_start;
        }
    }
    if let Some(proxy) = req.proxy_url {
        let trimmed = proxy.trim().to_string();
        if trimmed != current.proxy_url {
            current.proxy_url = trimmed.clone();
            let new_client = gate_api::build_http_client(if trimmed.is_empty() {
                None
            } else {
                Some(&trimmed)
            });
            *state.client.lock().unwrap() = new_client;
        }
    }

    let client = state.http_client();
    let key_input = req.api_key.unwrap_or_default().trim().to_string();
    let secret_input = req.api_secret.unwrap_or_default().trim().to_string();

    let new_creds = if !key_input.is_empty() || !secret_input.is_empty() {
        if key_input.is_empty() || secret_input.is_empty() {
            return Err("首次连接或更换密钥时，请同时填写 API Key 和 API Secret".to_string());
        }
        let creds = StoredCredentials {
            api_key: key_input,
            api_secret: secret_input,
        };
        gate_api::verify_credentials(
            &client,
            &creds,
            current.enable_usdt_perp,
            current.enable_btc_perp,
        )
        .await?;
        Some(creds)
    } else {
        None
    };

    let saved = storage::save_settings_and_creds(current, new_creds)?;
    *state.settings.lock().unwrap() = saved.clone();
    let _ = app.emit("settings-updated", &saved);
    Ok(saved)
}

#[tauri::command]
fn disconnect_account(app: AppHandle, state: State<'_, AppState>) -> Result<AppSettings, String> {
    let saved = storage::clear_credentials()?;
    *state.settings.lock().unwrap() = saved.clone();
    let _ = app.emit("settings-updated", &saved);
    Ok(saved)
}

#[tauri::command]
async fn search_gate_markets(
    state: State<'_, AppState>,
    query: String,
    market_filter: Option<String>,
) -> Result<Vec<MarketSearchItem>, String> {
    let client = state.http_client();
    let filter = market_filter.unwrap_or_else(|| "all".to_string());
    gate_api::search_gate_markets(&client, &query, &filter).await
}

#[tauri::command]
async fn add_watchlist_entry(
    app: AppHandle,
    state: State<'_, AppState>,
    symbol: String,
    pair: Option<String>,
    market_type: Option<String>,
) -> Result<AppSettings, String> {
    let mtype = market_type.unwrap_or_else(|| "spot".to_string());
    let clean_sym = symbol
        .trim()
        .to_ascii_uppercase()
        .replace("_USDT", "")
        .replace("/USDT", "")
        .replace("-USDT", "");
    if clean_sym.is_empty() || clean_sym.len() > 20 {
        return Err("请输入有效的币种代码，例如 SOL、DOGE、XAU".to_string());
    }
    let clean_pair = pair
        .map(|p| p.trim().to_ascii_uppercase())
        .filter(|p| !p.is_empty())
        .unwrap_or_else(|| format!("{clean_sym}_USDT"));
    let entry_id = format!("{mtype}:{clean_pair}");

    let mut current = state.settings.lock().unwrap().clone();
    if current.watchlist_entries.iter().any(|e| e.id == entry_id) {
        return Err(format!("{clean_sym} ({mtype}) 已在自选列表中"));
    }
    if current.watchlist_entries.len() >= 16 {
        return Err("自选列表最多支持 16 个标的".to_string());
    }

    let entry = WatchlistEntry {
        id: entry_id,
        symbol: clean_sym.clone(),
        pair: clean_pair.clone(),
        market_type: mtype.clone(),
    };

    let client = state.http_client();
    gate_api::fetch_entry_ticker(&client, &entry)
        .await
        .map_err(|_| format!("未在 Gate 找到 {clean_pair} ({mtype}) 行情，请确认代码或市场类型"))?;

    current.watchlist_entries.push(entry);
    let saved = storage::save_settings_and_creds(current, None)?;
    *state.settings.lock().unwrap() = saved.clone();
    let _ = app.emit("settings-updated", &saved);
    Ok(saved)
}

#[tauri::command]
fn remove_watchlist_entry(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<AppSettings, String> {
    let mut current = state.settings.lock().unwrap().clone();
    if current.watchlist_entries.len() <= 1 {
        return Err("至少保留 1 个自选标的".to_string());
    }
    current
        .watchlist_entries
        .retain(|e| e.id != id && e.symbol != id);
    let saved = storage::save_settings_and_creds(current, None)?;
    *state.settings.lock().unwrap() = saved.clone();
    let _ = app.emit("settings-updated", &saved);
    Ok(saved)
}

#[tauri::command]
fn reorder_watchlist_entry(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    direction: String,
) -> Result<AppSettings, String> {
    let mut current = state.settings.lock().unwrap().clone();
    if let Some(pos) = current.watchlist_entries.iter().position(|e| e.id == id) {
        if direction == "up" && pos > 0 {
            current.watchlist_entries.swap(pos, pos - 1);
        } else if direction == "down" && pos + 1 < current.watchlist_entries.len() {
            current.watchlist_entries.swap(pos, pos + 1);
        }
    }
    let saved = storage::save_settings_and_creds(current, None)?;
    *state.settings.lock().unwrap() = saved.clone();
    let _ = app.emit("settings-updated", &saved);
    Ok(saved)
}

#[tauri::command]
fn reset_watchlist(app: AppHandle, state: State<'_, AppState>) -> Result<AppSettings, String> {
    let mut current = state.settings.lock().unwrap().clone();
    current.watchlist_entries = default_watchlist_entries();
    let saved = storage::save_settings_and_creds(current, None)?;
    *state.settings.lock().unwrap() = saved.clone();
    let _ = app.emit("settings-updated", &saved);
    Ok(saved)
}

#[tauri::command]
fn add_hyperliquid_wallet(
    app: AppHandle,
    state: State<'_, AppState>,
    label: String,
    address: String,
) -> Result<AppSettings, String> {
    let clean_label = label.trim().to_string();
    let clean_addr = address.trim().to_ascii_lowercase();
    if clean_label.is_empty() {
        return Err("请填写地址备注名（例如：麻吉大哥 / 巨鲸A）".to_string());
    }
    let valid_hex = clean_addr.starts_with("0x")
        && clean_addr.len() == 42
        && clean_addr[2..].chars().all(|c| c.is_ascii_hexdigit());
    if !valid_hex {
        return Err("请输入有效的 42 位以太坊/Hyperliquid 0x 钱包地址".to_string());
    }
    let mut current = state.settings.lock().unwrap().clone();
    if current
        .hyperliquid_wallets
        .iter()
        .any(|w| w.address.eq_ignore_ascii_case(&clean_addr))
    {
        return Err("该 Hyperliquid 地址已在监控列表中".to_string());
    }
    current.hyperliquid_wallets.push(HyperliquidWalletConfig {
        id: format!("hl-{}", chrono::Utc::now().timestamp_millis()),
        label: clean_label,
        address: clean_addr,
        enabled: true,
    });
    let saved = storage::save_settings_and_creds(current, None)?;
    *state.settings.lock().unwrap() = saved.clone();
    let _ = app.emit("settings-updated", &saved);
    Ok(saved)
}

#[tauri::command]
fn remove_hyperliquid_wallet(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<AppSettings, String> {
    let mut current = state.settings.lock().unwrap().clone();
    current.hyperliquid_wallets.retain(|w| w.id != id);
    let saved = storage::save_settings_and_creds(current, None)?;
    *state.settings.lock().unwrap() = saved.clone();
    let _ = app.emit("settings-updated", &saved);
    Ok(saved)
}

#[tauri::command]
async fn add_watched_account(
    app: AppHandle,
    state: State<'_, AppState>,
    req: AddWatchedAccountRequest,
) -> Result<AppSettings, String> {
    let label = req.label.trim().to_string();
    let api_key = req.api_key.trim().to_string();
    let api_secret = req.api_secret.trim().to_string();
    if label.is_empty() {
        return Err("请填写观察账户备注名（例如：朋友A / 子账户1）".to_string());
    }
    if api_key.is_empty() || api_secret.is_empty() {
        return Err("请填写完整的只读 API Key 和 Secret".to_string());
    }
    if !req.enable_usdt_perp && !req.enable_btc_perp {
        return Err("请至少勾选一种永续合约类型".to_string());
    }

    let creds = StoredCredentials {
        api_key,
        api_secret,
    };
    let client = state.http_client();
    gate_api::verify_credentials(&client, &creds, req.enable_usdt_perp, req.enable_btc_perp)
        .await?;

    let saved = storage::add_watched_account(
        label,
        creds,
        req.enable_usdt_perp,
        req.enable_btc_perp,
    )?;
    *state.settings.lock().unwrap() = saved.clone();
    let _ = app.emit("settings-updated", &saved);
    Ok(saved)
}

#[tauri::command]
fn remove_watched_account(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<AppSettings, String> {
    let saved = storage::remove_watched_account(&id)?;
    *state.settings.lock().unwrap() = saved.clone();
    let _ = app.emit("settings-updated", &saved);
    Ok(saved)
}

#[tauri::command]
fn parse_key_file(path: String) -> Result<ParsedKeyFile, String> {
    storage::parse_key_file(&PathBuf::from(path))
}

#[tauri::command]
fn set_window_mode(
    app: AppHandle,
    state: State<'_, AppState>,
    always_on_top: Option<bool>,
    window_layer: Option<String>,
    locked: Option<bool>,
    compact_mode: Option<bool>,
    view_mode: Option<String>,
) -> Result<AppSettings, String> {
    let mut current = state.settings.lock().unwrap().clone();
    if let Some(layer) = window_layer {
        current.window_layer = layer;
        current.always_on_top = current.window_layer == "top";
    } else if let Some(v) = always_on_top {
        current.always_on_top = v;
        current.window_layer = if v { "top" } else { "normal" }.to_string();
    }
    if let Some(v) = locked {
        current.locked = v;
    }
    if let Some(mode) = view_mode {
        current.view_mode = mode;
        current.compact_mode = current.view_mode == "compact";
    } else if let Some(v) = compact_mode {
        current.compact_mode = v;
        current.view_mode = if v { "compact" } else { "full" }.to_string();
    }
    let saved = storage::save_settings_and_creds(current, None)?;
    *state.settings.lock().unwrap() = saved.clone();
    apply_window_flags(&app, &saved);
    let _ = app.emit("settings-updated", &saved);
    Ok(saved)
}

#[tauri::command]
fn send_notification(state: State<'_, AppState>, title: String, body: String) {
    let enabled = state.settings.lock().unwrap().enable_os_notify;
    if enabled {
        system_ops::send_os_notification(&title, &body);
    }
}

#[tauri::command]
async fn fetch_market_snapshot(state: State<'_, AppState>) -> Result<MarketSnapshot, String> {
    let client = state.http_client();
    let (entries, macros) = {
        let s = state.settings.lock().unwrap();
        (s.watchlist_entries.clone(), s.enabled_macros.clone())
    };
    Ok(market_feeds::fetch_market_snapshot(&client, &entries, &macros).await)
}

#[tauri::command]
async fn fetch_portfolio(state: State<'_, AppState>) -> Result<PortfolioSnapshot, String> {
    let client = state.http_client();
    let settings = state.settings.lock().unwrap().clone();
    let creds = storage::load_credentials();
    Ok(gate_api::fetch_portfolio(
        &client,
        creds.as_ref(),
        settings.enable_usdt_perp,
        settings.enable_btc_perp,
    )
    .await)
}

#[tauri::command]
async fn fetch_watched_monitor(state: State<'_, AppState>) -> Result<WatchedMonitorSnapshot, String> {
    let client = state.http_client();
    let (watchlist, hl_wallets) = {
        let s = state.settings.lock().unwrap();
        (s.watchlist.clone(), s.hyperliquid_wallets.clone())
    };
    let accounts = storage::load_watched_accounts();

    let (mut snap, hl_snaps) = tokio::join!(
        gate_api::fetch_watched_monitor(&client, &accounts, &watchlist),
        hyperliquid_api::fetch_all_wallets(&client, &hl_wallets),
    );
    snap.hyperliquid_wallets = hl_snaps;
    Ok(snap)
}

#[tauri::command]
async fn fetch_technical_snapshot(state: State<'_, AppState>) -> Result<TechnicalSnapshot, String> {
    let client = state.http_client();
    let watchlist = state.settings.lock().unwrap().watchlist.clone();
    Ok(gate_api::fetch_technical_snapshot(&client, &watchlist).await)
}

#[tauri::command]
async fn fetch_flash_news(state: State<'_, AppState>) -> Result<Vec<NewsItem>, String> {
    let client = state.http_client();
    let channel = state.settings.lock().unwrap().telegram_channel.clone();
    Ok(market_feeds::fetch_telegram_flash_news(&client, &channel).await)
}

#[tauri::command]
fn get_risk_config() -> RiskConfig {
    storage::load_risk_config()
}

#[tauri::command]
fn save_risk_config(config: RiskConfig) -> Result<RiskConfig, String> {
    storage::save_risk_config(config)
}

fn spawn_fullscreen_watcher(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut was_auto_compacted = false;
        let mut prev_view_mode = "full".to_string();

        loop {
            tokio::time::sleep(Duration::from_secs(3)).await;
            let (auto_enabled, current_mode) = {
                let state = app.state::<AppState>();
                let s = state.settings.lock().unwrap();
                (s.auto_compact_on_fullscreen, s.view_mode.clone())
            };
            if !auto_enabled {
                was_auto_compacted = false;
                continue;
            }

            let is_fs = tokio::task::spawn_blocking(system_ops::is_foreground_fullscreen)
                .await
                .unwrap_or(false);

            if is_fs && !was_auto_compacted && current_mode == "full" {
                prev_view_mode = current_mode;
                was_auto_compacted = true;
                let state = app.state::<AppState>();
                let _ = set_window_mode(
                    app.clone(),
                    state,
                    None,
                    None,
                    None,
                    None,
                    Some("compact".to_string()),
                );
            } else if !is_fs && was_auto_compacted {
                was_auto_compacted = false;
                let state = app.state::<AppState>();
                let _ = set_window_mode(
                    app.clone(),
                    state,
                    None,
                    None,
                    None,
                    None,
                    Some(prev_view_mode.clone()),
                );
            }
        }
    });
}

fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    let show_i = MenuItem::with_id(app, "show", "显示 / 隐藏小组件", true, None::<&str>)?;
    let layer_i = MenuItem::with_id(app, "cycle_layer", "切换层级（桌面/普通/置顶）", true, None::<&str>)?;
    let unlock_i = MenuItem::with_id(app, "toggle_lock", "解锁 / 锁定鼠标", true, None::<&str>)?;
    let mode_i = MenuItem::with_id(app, "cycle_mode", "切换视图（全量/精简/极简）", true, None::<&str>)?;
    let alerts_i = MenuItem::with_id(app, "open_alerts", "提醒和风控", true, None::<&str>)?;
    let settings_i = MenuItem::with_id(app, "open_settings", "设置", true, None::<&str>)?;
    let quit_i = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &show_i,
            &layer_i,
            &unlock_i,
            &mode_i,
            &alerts_i,
            &settings_i,
            &quit_i,
        ],
    )?;

    let icon = Image::from_bytes(include_bytes!("../icons/icon.png"))?;

    TrayIconBuilder::new()
        .icon(icon)
        .tooltip("Gate 行情小组件")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => {
                if let Some(win) = app.get_webview_window("main") {
                    if win.is_visible().unwrap_or(true) {
                        let _ = win.hide();
                    } else {
                        let _ = win.show();
                        let _ = win.set_focus();
                    }
                }
            }
            "cycle_layer" => {
                let state = app.state::<AppState>();
                let next = match state.settings.lock().unwrap().window_layer.as_str() {
                    "normal" => "top",
                    "top" => "desktop",
                    _ => "normal",
                }
                .to_string();
                let _ = set_window_mode(app.clone(), state, None, Some(next), None, None, None);
            }
            "toggle_lock" => {
                let state = app.state::<AppState>();
                let next = !state.settings.lock().unwrap().locked;
                let _ = set_window_mode(app.clone(), state, None, None, Some(next), None, None);
            }
            "cycle_mode" => {
                let state = app.state::<AppState>();
                let next = match state.settings.lock().unwrap().view_mode.as_str() {
                    "full" => "compact",
                    "compact" => "mini",
                    _ => "full",
                }
                .to_string();
                let _ = set_window_mode(app.clone(), state, None, None, None, None, Some(next));
            }
            "open_alerts" => {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.show();
                    let _ = win.set_focus();
                }
                let _ = app.emit("tray-action", "open-alerts");
            }
            "open_settings" => {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.show();
                    let _ = win.set_focus();
                }
                let _ = app.emit("tray-action", "open-settings");
            }
            "quit" => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.show();
                    let _ = win.set_focus();
                }
            }
        })
        .build(app)?;

    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let initial_settings = storage::load_settings();
    let initial_proxy = if initial_settings.proxy_url.trim().is_empty() {
        None
    } else {
        Some(initial_settings.proxy_url.as_str())
    };
    let app_state = AppState {
        client: Mutex::new(gate_api::build_http_client(initial_proxy)),
        settings: Mutex::new(initial_settings.clone()),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(app_state)
        .setup(move |app| {
            setup_tray(app)?;
            setup_global_shortcuts(app);
            apply_window_flags(app.handle(), &initial_settings);
            spawn_fullscreen_watcher(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            mark_first_run_done,
            save_settings,
            disconnect_account,
            search_gate_markets,
            add_watchlist_entry,
            remove_watchlist_entry,
            reorder_watchlist_entry,
            reset_watchlist,
            add_hyperliquid_wallet,
            remove_hyperliquid_wallet,
            add_watched_account,
            remove_watched_account,
            parse_key_file,
            set_window_mode,
            send_notification,
            fetch_market_snapshot,
            fetch_portfolio,
            fetch_watched_monitor,
            fetch_technical_snapshot,
            fetch_flash_news,
            get_risk_config,
            save_risk_config,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Gate Desktop Widget");
}
