import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  Activity,
  ExternalLink,
  Maximize2,
  Plus,
  RefreshCw,
  Users,
  X,
} from "lucide-react";
import { api } from "./api";
import { SettingsModal } from "./components/SettingsModal";
import { AlertsModal } from "./components/AlertsModal";
import { GuideModal } from "./components/GuideModal";
import { MarketSearchModal } from "./components/MarketSearchModal";
import type {
  AppSettings,
  MarketSnapshot,
  NewsItem,
  PortfolioSnapshot,
  RiskConfig,
  TechnicalSnapshot,
  TimeframeSignal,
  TriggeredNotice,
  ViewMode,
  WatchedMonitorSnapshot,
  WindowLayer,
} from "./types";

const DEFAULT_SETTINGS: AppSettings = {
  backgroundOpacity: 92,
  enableUsdtPerp: true,
  enableBtcPerp: false,
  alwaysOnTop: false,
  windowLayer: "normal",
  locked: false,
  compactMode: false,
  viewMode: "full",
  autoCompactOnFullscreen: true,
  autoStart: false,
  firstRun: false,
  enableSound: true,
  enableOsNotify: true,
  telegramChannel: "jin10data",
  watchlist: ["BTC", "ETH"],
  watchlistEntries: [
    { id: "spot:BTC_USDT", symbol: "BTC", pair: "BTC_USDT", marketType: "spot" },
    { id: "spot:ETH_USDT", symbol: "ETH", pair: "ETH_USDT", marketType: "spot" },
  ],
  enabledMacros: ["DJI", "SPX", "IXIC", "XAUUSD", "WTI", "BRENT"],
  proxyUrl: "",
  hasCredentials: false,
  apiKeyPreview: null,
  watchedAccounts: [],
  hyperliquidWallets: [
    {
      id: "hl-machi",
      label: "麻吉大哥 (machibigbrother.eth)",
      address: "0x020ca66c30bec2c4fe3861a94e4db4a498a35872",
      enabled: true,
    },
  ],
};

const DEFAULT_RISK: RiskConfig = {
  priceRules: [],
  liqDistanceWarnPct: 8,
  enableLiqWarn: true,
  enableDirectionAlert: true,
  enableWatchedPosAlert: true,
};

function fmtSmartPrice(n: number | undefined | null): string {
  if (n === undefined || n === null || !Number.isFinite(n) || n === 0) return "--";
  const abs = Math.abs(n);
  const digits = abs >= 100 ? 2 : abs >= 1 ? 3 : abs >= 0.01 ? 5 : 6;
  return n.toLocaleString("en-US", {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  });
}

function fmtPrice(n: number | undefined | null, digits = 2): string {
  if (n === undefined || n === null || !Number.isFinite(n) || n === 0) return "--";
  return n.toLocaleString("en-US", {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  });
}

function fmtPct(n: number | undefined | null, digits = 2): string {
  if (n === undefined || n === null || !Number.isFinite(n)) return "--";
  const sign = n > 0 ? "+" : "";
  return `${sign}${n.toFixed(digits)}%`;
}

function fmtCountdown(targetSec: number, nowSec: number): string {
  if (!targetSec || targetSec <= nowSec) return "--:--:--";
  const diff = Math.max(0, Math.floor(targetSec - nowSec));
  const h = Math.floor(diff / 3600);
  const m = Math.floor((diff % 3600) / 60);
  const s = diff % 60;
  return [h, m, s].map((v) => String(v).padStart(2, "0")).join(":");
}

function nowTimeStr(): string {
  return new Date().toTimeString().slice(0, 8);
}

