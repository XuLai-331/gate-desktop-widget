use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

use crate::models::{
    default_macro_ids, default_watchlist, default_watchlist_entries, AppSettings, ParsedKeyFile,
    RiskConfig, WatchedAccountPublic, WatchlistEntry,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredCredentials {
    pub api_key: String,
    pub api_secret: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredWatchedAccount {
    pub id: String,
    pub label: String,
    pub encrypted_creds: String,
    pub enable_usdt_perp: bool,
    pub enable_btc_perp: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone)]
pub struct DecryptedWatchedAccount {
    pub id: String,
    pub label: String,
    pub creds: StoredCredentials,
    pub enable_usdt_perp: bool,
    pub enable_btc_perp: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct PersistedState {
    pub settings: AppSettings,
    pub risk_config: RiskConfig,
    pub encrypted_creds: Option<String>,
    #[serde(default)]
    pub watched_accounts: Vec<StoredWatchedAccount>,
}

fn config_dir() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("gate-desktop-widget")
}

fn state_file_path() -> PathBuf {
    config_dir().join("state.json")
}

fn derive_machine_key() -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"gate-desktop-widget-v1-local-seal:");
    if let Ok(user) = std::env::var("USER").or_else(|_| std::env::var("USERNAME")) {
        hasher.update(user.as_bytes());
    }
    if let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
        hasher.update(home.as_bytes());
    }
    let result = hasher.finalize();
    let mut key = [0u8; 32];
    key.copy_from_slice(&result);
    key
}

fn encrypt_credentials(creds: &StoredCredentials) -> Result<String, String> {
    let json = serde_json::to_vec(creds).map_err(|e| e.to_string())?;
    let key = derive_machine_key();
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|e| e.to_string())?;
    let mut nonce_bytes = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, json.as_ref())
        .map_err(|e| format!("加密凭据失败: {e}"))?;
    let mut combined = Vec::with_capacity(12 + ciphertext.len());
    combined.extend_from_slice(&nonce_bytes);
    combined.extend_from_slice(&ciphertext);
    Ok(B64.encode(combined))
}

fn decrypt_credentials(encoded: &str) -> Result<StoredCredentials, String> {
    let combined = B64.decode(encoded).map_err(|e| e.to_string())?;
    if combined.len() < 13 {
        return Err("凭据数据已损坏".to_string());
    }
    let (nonce_bytes, ciphertext) = combined.split_at(12);
    let key = derive_machine_key();
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|e| e.to_string())?;
    let nonce = Nonce::from_slice(nonce_bytes);
    let plain = cipher
        .decrypt(nonce, ciphertext)
        .map_err(|_| "解密凭据失败，请重新输入 API Key 和 Secret".to_string())?;
    serde_json::from_slice(&plain).map_err(|e| e.to_string())
}

pub fn mask_api_key(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    if chars.len() <= 8 {
        return "****".to_string();
    }
    let head: String = chars[..4].iter().collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{head}****{tail}")
}

fn to_public_watched(list: &[StoredWatchedAccount]) -> Vec<WatchedAccountPublic> {
    list.iter()
        .map(|w| {
            let preview = decrypt_credentials(&w.encrypted_creds)
                .map(|c| mask_api_key(&c.api_key))
                .unwrap_or_else(|_| "****".to_string());
            WatchedAccountPublic {
                id: w.id.clone(),
                label: w.label.clone(),
                api_key_preview: preview,
                enable_usdt_perp: w.enable_usdt_perp,
                enable_btc_perp: w.enable_btc_perp,
                enabled: w.enabled,
            }
        })
        .collect()
}

fn normalize_settings(s: &mut AppSettings) {
    if s.watchlist_entries.is_empty() {
        if !s.watchlist.is_empty() {
            s.watchlist_entries = s
                .watchlist
                .iter()
                .map(|sym| WatchlistEntry {
                    id: format!("spot:{sym}_USDT"),
                    symbol: sym.clone(),
                    pair: format!("{sym}_USDT"),
                    market_type: "spot".to_string(),
                })
                .collect();
        } else {
            s.watchlist_entries = default_watchlist_entries();
        }
    }
    s.watchlist = s
        .watchlist_entries
        .iter()
        .map(|e| e.symbol.clone())
        .collect();
    if s.watchlist.is_empty() {
        s.watchlist = default_watchlist();
    }
    if s.enabled_macros.is_empty() {
        s.enabled_macros = default_macro_ids();
    }
    if s.view_mode.is_empty() {
        s.view_mode = if s.compact_mode {
            "compact".to_string()
        } else {
            "full".to_string()
        };
    }
    s.compact_mode = s.view_mode == "compact";
    if s.window_layer.is_empty() {
        s.window_layer = if s.always_on_top {
            "top".to_string()
        } else {
            "normal".to_string()
        };
    }
    s.always_on_top = s.window_layer == "top";
}

