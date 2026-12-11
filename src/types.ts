export interface HyperliquidWalletConfig {
  id: string;
  label: string;
  address: string;
  enabled: boolean;
}

export interface HyperliquidPosition {
  coin: string;
  side: string;
  size: number;
  entryPx: number;
  positionValue: number;
  unrealizedPnl: number;
  liquidationPx: number | null;
  leverage: string | null;
}

export interface HyperliquidWalletSnapshot {
  id: string;
  label: string;
  address: string;
  accountValue: number;
  totalUnrealizedPnl: number;
  positions: HyperliquidPosition[];
  warning: string | null;
  updatedAt: number;
}

export interface WatchlistEntry {
  id: string;
  symbol: string;
  pair: string;
  marketType: "spot" | "futures";
}

export interface MarketSearchItem {
  id: string;
  symbol: string;
  pair: string;
  marketType: "spot" | "futures";
  displayName: string;
  price: number;
  change24hPct: number;
  volume24h: number;
}

export interface WatchedAccountPublic {
  id: string;
  label: string;
  apiKeyPreview: string;
  enableUsdtPerp: boolean;
  enableBtcPerp: boolean;
  enabled: boolean;
}

export interface AddWatchedAccountRequest {
  label: string;
  apiKey: string;
  apiSecret: string;
  enableUsdtPerp: boolean;
  enableBtcPerp: boolean;
}

export type WindowLayer = "desktop" | "normal" | "top";
export type ViewMode = "full" | "compact" | "mini";

export interface AppSettings {
  backgroundOpacity: number;
  enableUsdtPerp: boolean;
  enableBtcPerp: boolean;
  alwaysOnTop: boolean;
  windowLayer: WindowLayer;
  locked: boolean;
  compactMode: boolean;
  viewMode: ViewMode;
  autoCompactOnFullscreen: boolean;
  autoStart: boolean;
  firstRun: boolean;
  enableSound: boolean;
  enableOsNotify: boolean;
  telegramChannel: string;
  watchlist: string[];
  watchlistEntries: WatchlistEntry[];
  enabledMacros: string[];
  proxyUrl: string;
  hasCredentials: boolean;
  apiKeyPreview: string | null;
  watchedAccounts: WatchedAccountPublic[];
  hyperliquidWallets: HyperliquidWalletConfig[];
}

export interface SaveSettingsRequest {
  backgroundOpacity: number;
  enableUsdtPerp: boolean;
  enableBtcPerp: boolean;
  apiKey?: string;
  apiSecret?: string;
  telegramChannel?: string;
  proxyUrl?: string;
  autoStart?: boolean;
  autoCompactOnFullscreen?: boolean;
  enableSound?: boolean;
  enableOsNotify?: boolean;
  enabledMacros?: string[];
}

export interface ParsedKeyFile {
  apiKey: string;
  apiSecret: string;
}

export interface CryptoTicker {
  id: string;
  symbol: string;
  marketType: string;
  price: number;
  change24hPct: number;
  high24h: number;
  low24h: number;
  quoteVolume: number;
  status: string;
  updatedAt: number;
}

export interface TraditionalQuote {
  id: string;
  name: string;
  price: number;
  changePct: number;
  marketStatus: string;
  updatedAt: number;
}

export interface MarketSnapshot {
  tickers: CryptoTicker[];
  btc: CryptoTicker | null;
  eth: CryptoTicker | null;
  indices: TraditionalQuote[];
  gold: TraditionalQuote | null;
  macros: TraditionalQuote[];
  updatedAt: number;
}

export interface PositionItem {
  category: string;
  symbol: string;
  side: string;
  size: number;
  sizeUnit: string;
  entryPrice: number;
  markPrice: number;
  unrealizedPnl: number;
  liqPrice: number | null;
  liqDistancePct: number | null;
  stopLossPrice: number | null;
  takeProfitPrice: number | null;
  leverage: string | null;
}

export interface PortfolioSnapshot {
  connected: boolean;
  verified: boolean;
  positions: PositionItem[];
  totalUnrealizedPnl: number;
  warning: string | null;
  updatedAt: number;
}

export interface WatchedAccountSnapshot {
  id: string;
  label: string;
  verified: boolean;
  positions: PositionItem[];
  totalUnrealizedPnl: number;
  warning: string | null;
  updatedAt: number;
}

export interface WhaleRatioItem {
  symbol: string;
  topLsrAccount: number | null;
  topLsrSize: number | null;
  lsrTaker: number | null;
}

export interface WatchedMonitorSnapshot {
  accounts: WatchedAccountSnapshot[];
  whaleRatios: WhaleRatioItem[];
  hyperliquidWallets: HyperliquidWalletSnapshot[];
  updatedAt: number;
}

export interface TimeframeSignal {
  interval: string;
  label: string;
  bias: string;
  score: number;
  rsi14: number;
  ema12: number;
  ema26: number;
  macdDif: number;
  macdDea: number;
  macdHist: number;
  bbUpper: number;
  bbMid: number;
  bbLower: number;
  adx14: number;
  atr14: number;
  relVolume: number;
  reasons: string[];
}

export interface AssetDirection {
  symbol: string;
  overall: string;
  alignedCount: number;
  summary: string;
  timeframes: TimeframeSignal[];
  stale: boolean;
}

export interface DerivativesMetric {
  symbol: string;
  fundingRate: number;
  nextFundingTime: number;
  oiCurrent: number;
  oiChange15mPct: number | null;
  oiChange1hPct: number | null;
  spotVwap: number | null;
  markPrice: number;
  status: string;
}

export interface TechnicalSnapshot {
  directions: AssetDirection[];
  derivatives: DerivativesMetric[];
  updatedAt: number;
}

export interface NewsItem {
  id: string;
  timestamp: string;
  text: string;
  sentiment: string;
  url: string;
}

export interface PriceAlertRule {
  id: string;
  symbol: string;
  condition: "above" | "below";
  targetPrice: number;
  enabled: boolean;
  triggeredAt: number | null;
}

export interface RiskConfig {
  priceRules: PriceAlertRule[];
  liqDistanceWarnPct: number;
  enableLiqWarn: boolean;
  enableDirectionAlert: boolean;
  enableWatchedPosAlert: boolean;
}

export interface TriggeredNotice {
  id: string;
  time: string;
  title: string;
  detail: string;
  level: "info" | "warn" | "danger";
}
