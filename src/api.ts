import { invoke } from "@tauri-apps/api/core";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import type {
  AddWatchedAccountRequest,
  AppSettings,
  MarketSearchItem,
  MarketSnapshot,
  NewsItem,
  ParsedKeyFile,
  PortfolioSnapshot,
  RiskConfig,
  SaveSettingsRequest,
  TechnicalSnapshot,
  ViewMode,
  WatchedMonitorSnapshot,
  WindowLayer,
} from "./types";

export const api = {
  getSettings: () => invoke<AppSettings>("get_settings"),
  markFirstRunDone: () => invoke<AppSettings>("mark_first_run_done"),
  saveSettings: (req: SaveSettingsRequest) =>
    invoke<AppSettings>("save_settings", { req }),
  disconnectAccount: () => invoke<AppSettings>("disconnect_account"),
  searchGateMarkets: (query: string, marketFilter = "all") =>
    invoke<MarketSearchItem[]>("search_gate_markets", { query, marketFilter }),
  addWatchlistEntry: (params: {
    symbol: string;
    pair?: string;
    marketType?: "spot" | "futures";
  }) => invoke<AppSettings>("add_watchlist_entry", params),
  removeWatchlistEntry: (id: string) =>
    invoke<AppSettings>("remove_watchlist_entry", { id }),
  reorderWatchlistEntry: (id: string, direction: "up" | "down") =>
    invoke<AppSettings>("reorder_watchlist_entry", { id, direction }),
  resetWatchlist: () => invoke<AppSettings>("reset_watchlist"),
  addHyperliquidWallet: (label: string, address: string) =>
    invoke<AppSettings>("add_hyperliquid_wallet", { label, address }),
  removeHyperliquidWallet: (id: string) =>
    invoke<AppSettings>("remove_hyperliquid_wallet", { id }),
  addWatchedAccount: (req: AddWatchedAccountRequest) =>
    invoke<AppSettings>("add_watched_account", { req }),
  removeWatchedAccount: (id: string) =>
    invoke<AppSettings>("remove_watched_account", { id }),
  parseKeyFile: (path: string) => invoke<ParsedKeyFile>("parse_key_file", { path }),
  setWindowMode: (params: {
    alwaysOnTop?: boolean;
    windowLayer?: WindowLayer;
    locked?: boolean;
    compactMode?: boolean;
    viewMode?: ViewMode;
  }) => invoke<AppSettings>("set_window_mode", params),
  sendNotification: (title: string, body: string) =>
    invoke<void>("send_notification", { title, body }),
  fetchMarketSnapshot: () => invoke<MarketSnapshot>("fetch_market_snapshot"),
  fetchPortfolio: () => invoke<PortfolioSnapshot>("fetch_portfolio"),
  fetchWatchedMonitor: () => invoke<WatchedMonitorSnapshot>("fetch_watched_monitor"),
  fetchTechnicalSnapshot: () => invoke<TechnicalSnapshot>("fetch_technical_snapshot"),
  fetchFlashNews: () => invoke<NewsItem[]>("fetch_flash_news"),
  getRiskConfig: () => invoke<RiskConfig>("get_risk_config"),
  saveRiskConfig: (config: RiskConfig) =>
    invoke<RiskConfig>("save_risk_config", { config }),
  pickKeyTextFile: async (): Promise<string | null> => {
    const selected = await openDialog({
      multiple: false,
      filters: [{ name: "Text Files", extensions: ["txt", "env", "conf"] }],
    });
    return typeof selected === "string" ? selected : null;
  },
  openExternalUrl: async (url: string) => {
    try {
      await openUrl(url);
    } catch {
      window.open(url, "_blank", "noopener,noreferrer");
    }
  },
};