function playBeep(level: "info" | "warn" | "danger") {
  try {
    const AudioCtx =
      window.AudioContext ||
      (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    if (!AudioCtx) return;
    const ctx = new AudioCtx();
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    osc.type = level === "danger" ? "sawtooth" : "sine";
    osc.frequency.value = level === "danger" ? 880 : level === "warn" ? 660 : 520;
    gain.gain.setValueAtTime(0.08, ctx.currentTime);
    gain.gain.exponentialRampToValueAtTime(0.001, ctx.currentTime + 0.24);
    osc.connect(gain);
    gain.connect(ctx.destination);
    osc.start();
    osc.stop(ctx.currentTime + 0.25);
  } catch {
    // ignore audio block
  }
}

export const App: React.FC = () => {
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [opacityPreview, setOpacityPreview] = useState<number | null>(null);
  const [riskConfig, setRiskConfig] = useState<RiskConfig>(DEFAULT_RISK);
  const [market, setMarket] = useState<MarketSnapshot | null>(null);
  const [portfolio, setPortfolio] = useState<PortfolioSnapshot | null>(null);
  const [watched, setWatched] = useState<WatchedMonitorSnapshot | null>(null);
  const [technical, setTechnical] = useState<TechnicalSnapshot | null>(null);
  const [news, setNews] = useState<NewsItem[]>([]);
  const [nowSec, setNowSec] = useState(() => Math.floor(Date.now() / 1000));

  const [tickDirs, setTickDirs] = useState<Record<string, "up" | "down" | "flat">>({});
  const prevPricesRef = useRef<Record<string, number>>({});
  const lastDirectionsRef = useRef<Record<string, string>>({});
  const warnedLiqRef = useRef<Set<string>>(new Set());
  const prevWatchedPosRef = useRef<Record<string, Record<string, number>>>({});
  const settingsRef = useRef<AppSettings>(DEFAULT_SETTINGS);

  // Market Search Modal state
  const [showAddCoin, setShowAddCoin] = useState(false);

  // Technical filter
  const [techFilter, setTechFilter] = useState<string>("ALL");

  const [showSettings, setShowSettings] = useState(false);
  const [showAlerts, setShowAlerts] = useState(false);
  const [showGuide, setShowGuide] = useState(false);
  const [selectedTf, setSelectedTf] = useState<{
    symbol: string;
    tf: TimeframeSignal;
  } | null>(null);
  const [notices, setNotices] = useState<TriggeredNotice[]>([]);
  const [activeToast, setActiveToast] = useState<TriggeredNotice | null>(null);
  const [loadingTech, setLoadingTech] = useState(false);

  useEffect(() => {
    settingsRef.current = settings;
  }, [settings]);

  const pushNotice = useCallback(
    (title: string, detail: string, level: "info" | "warn" | "danger") => {
      const item: TriggeredNotice = {
        id: `${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
        time: nowTimeStr(),
        title,
        detail,
        level,
      };
      setNotices((prev) => [item, ...prev].slice(0, 30));
      setActiveToast(item);
      if (settingsRef.current.enableSound) {
        playBeep(level);
      }
      if (settingsRef.current.enableOsNotify) {
        api.sendNotification(title, detail).catch(() => {});
      }
    },
    []
  );

  useEffect(() => {
    if (!activeToast) return;
    const t = setTimeout(() => setActiveToast(null), 6000);
    return () => clearTimeout(t);
  }, [activeToast]);

  // Initial load + first-run onboarding + Tauri tray events
  useEffect(() => {
    api
      .getSettings()
      .then((s) => {
        setSettings(s);
        if (s.firstRun && !s.hasCredentials) {
          setShowSettings(true);
        }
      })
      .catch(() => {});
    api
      .getRiskConfig()
      .then((r) => setRiskConfig(r))
      .catch(() => {});

    let unlistenSettings: (() => void) | undefined;
    let unlistenTray: (() => void) | undefined;

    listen<AppSettings>("settings-updated", (ev) => {
      setSettings(ev.payload);
    }).then((fn) => {
      unlistenSettings = fn;
    });

    listen<string>("tray-action", (ev) => {
      if (ev.payload === "open-settings") setShowSettings(true);
      if (ev.payload === "open-alerts") setShowAlerts(true);
    }).then((fn) => {
      unlistenTray = fn;
    });

    return () => {
      unlistenSettings?.();
      unlistenTray?.();
    };
  }, []);

  useEffect(() => {
    const id = setInterval(() => setNowSec(Math.floor(Date.now() / 1000)), 1000);
    return () => clearInterval(id);
  }, []);

  const watchlistKey = settings.watchlistEntries.map((e) => e.id).join(",");
  const macroKey = settings.enabledMacros.join(",");

  // Poll Market Snapshot (every 3s)
  const refreshMarket = useCallback(async () => {
    try {
      const snap = await api.fetchMarketSnapshot();
      const nextDirs: Record<string, "up" | "down" | "flat"> = {};
      for (const t of snap.tickers) {
        const prev = prevPricesRef.current[t.id];
        if (prev !== undefined && t.price > 0) {
          if (t.price > prev) nextDirs[t.id] = "up";
          else if (t.price < prev) nextDirs[t.id] = "down";
          else nextDirs[t.id] = "flat";
        }
        if (t.price > 0) prevPricesRef.current[t.id] = t.price;
      }
      if (Object.keys(nextDirs).length > 0) {
        setTickDirs((old) => ({ ...old, ...nextDirs }));
      }
      setMarket(snap);
    } catch {
      // ignore transient errors
    }
  }, []);

  useEffect(() => {
    refreshMarket();
    const id = setInterval(refreshMarket, 3000);
    return () => clearInterval(id);
  }, [refreshMarket, watchlistKey, macroKey]);

  // Poll Gate Portfolio (every 5s)
  const refreshPortfolio = useCallback(async () => {
    try {
      const snap = await api.fetchPortfolio();
      setPortfolio(snap);
    } catch {
      // ignore
    }
  }, []);

  useEffect(() => {
    refreshPortfolio();
    const id = setInterval(refreshPortfolio, 5000);
    return () => clearInterval(id);
  }, [refreshPortfolio, settings.hasCredentials, settings.enableUsdtPerp, settings.enableBtcPerp]);

  // Poll Watched Accounts & Whale Ratios (every 10s)
  const refreshWatched = useCallback(async () => {
    try {
      const snap = await api.fetchWatchedMonitor();
      setWatched(snap);
    } catch {
      // ignore
    }
  }, []);

  useEffect(() => {
    refreshWatched();
    const id = setInterval(refreshWatched, 10000);
    return () => clearInterval(id);
  }, [
    refreshWatched,
    settings.watchedAccounts.length,
    settings.hyperliquidWallets.length,
    watchlistKey,
  ]);

  // Poll Technical Indicators & Derivatives (every 30s)
  const refreshTechnical = useCallback(async () => {
    setLoadingTech(true);
    try {
      const snap = await api.fetchTechnicalSnapshot();
      setTechnical(snap);
    } catch {
      // ignore
    } finally {
      setLoadingTech(false);
    }
  }, []);

  useEffect(() => {
    refreshTechnical();
    const id = setInterval(refreshTechnical, 30000);
    return () => clearInterval(id);
  }, [refreshTechnical, watchlistKey]);

  // Poll Jin10 Flash News (every 45s)
  const refreshNews = useCallback(async () => {
    try {
      const items = await api.fetchFlashNews();
      setNews(items);
    } catch {
      // ignore
    }
  }, []);

  useEffect(() => {
    refreshNews();
    const id = setInterval(refreshNews, 45000);
    return () => clearInterval(id);
  }, [refreshNews, settings.telegramChannel]);

  // Price Alerts
  useEffect(() => {
    if (!market || riskConfig.priceRules.length === 0) return;
    let changed = false;
    const priceMap = new Map(market.tickers.map((t) => [t.symbol, t.price]));
    const nextRules = riskConfig.priceRules.map((rule) => {
      if (!rule.enabled) return rule;
      const currentPrice = priceMap.get(rule.symbol);
      if (!currentPrice) return rule;
      const hit =
        (rule.condition === "above" && currentPrice >= rule.targetPrice) ||
        (rule.condition === "below" && currentPrice <= rule.targetPrice);
      if (hit) {
        changed = true;
        pushNotice(
          `${rule.symbol} 价格提醒触发`,
          `当前价 ${fmtSmartPrice(currentPrice)} ${
            rule.condition === "above" ? "已涨到" : "已跌到"
          }目标 ${fmtSmartPrice(rule.targetPrice)}`,
          "warn"
        );
        return { ...rule, enabled: false, triggeredAt: Date.now() };
      }
      return rule;
    });
    if (changed) {
      const updated = { ...riskConfig, priceRules: nextRules };
      setRiskConfig(updated);
      api.saveRiskConfig(updated).catch(() => {});
    }
  }, [market, riskConfig, pushNotice]);

  // Liquidation Distance Risk
  useEffect(() => {
    if (!portfolio || !riskConfig.enableLiqWarn) return;
    for (const pos of portfolio.positions) {
      const key = `${pos.category}:${pos.symbol}:${pos.side}`;
      if (
        pos.liqDistancePct !== null &&
        pos.liqDistancePct <= riskConfig.liqDistanceWarnPct
      ) {
        if (!warnedLiqRef.current.has(key)) {
          warnedLiqRef.current.add(key);
          pushNotice(
            `强平风险预警 · ${pos.symbol}`,
            `${pos.side}单距估算强平价仅 ${pos.liqDistancePct.toFixed(2)}%`,
            "danger"
          );
        }
      } else {
        warnedLiqRef.current.delete(key);
      }
    }
  }, [portfolio, riskConfig.enableLiqWarn, riskConfig.liqDistanceWarnPct, pushNotice]);

  // Watched Account & Hyperliquid Whale Position Changes
  useEffect(() => {
    if (!watched || !riskConfig.enableWatchedPosAlert) return;

    const diffPositions = (
      keyId: string,
      label: string,
      currentMap: Record<string, number>,
      unit: string
    ) => {
      const prevMap = prevWatchedPosRef.current[keyId];
      if (prevMap) {
        for (const [k, sz] of Object.entries(currentMap)) {
          if (!(k in prevMap)) {
            pushNotice(`仓位变动 · ${label}`, `新开仓 ${k} (${sz}${unit})`, "info");
          } else if (Math.abs(prevMap[k] - sz) > 1e-4) {
            const action = sz > prevMap[k] ? "加仓" : "减仓";
            pushNotice(
              `仓位变动 · ${label}`,
              `${k} ${action}: ${prevMap[k]} → ${sz}${unit}`,
              "info"
            );
          }
        }
        for (const [k, oldSz] of Object.entries(prevMap)) {
          if (!(k in currentMap)) {
            pushNotice(`仓位变动 · ${label}`, `已平仓 ${k} (原 ${oldSz}${unit})`, "warn");
          }
        }
      }
      prevWatchedPosRef.current[keyId] = currentMap;
    };

    for (const acc of watched.accounts) {
      if (!acc.verified) continue;
      const currentMap: Record<string, number> = {};
      for (const p of acc.positions) {
        currentMap[`${p.symbol} ${p.side}`] = p.size;
      }
      diffPositions(`gate:${acc.id}`, acc.label, currentMap, " 张");
    }

    for (const hl of watched.hyperliquidWallets ?? []) {
      if (hl.warning) continue;
      const currentMap: Record<string, number> = {};
      for (const p of hl.positions) {
        currentMap[`${p.coin} ${p.side}`] = Number(p.size.toFixed(4));
      }
      diffPositions(`hl:${hl.id}`, hl.label, currentMap, "");
    }
  }, [watched, riskConfig.enableWatchedPosAlert, pushNotice]);

  // Direction Change Alerts
  useEffect(() => {
    if (!technical || !riskConfig.enableDirectionAlert) return;
    for (const dir of technical.directions) {
      if (dir.stale) continue;
      const prev = lastDirectionsRef.current[dir.symbol];
      if (prev && prev !== dir.overall && dir.overall !== "观望") {
        pushNotice(`${dir.symbol} 技术方向变化`, `${dir.overall} · ${dir.summary}`, "info");
      }
      lastDirectionsRef.current[dir.symbol] = dir.overall;
    }
  }, [technical, riskConfig.enableDirectionAlert, pushNotice]);

  const handleAddEntry = async (
    symbol: string,
    pair?: string,
    marketType: "spot" | "futures" = "spot"
  ) => {
    const updated = await api.addWatchlistEntry({ symbol, pair, marketType });
    setSettings(updated);
    refreshMarket();
  };

  const handleRemoveEntry = async (id: string) => {
    const updated = await api.removeWatchlistEntry(id);
    setSettings(updated);
    refreshMarket();
  };

  const handleReorderEntry = async (id: string, direction: "up" | "down") => {
    const updated = await api.reorderWatchlistEntry(id, direction);
    setSettings(updated);
    refreshMarket();
  };

  const handleResetWatchlist = async () => {
    const updated = await api.resetWatchlist();
    setSettings(updated);
    refreshMarket();
  };

  const effectiveOpacity = (opacityPreview ?? settings.backgroundOpacity) / 100;

  const cycleLayer = () => {
    const next: WindowLayer =
      settings.windowLayer === "normal"
        ? "top"
        : settings.windowLayer === "top"
        ? "desktop"
        : "normal";
    api.setWindowMode({ windowLayer: next }).then(setSettings).catch(() => {});
  };

  const toggleLock = () => {
    api.setWindowMode({ locked: !settings.locked }).then(setSettings).catch(() => {});
  };

  const cycleViewMode = () => {
    const next: ViewMode =
      settings.viewMode === "full"
        ? "compact"
        : settings.viewMode === "compact"
        ? "mini"
        : "full";
    api.setWindowMode({ viewMode: next }).then(setSettings).catch(() => {});
  };

  const setViewModeDirect = useCallback((mode: ViewMode) => {
    api.setWindowMode({ viewMode: mode }).then(setSettings).catch(() => {});
  }, []);

  const adjustOpacityBy = useCallback((delta: number) => {
    const cur = settingsRef.current;
    const nextOpacity = Math.max(0, Math.min(100, cur.backgroundOpacity + delta));
    if (nextOpacity === cur.backgroundOpacity) return;
    api
      .saveSettings({
        backgroundOpacity: nextOpacity,
        enableUsdtPerp: cur.enableUsdtPerp,
        enableBtcPerp: cur.enableBtcPerp,
      })
      .then(setSettings)
      .catch(() => {});
  }, []);

  // In-window keyboard shortcuts (ignored while typing in form inputs)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const isTyping =
        target &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.tagName === "SELECT" ||
          target.isContentEditable);

      if (e.key === "Escape") {
        if (showGuide) setShowGuide(false);
        else if (showSettings) {
          setOpacityPreview(null);
          setShowSettings(false);
        } else if (showAlerts) setShowAlerts(false);
        else if (showAddCoin) setShowAddCoin(false);
        else if (selectedTf) setSelectedTf(null);
        return;
      }

      if (isTyping) return;

      const key = e.key.toLowerCase();
      if (key === "1") {
        e.preventDefault();
        setViewModeDirect("full");
      } else if (key === "2") {
        e.preventDefault();
        setViewModeDirect("compact");
      } else if (key === "3") {
        e.preventDefault();
        setViewModeDirect("mini");
      } else if (key === "m" && !e.metaKey && !e.ctrlKey) {
        e.preventDefault();
        const cur = settingsRef.current.viewMode;
        setViewModeDirect(cur === "full" ? "compact" : cur === "compact" ? "mini" : "full");
      } else if (key === "t" && !e.metaKey && !e.ctrlKey) {
        e.preventDefault();
        const cur = settingsRef.current.windowLayer;
        const next: WindowLayer =
          cur === "normal" ? "top" : cur === "top" ? "desktop" : "normal";
        api.setWindowMode({ windowLayer: next }).then(setSettings).catch(() => {});
      } else if (key === "l" && !e.metaKey && !e.ctrlKey) {
        e.preventDefault();
        api
          .setWindowMode({ locked: !settingsRef.current.locked })
          .then(setSettings)
          .catch(() => {});
      } else if ((key === "/" || key === "a") && !e.metaKey && !e.ctrlKey) {
        e.preventDefault();
        if (settingsRef.current.viewMode === "mini") {
          setViewModeDirect("full");
        }
        setShowAddCoin(true);
      } else if (key === "r" && !e.metaKey && !e.ctrlKey) {
        e.preventDefault();
        refreshMarket();
        refreshPortfolio();
        refreshWatched();
        refreshTechnical();
        refreshNews();
      } else if (key === "," || (e.key === "," && (e.metaKey || e.ctrlKey))) {
        e.preventDefault();
        setShowSettings(true);
      } else if (key === "b" && !e.metaKey && !e.ctrlKey) {
        e.preventDefault();
        setShowAlerts(true);
      } else if (e.key === "?") {
        e.preventDefault();
        setShowGuide(true);
      } else if (e.key === "[") {
        e.preventDefault();
        adjustOpacityBy(-10);
      } else if (e.key === "]") {
        e.preventDefault();
        adjustOpacityBy(10);
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    showGuide,
    showSettings,
    showAlerts,
    showAddCoin,
    selectedTf,
    setViewModeDirect,
    adjustOpacityBy,
    refreshMarket,
    refreshPortfolio,
    refreshWatched,
    refreshTechnical,
    refreshNews,
  ]);

  const displayTickers = useMemo(() => {
    if (market?.tickers && market.tickers.length > 0) return market.tickers;
    return settings.watchlistEntries.map((e) => ({
      id: e.id,
      symbol: e.symbol,
      marketType: e.marketType,
      price: 0,
      change24hPct: 0,
      high24h: 0,
      low24h: 0,
      quoteVolume: 0,
      status: "加载中",
      updatedAt: 0,
    }));
  }, [market, settings.watchlistEntries]);

  const macroCards = useMemo(() => {
    const base =
      market?.macros && market.macros.length > 0
        ? [...market.macros]
        : [...(market?.indices ?? []), ...(market?.gold ? [market.gold] : [])];

    const wti = base.find((m) => m.id === "WTI");
    const brent = base.find((m) => m.id === "BRENT");
    if (wti && brent) {
      const bothLive = wti.price > 0 && brent.price > 0;
      const spread = bothLive ? brent.price - wti.price : 0;
      base.push({
        id: "OIL_SPREAD",
        name: "布伦特 - WTI 价差",
        price: spread,
        changePct: 0,
        marketStatus: bothLive ? "美元/桶" : "等待同步",
        updatedAt: Math.max(wti.updatedAt, brent.updatedAt),
      });
    }
    return base;
  }, [market]);

  // Items for Mini Scrolling Marquee Mode (all watchlist + macro/oil/gold)
  const marqueeItems = useMemo(() => {
    const items: { id: string; label: string; price: string; pct: number }[] = [];
    for (const t of displayTickers) {
      items.push({
        id: t.id,
        label: t.marketType === "futures" ? `${t.symbol}永续` : t.symbol,
        price: fmtSmartPrice(t.price),
        pct: t.change24hPct,
      });
    }
    for (const m of macroCards) {
      if (m.price > 0) {
        items.push({
          id: `macro:${m.id}`,
          label: m.name.replace(" XAU/USD", "").replace(" XAG/USD", ""),
          price: fmtPrice(m.price, 2),
          pct: m.changePct,
        });
      }
    }
    return items;
  }, [displayTickers, macroCards]);

  const layerLabel =
    settings.windowLayer === "top"
      ? "置顶"
      : settings.windowLayer === "desktop"
      ? "桌面"
      : "普通";

  const viewModeLabel =
    settings.viewMode === "full"
      ? "全量"
      : settings.viewMode === "compact"
      ? "精简"
      : "极简";

  const filteredDirections = useMemo(() => {
    const list = technical?.directions ?? [];
    if (techFilter === "ALL") return list;
    return list.filter((d) => d.symbol === techFilter);
  }, [technical, techFilter]);

  const filteredDerivatives = useMemo(() => {
    const list = technical?.derivatives ?? [];
    if (techFilter === "ALL") return list;
    return list.filter((d) => d.symbol === techFilter);
  }, [technical, techFilter]);

  // ======================== MINI SCROLLING TICKER MODE ========================
  if (settings.viewMode === "mini") {
    const durationSec = Math.max(12, marqueeItems.length * 4);
    return (
      <div
        className={`mini-shell ${effectiveOpacity < 0.25 ? "transparent-text-shadow" : ""}`}
        style={{ "--bg-alpha": effectiveOpacity } as React.CSSProperties}
      >
        <div className="mini-drag" data-tauri-drag-region title="按住拖动极简行情条">
          <Activity size={13} />
        </div>

        <div className="marquee-viewport">
          <div
            className="marquee-track"
            style={{ animationDuration: `${durationSec}s` }}
          >
            {[...marqueeItems, ...marqueeItems].map((item, idx) => (
              <div key={`${item.id}-${idx}`} className="marquee-item">
                <span className="marquee-sym">{item.label}</span>
                <span className="marquee-price mono">{item.price}</span>
                <span className={`marquee-pct mono ${item.pct >= 0 ? "up" : "down"}`}>
                  {fmtPct(item.pct)}
                </span>
              </div>
            ))}
          </div>
        </div>

        <div className="mini-actions">
          <button
            className="mini-expand-btn"
            onClick={() => setViewModeDirect("full")}
            title="恢复全量视图"
          >
            <Maximize2 size={12} />
          </button>
        </div>
      </div>
    );
  }

  // ======================== FULL & COMPACT WIDGET MODE ========================
  return (
    <div
      className={`widget-shell ${effectiveOpacity < 0.25 ? "transparent-text-shadow" : ""}`}
      style={{ "--bg-alpha": effectiveOpacity } as React.CSSProperties}
    >
      {/* Top Draggable Header */}
      <header className="widget-header" data-tauri-drag-region>
        <div className="brand" data-tauri-drag-region>
          <span className="brand-icon">
            <Activity size={14} />
          </span>
          <span className="brand-title" data-tauri-drag-region>
            Gate 行情
          </span>
        </div>

        <div className="header-controls">
          <button
            className={`pill-btn ${settings.windowLayer !== "normal" ? "active" : ""}`}
            onClick={cycleLayer}
            title="点击循环切换层级：普通 → 置顶 → 桌面沉底"
          >
            {layerLabel}
          </button>
          <button
            className={`pill-btn ${settings.locked ? "active" : ""}`}
            onClick={toggleLock}
            title="锁定后鼠标可穿透，需从系统托盘解锁"
          >
            锁定
          </button>
          <button
            className={`pill-btn ${settings.viewMode !== "full" ? "active" : ""}`}
            onClick={cycleViewMode}
            title="点击循环切换：全量 → 精简 → 极简滚动条"
          >
            {viewModeLabel}
          </button>
          <button className="pill-btn" onClick={() => setShowSettings(true)}>
            设置
          </button>
        </div>
      </header>

      {/* Active Alert Toast */}
      {activeToast && (
        <div className={`toast-banner level-${activeToast.level}`}>
          <div>
            <strong>{activeToast.title}</strong> · {activeToast.detail}
          </div>
          <button className="toast-close" onClick={() => setActiveToast(null)}>
            ×
          </button>
        </div>
      )}

      {/* Main Scrollable Content */}
      <main className="widget-body">
        {/* Watchlist Spot & Futures */}
        <section className="block">
          <div className="block-meta">
            <span>Gate 自选行情（现货 / 永续）</span>
            <div className="meta-right">
              <span>24h 涨跌</span>
              <button
                className="chip-add-btn"
                onClick={() => setShowAddCoin(true)}
                title="搜索 Gate 全市场现货与永续合约 (快捷键 /)"
              >
                <Plus size={10} /> 搜索自选
              </button>
            </div>
          </div>

          <div className="spot-grid">
            {displayTickers.map((t) => (
              <div key={t.id} className="spot-card">
                <div className="spot-top">
                  <span className="sym">
                    {t.symbol}
                    {t.marketType === "futures" && (
                      <span className="mini-type-tag">永续</span>
                    )}
                  </span>
                  <div className="spot-top-right">
                    <span className={`chg ${t.change24hPct >= 0 ? "up" : "down"}`}>
                      {fmtPct(t.change24hPct)}
                    </span>
                    {settings.watchlistEntries.length > 1 && (
                      <button
                        className="coin-remove-btn"
                        title={`移除 ${t.symbol}`}
                        onClick={() => handleRemoveEntry(t.id)}
                      >
                        <X size={10} />
                      </button>
                    )}
                  </div>
                </div>
                <div className={`spot-price mono tick-${tickDirs[t.id] ?? "flat"}`}>
                  {fmtSmartPrice(t.price)}
                </div>
              </div>
            ))}
          </div>
        </section>

        {/* US Indices, Gold, Oil & Macro */}
        <section className="block">
          <div className="block-meta">
            <span>美股指数 · 贵金属 · 原油与宏观</span>
            <span>当日涨跌</span>
          </div>
          <div className="trad-grid">
            {macroCards.map((q) => (
              <div key={q.id} className="trad-card">
                <div className="trad-top">
                  <span className="trad-name">{q.name}</span>
                  <span
                    className={`status-pill ${q.marketStatus === "交易中" ? "live" : ""}`}
                  >
                    {q.marketStatus}
                  </span>
                </div>
                  <div className="trad-bottom">
                    <span
                      className={`trad-price mono ${
                        q.id === "OIL_SPREAD"
                          ? ""
                          : q.changePct >= 0
                          ? "up"
                          : "down"
                      }`}
                    >
                      {q.id === "OIL_SPREAD"
                        ? q.marketStatus === "等待同步"
                          ? "--"
                          : `${q.price >= 0 ? "+" : ""}${q.price.toFixed(2)}`
                        : fmtPrice(q.price, 2)}
                    </span>
                    <span
                      className={`trad-chg mono ${
                        q.id === "OIL_SPREAD"
                          ? "muted-mini"
                          : q.changePct >= 0
                          ? "up"
                          : "down"
                      }`}
                    >
                      {q.id === "OIL_SPREAD" ? "Brent-WTI" : fmtPct(q.changePct)}
                    </span>
                  </div>
              </div>
            ))}
          </div>
        </section>

        {/* Own Gate Positions */}
        <section className="block card-box">
          <div className="pos-header">
            <span className="pos-title">我的 Gate 持仓</span>
            <div className="pos-right">
              <span className="pnl-label">
                未实现盈亏{" "}
                {portfolio?.connected && portfolio.verified && (
                  <strong
                    className={`mono ${
                      portfolio.totalUnrealizedPnl >= 0 ? "up" : "down"
                    }`}
                  >
                    {portfolio.totalUnrealizedPnl >= 0 ? "+" : ""}
                    {portfolio.totalUnrealizedPnl.toFixed(2)}
                  </strong>
                )}
              </span>
              <button className="mini-btn" onClick={() => setShowAlerts(true)}>
                提醒
              </button>
            </div>
          </div>

          {!portfolio?.connected ? (
            <div
              className="empty-state clickable"
              onClick={() => setShowSettings(true)}
            >
              打开设置连接 Gate 只读 API。
            </div>
          ) : portfolio.warning && !portfolio.verified ? (
            <div className="warn-state">{portfolio.warning}</div>
          ) : portfolio.positions.length === 0 ? (
            <div className="empty-state">空仓</div>
          ) : (
            <div className="pos-list">
              {portfolio.positions.map((pos, idx) => (
                <div key={`${pos.category}-${pos.symbol}-${idx}`} className="pos-row">
                  <div className="pos-row-top">
                    <div className="pos-sym-wrap">
                      <span className={`side-tag ${pos.side === "多" ? "long" : "short"}`}>
                        {pos.side}
                      </span>
                      <span className="pos-sym">{pos.symbol}</span>
                      <span className="cat-tag">{pos.category}</span>
                      {pos.leverage && <span className="cat-tag">{pos.leverage}</span>}
                    </div>
                    <span
                      className={`mono pos-pnl ${
                        pos.unrealizedPnl >= 0 ? "up" : "down"
                      }`}
                    >
                      {pos.unrealizedPnl >= 0 ? "+" : ""}
                      {pos.unrealizedPnl.toFixed(2)}
                    </span>
                  </div>
                  <div className="pos-row-sub mono">
                    <span>
                      量 {pos.size} {pos.sizeUnit}
                    </span>
                    <span>开 {fmtSmartPrice(pos.entryPrice)}</span>
                    <span>标 {fmtSmartPrice(pos.markPrice)}</span>
                    <span>
                      强平 {pos.liqPrice ? fmtSmartPrice(pos.liqPrice) : "--"}
                      {pos.liqDistancePct !== null
                        ? ` (${pos.liqDistancePct.toFixed(1)}%)`
                        : ""}
                    </span>
                  </div>
                  <div className="pos-sl-row">
                    {pos.stopLossPrice ? (
                      <span className="sl-tag ok mono">
                        止损 @{fmtSmartPrice(pos.stopLossPrice)}
                      </span>
                    ) : (
                      <span className="sl-tag none">未设止损</span>
                    )}
                    {pos.takeProfitPrice && (
                      <span className="sl-tag tp mono">
                        止盈 @{fmtSmartPrice(pos.takeProfitPrice)}
                      </span>
                    )}
                  </div>
                </div>
              ))}
            </div>
          )}
        </section>

        {/* Full-Mode Only Sections */}
        {settings.viewMode === "full" && (
          <>
            {/* Other Accounts & Gate Whale Position Monitor */}
            <section className="block card-box">
              <div className="pos-header">
                <span className="pos-title inline-title">
                  <Users size={12} /> 他人仓位监控 · 大户多空
                </span>
                <button className="mini-btn" onClick={() => setShowSettings(true)}>
                  + 管理监控
                </button>
              </div>

              {(watched?.whaleRatios ?? []).length > 0 && (
                <div className="whale-grid">
                  {(watched?.whaleRatios ?? []).map((w) => (
                    <div key={w.symbol} className="whale-card">
                      <div className="whale-sym">{w.symbol} 大户</div>
                      <div className="whale-vals mono">
                        <span>
                          账户多空{" "}
                          <strong
                            className={(w.topLsrAccount ?? 1) >= 1 ? "up" : "down"}
                          >
                            {w.topLsrAccount ? w.topLsrAccount.toFixed(2) : "--"}
                          </strong>
                        </span>
                        <span>
                          持仓多空{" "}
                          <strong
                            className={(w.topLsrSize ?? 1) >= 1 ? "up" : "down"}
                          >
                            {w.topLsrSize ? w.topLsrSize.toFixed(2) : "--"}
                          </strong>
                        </span>
                      </div>
                    </div>
                  ))}
                </div>
              )}

              {/* Hyperliquid Public Whale Positions (Machi Big Brother & custom wallets) */}
              {(watched?.hyperliquidWallets ?? []).length > 0 && (
                <div className="watched-list">
                  {(watched?.hyperliquidWallets ?? []).map((hl) => (
                    <div key={hl.id} className="watched-box hl-box">
                      <div className="watched-head">
                        <span className="inline-title">
                          <span className="hl-badge">HL 公开</span>
                          <strong>{hl.label}</strong>
                        </span>
                        <span
                          className={`mono ${
                            hl.totalUnrealizedPnl >= 0 ? "up" : "down"
                          }`}
                        >
                          浮盈 {hl.totalUnrealizedPnl >= 0 ? "+" : ""}
                          {hl.totalUnrealizedPnl.toFixed(2)}
                        </span>
                      </div>
                      <div className="muted-mini mono">
                        地址 {hl.address.slice(0, 6)}...{hl.address.slice(-4)} · 账户权益 $
                        {fmtPrice(hl.accountValue, 0)}
                      </div>
                      {hl.warning ? (
                        <div className="warn-state">{hl.warning}</div>
                      ) : hl.positions.length === 0 ? (
                        <div className="muted-mini">当前空仓</div>
                      ) : (
                        <div className="pos-list">
                          {hl.positions.map((pos, idx) => (
                            <div key={`${hl.id}-${pos.coin}-${idx}`} className="pos-row">
                              <div className="pos-row-top">
                                <div className="pos-sym-wrap">
                                  <span
                                    className={`side-tag ${
                                      pos.side === "多" ? "long" : "short"
                                    }`}
                                  >
                                    {pos.side}
                                  </span>
                                  <span className="pos-sym">{pos.coin}</span>
                                  {pos.leverage && (
                                    <span className="cat-tag">{pos.leverage}</span>
                                  )}
                                </div>
                                <span
                                  className={`mono pos-pnl ${
                                    pos.unrealizedPnl >= 0 ? "up" : "down"
                                  }`}
                                >
                                  {pos.unrealizedPnl >= 0 ? "+" : ""}
                                  {pos.unrealizedPnl.toFixed(2)}
                                </span>
                              </div>
                              <div className="pos-row-sub mono">
                                <span>数量 {pos.size.toFixed(4)}</span>
                                <span>开 {fmtSmartPrice(pos.entryPx)}</span>
                                <span>
                                  爆仓{" "}
                                  {pos.liquidationPx
                                    ? fmtSmartPrice(pos.liquidationPx)
                                    : "未提供"}
                                </span>
                              </div>
                            </div>
                          ))}
                        </div>
                      )}
                    </div>
                  ))}
                </div>
              )}

              {(watched?.accounts ?? []).length === 0 ? (
                <div
                  className="empty-state clickable"
                  onClick={() => setShowSettings(true)}
                >
                  未添加他人/子账户只读监控。点击「+ 管理监控」添加授权只读 Key，实时追踪开平仓。
                </div>
              ) : (
                <div className="watched-list">
                  {(watched?.accounts ?? []).map((acc) => (
                    <div key={acc.id} className="watched-box">
                      <div className="watched-head">
                        <strong>{acc.label}</strong>
                        <span
                          className={`mono ${
                            acc.totalUnrealizedPnl >= 0 ? "up" : "down"
                          }`}
                        >
                          盈亏 {acc.totalUnrealizedPnl >= 0 ? "+" : ""}
                          {acc.totalUnrealizedPnl.toFixed(2)}
                        </span>
                      </div>
                      {acc.warning && !acc.verified ? (
                        <div className="warn-state">{acc.warning}</div>
                      ) : acc.positions.length === 0 ? (
                        <div className="muted-mini">当前空仓</div>
                      ) : (
                        <div className="pos-list">
                          {acc.positions.map((pos, idx) => (
                            <div key={`${acc.id}-${pos.symbol}-${idx}`} className="pos-row">
                              <div className="pos-row-top">
                                <div className="pos-sym-wrap">
                                  <span
                                    className={`side-tag ${
                                      pos.side === "多" ? "long" : "short"
                                    }`}
                                  >
                                    {pos.side}
                                  </span>
                                  <span className="pos-sym">{pos.symbol}</span>
                                  <span className="cat-tag">{pos.category}</span>
                                </div>
                                <span
                                  className={`mono pos-pnl ${
                                    pos.unrealizedPnl >= 0 ? "up" : "down"
                                  }`}
                                >
                                  {pos.unrealizedPnl >= 0 ? "+" : ""}
                                  {pos.unrealizedPnl.toFixed(2)}
                                </span>
                              </div>
                              <div className="pos-row-sub mono">
                                <span>
                                  量 {pos.size} {pos.sizeUnit}
                                </span>
                                <span>开 {fmtSmartPrice(pos.entryPrice)}</span>
                                <span>
                                  强平 {pos.liqPrice ? fmtSmartPrice(pos.liqPrice) : "--"}
                                </span>
                                {pos.stopLossPrice && (
                                  <span>止损 {fmtSmartPrice(pos.stopLossPrice)}</span>
                                )}
                              </div>
                            </div>
                          ))}
                        </div>
                      )}
                    </div>
                  ))}
                </div>
              )}
            </section>

            {/* 4-Timeframe Technical Direction (supports all watchlist symbols) */}
            <section className="block card-box">
              <div className="pos-header">
                <span className="pos-title">技术方向</span>
                <div className="pos-right">
                  <span className="muted-mini">Gate 已收盘 K 线</span>
                  <button
                    className="icon-btn"
                    onClick={refreshTechnical}
                    title="刷新技术指标"
                  >
                    <RefreshCw size={12} className={loadingTech ? "spin" : ""} />
                  </button>
                </div>
              </div>

              {(technical?.directions ?? []).length > 2 && (
                <div className="filter-tabs">
                  <button
                    type="button"
                    className={`filter-tab ${techFilter === "ALL" ? "active" : ""}`}
                    onClick={() => setTechFilter("ALL")}
                  >
                    全部
                  </button>
                  {(technical?.directions ?? []).map((d) => (
                    <button
                      key={d.symbol}
                      type="button"
                      className={`filter-tab ${techFilter === d.symbol ? "active" : ""}`}
                      onClick={() => setTechFilter(d.symbol)}
                    >
                      {d.symbol}
                    </button>
                  ))}
                </div>
              )}

              {filteredDirections.map((dir) => (
                <div key={dir.symbol} className="dir-group">
                  <div className="dir-head">
                    <span className="dir-sym">{dir.symbol}</span>
                    <span
                      className={`dir-badge ${
                        dir.overall === "适合做多"
                          ? "bull"
                          : dir.overall === "适合做空"
                          ? "bear"
                          : "neutral"
                      }`}
                    >
                      {dir.overall}
                    </span>
                  </div>
                  <div className="tf-grid">
                    {dir.timeframes.map((tf) => {
                      const isSel =
                        selectedTf?.symbol === dir.symbol &&
                        selectedTf.tf.interval === tf.interval;
                      return (
                        <button
                          key={tf.interval}
                          className={`tf-cell ${
                            tf.bias === "多"
                              ? "bull"
                              : tf.bias === "空"
                              ? "bear"
                              : "neutral"
                          } ${isSel ? "selected" : ""}`}
                          onClick={() =>
                            setSelectedTf(isSel ? null : { symbol: dir.symbol, tf })
                          }
                        >
                          <span className="tf-label">{tf.label}</span>
                          <span className="tf-bias">{tf.bias}</span>
                        </button>
                      );
                    })}
                  </div>
                </div>
              ))}

              {selectedTf && (
                <div className="tf-detail">
                  <div className="tf-detail-head">
                    <span>
                      {selectedTf.symbol} · {selectedTf.tf.label} 指标依据
                    </span>
                    <button className="link-btn" onClick={() => setSelectedTf(null)}>
                      收起
                    </button>
                  </div>
                  <div className="tf-metrics mono">
                    <span>RSI14: {selectedTf.tf.rsi14.toFixed(1)}</span>
                    <span>ADX14: {selectedTf.tf.adx14.toFixed(1)}</span>
                    <span>相对量: {selectedTf.tf.relVolume.toFixed(2)}x</span>
                    <span>ATR14: {fmtSmartPrice(selectedTf.tf.atr14)}</span>
                    <span>
                      EMA12/26: {fmtSmartPrice(selectedTf.tf.ema12)} /{" "}
                      {fmtSmartPrice(selectedTf.tf.ema26)}
                    </span>
                    <span>MACD柱: {selectedTf.tf.macdHist.toFixed(3)}</span>
                    <span>
                      布林: {fmtSmartPrice(selectedTf.tf.bbLower)} ~{" "}
                      {fmtSmartPrice(selectedTf.tf.bbUpper)}
                    </span>
                  </div>
                  <ul className="reason-list">
                    {selectedTf.tf.reasons.map((r, i) => (
                      <li key={i}>{r}</li>
                    ))}
                  </ul>
                </div>
              )}
            </section>

            {/* Derivatives: Funding Rate, OI, VWAP */}
            <section className="block card-box">
              <div className="pos-header">
                <span className="pos-title">资金费率 · OI · VWAP</span>
                <span className="muted-mini">Gate USDT 永续 / 现货</span>
              </div>
              <div className="deriv-list">
                {filteredDerivatives.map((d) => (
                  <div key={d.symbol} className="deriv-card">
                    <div className="deriv-top">
                      <strong>{d.symbol}</strong>
                      <span className="mono muted-mini">
                        倒计时 {fmtCountdown(d.nextFundingTime, nowSec)}
                      </span>
                    </div>
                    <div className="deriv-grid mono">
                      <div>
                        <span className="k">费率</span>
                        <span className={d.fundingRate >= 0 ? "up" : "down"}>
                          {(d.fundingRate * 100).toFixed(4)}%
                        </span>
                      </div>
                      <div>
                        <span className="k">OI 15m</span>
                        <span className={(d.oiChange15mPct ?? 0) >= 0 ? "up" : "down"}>
                          {fmtPct(d.oiChange15mPct)}
                        </span>
                      </div>
                      <div>
                        <span className="k">OI 1h</span>
                        <span className={(d.oiChange1hPct ?? 0) >= 0 ? "up" : "down"}>
                          {fmtPct(d.oiChange1hPct)}
                        </span>
                      </div>
                      <div>
                        <span className="k">VWAP</span>
                        <span>{fmtSmartPrice(d.spotVwap)}</span>
                      </div>
                    </div>
                  </div>
                ))}
              </div>
            </section>

            {/* Jin10 Flash News */}
            <section className="block card-box">
              <div className="pos-header">
                <span className="pos-title">金十快讯</span>
                <div className="pos-right">
                  <span className="muted-mini">@{settings.telegramChannel}</span>
                  <button className="icon-btn" onClick={refreshNews} title="刷新快讯">
                    <RefreshCw size={12} />
                  </button>
                </div>
              </div>
              {news.length === 0 ? (
                <div className="empty-state">
                  暂无快讯（开启本地 TUN 或在设置中填写代理即可访问 Telegram 公开频道）。
                </div>
              ) : (
                <div className="news-list">
                  {news.slice(0, 12).map((item) => (
                    <div key={item.id} className="news-item">
                      <div className="news-meta">
                        <span className="mono muted-mini">{item.timestamp}</span>
                        <span
                          className={`sent-tag ${
                            item.sentiment === "偏利多"
                              ? "bull"
                              : item.sentiment === "偏利空"
                              ? "bear"
                              : "neutral"
                          }`}
                        >
                          {item.sentiment}
                        </span>
                        <button
                          className="link-btn"
                          onClick={() => api.openExternalUrl(item.url)}
                        >
                          原文 <ExternalLink size={10} />
                        </button>
                      </div>
                      <p className="news-text">{item.text}</p>
                    </div>
                  ))}
                </div>
              )}
            </section>
          </>
        )}
      </main>

      {showSettings && (
        <SettingsModal
          settings={settings}
          onClose={() => {
            setOpacityPreview(null);
            setShowSettings(false);
          }}
          onSaved={(next) => {
            setOpacityPreview(null);
            setSettings(next);
            refreshPortfolio();
            refreshWatched();
            refreshMarket();
          }}
          onOpacityPreview={(val) => setOpacityPreview(val)}
          onOpenGuide={() => setShowGuide(true)}
        />
      )}

      {showAlerts && (
        <AlertsModal
          config={riskConfig}
          watchlist={settings.watchlist}
          notices={notices}
          onClose={() => setShowAlerts(false)}
          onSave={async (next) => {
            const saved = await api.saveRiskConfig(next);
            setRiskConfig(saved);
          }}
          onClearNotices={() => setNotices([])}
        />
      )}

      {showAddCoin && (
        <MarketSearchModal
          watchlistEntries={settings.watchlistEntries}
          onClose={() => setShowAddCoin(false)}
          onAdd={handleAddEntry}
          onRemove={handleRemoveEntry}
          onReorder={handleReorderEntry}
          onReset={handleResetWatchlist}
        />
      )}

      {showGuide && <GuideModal onClose={() => setShowGuide(false)} />}
    </div>
  );
};

export default App;