fn load_persisted() -> PersistedState {
    let path = state_file_path();
    if let Ok(content) = fs::read_to_string(&path) {
        if let Ok(mut parsed) = serde_json::from_str::<PersistedState>(&content) {
            normalize_settings(&mut parsed.settings);
            parsed.settings.has_credentials = parsed.encrypted_creds.is_some();
            if let Some(ref enc) = parsed.encrypted_creds {
                if let Ok(creds) = decrypt_credentials(enc) {
                    parsed.settings.api_key_preview = Some(mask_api_key(&creds.api_key));
                }
            }
            parsed.settings.watched_accounts = to_public_watched(&parsed.watched_accounts);
            return parsed;
        }
    }
    PersistedState::default()
}

fn save_persisted(state: &PersistedState) -> Result<(), String> {
    let dir = config_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("创建配置目录失败: {e}"))?;
    let json = serde_json::to_string_pretty(state).map_err(|e| e.to_string())?;
    fs::write(state_file_path(), json).map_err(|e| format!("保存配置失败: {e}"))
}

pub fn load_settings() -> AppSettings {
    load_persisted().settings
}

pub fn load_credentials() -> Option<StoredCredentials> {
    let persisted = load_persisted();
    persisted
        .encrypted_creds
        .as_deref()
        .and_then(|enc| decrypt_credentials(enc).ok())
}

pub fn load_watched_accounts() -> Vec<DecryptedWatchedAccount> {
    let persisted = load_persisted();
    persisted
        .watched_accounts
        .into_iter()
        .filter_map(|w| {
            let creds = decrypt_credentials(&w.encrypted_creds).ok()?;
            Some(DecryptedWatchedAccount {
                id: w.id,
                label: w.label,
                creds,
                enable_usdt_perp: w.enable_usdt_perp,
                enable_btc_perp: w.enable_btc_perp,
                enabled: w.enabled,
            })
        })
        .collect()
}

pub fn save_settings_and_creds(
    mut settings: AppSettings,
    creds: Option<StoredCredentials>,
) -> Result<AppSettings, String> {
    let mut persisted = load_persisted();
    if let Some(c) = creds {
        let enc = encrypt_credentials(&c)?;
        settings.has_credentials = true;
        settings.api_key_preview = Some(mask_api_key(&c.api_key));
        persisted.encrypted_creds = Some(enc);
    } else {
        settings.has_credentials = persisted.encrypted_creds.is_some();
        if let Some(ref enc) = persisted.encrypted_creds {
            if let Ok(c) = decrypt_credentials(enc) {
                settings.api_key_preview = Some(mask_api_key(&c.api_key));
            }
        }
    }
    normalize_settings(&mut settings);
    settings.watched_accounts = to_public_watched(&persisted.watched_accounts);
    persisted.settings = settings.clone();
    save_persisted(&persisted)?;
    Ok(settings)
}

pub fn add_watched_account(
    label: String,
    creds: StoredCredentials,
    enable_usdt_perp: bool,
    enable_btc_perp: bool,
) -> Result<AppSettings, String> {
    let mut persisted = load_persisted();
    let enc = encrypt_credentials(&creds)?;
    let id = format!(
        "wa-{}",
        chrono::Utc::now().timestamp_millis()
    );
    persisted.watched_accounts.push(StoredWatchedAccount {
        id,
        label,
        encrypted_creds: enc,
        enable_usdt_perp,
        enable_btc_perp,
        enabled: true,
    });
    persisted.settings.watched_accounts = to_public_watched(&persisted.watched_accounts);
    save_persisted(&persisted)?;
    Ok(persisted.settings)
}

pub fn remove_watched_account(id: &str) -> Result<AppSettings, String> {
    let mut persisted = load_persisted();
    persisted.watched_accounts.retain(|w| w.id != id);
    persisted.settings.watched_accounts = to_public_watched(&persisted.watched_accounts);
    save_persisted(&persisted)?;
    Ok(persisted.settings)
}

pub fn clear_credentials() -> Result<AppSettings, String> {
    let mut persisted = load_persisted();
    persisted.encrypted_creds = None;
    persisted.settings.has_credentials = false;
    persisted.settings.api_key_preview = None;
    save_persisted(&persisted)?;
    Ok(persisted.settings)
}

pub fn load_risk_config() -> RiskConfig {
    load_persisted().risk_config
}

pub fn save_risk_config(config: RiskConfig) -> Result<RiskConfig, String> {
    let mut persisted = load_persisted();
    persisted.risk_config = config.clone();
    save_persisted(&persisted)?;
    Ok(config)
}

pub fn parse_key_file(path: &Path) -> Result<ParsedKeyFile, String> {
    let content = fs::read_to_string(path).map_err(|e| format!("读取密钥文件失败: {e}"))?;
    let mut api_key = String::new();
    let mut api_secret = String::new();

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=').or_else(|| line.split_once(':')) {
            let key_name = k.trim().to_ascii_lowercase();
            let val = v.trim().trim_matches('"').trim_matches('\'').to_string();
            if key_name == "key" || key_name == "api_key" || key_name == "apikey" {
                api_key = val;
            } else if key_name == "secret" || key_name == "api_secret" || key_name == "apisecret" {
                api_secret = val;
            }
        }
    }

    if api_key.is_empty() || api_secret.is_empty() {
        return Err("未在文件中识别到有效的 Key= 和 Secret= 行".to_string());
    }

    Ok(ParsedKeyFile {
        api_key,
        api_secret,
    })
}
