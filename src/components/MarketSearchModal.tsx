import React, { useEffect, useRef, useState } from "react";
import { ArrowDown, ArrowUp, Flame, RotateCcw, Search, Star, X } from "lucide-react";
import { api } from "../api";
import type { MarketSearchItem, WatchlistEntry } from "../types";

interface Props {
  watchlistEntries: WatchlistEntry[];
  onClose: () => void;
  onAdd: (symbol: string, pair: string, marketType: "spot" | "futures") => Promise<void>;
  onRemove: (id: string) => Promise<void>;
  onReorder: (id: string, direction: "up" | "down") => Promise<void>;
  onReset: () => Promise<void>;
}

function fmtSmartPrice(n: number): string {
  if (!Number.isFinite(n) || n <= 0) return "--";
  const abs = Math.abs(n);
  const digits = abs >= 100 ? 2 : abs >= 1 ? 3 : abs >= 0.01 ? 5 : 6;
  return n.toLocaleString("en-US", {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  });
}

function fmtVol(v: number): string {
  if (!Number.isFinite(v) || v <= 0) return "--";
  if (v >= 1e9) return `$${(v / 1e9).toFixed(2)}B`;
  if (v >= 1e6) return `$${(v / 1e6).toFixed(1)}M`;
  if (v >= 1e3) return `$${(v / 1e3).toFixed(0)}K`;
  return `$${v.toFixed(0)}`;
}

export const MarketSearchModal: React.FC<Props> = ({
  watchlistEntries,
  onClose,
  onAdd,
  onRemove,
  onReorder,
  onReset,
}) => {
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<"all" | "spot" | "futures">("all");
  const [items, setItems] = useState<MarketSearchItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [activeIdx, setActiveIdx] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  useEffect(() => {
    let cancelled = false;
    const timer = setTimeout(() => {
      setLoading(true);
      api
        .searchGateMarkets(query.trim(), filter)
        .then((res) => {
          if (!cancelled) {
            setItems(res);
            setActiveIdx(0);
          }
        })
        .catch((e) => {
          if (!cancelled) setError(String(e));
        })
        .finally(() => {
          if (!cancelled) setLoading(false);
        });
    }, query.trim() ? 140 : 0);

    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [query, filter]);

  const isStarred = (id: string) => watchlistEntries.some((e) => e.id === id);

  const toggleStar = async (item: MarketSearchItem) => {
    setError(null);
    setBusyId(item.id);
    try {
      if (isStarred(item.id)) {
        await onRemove(item.id);
      } else {
        await onAdd(item.symbol, item.pair, item.marketType);
      }
    } catch (e) {
      setError(String(e));
    } finally {
      setBusyId(null);
    }
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      setActiveIdx((i) => Math.min(items.length - 1, i + 1));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setActiveIdx((i) => Math.max(0, i - 1));
    } else if (e.key === "Enter" && items[activeIdx]) {
      e.preventDefault();
      toggleStar(items[activeIdx]);
    } else if (e.key === "Escape") {
      e.preventDefault();
      onClose();
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card gate-search-modal" onClick={(e) => e.stopPropagation()}>
        <div className="gate-search-top">
          <div className="search-input-wrap">
            <Search size={14} className="search-ico" />
            <input
              ref={inputRef}
              type="text"
              className="text-input with-ico gate-search-input"
              placeholder="搜索 Gate 币种 / 永续合约（如 BTC、SOL、PEPE、XAU）"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              onKeyDown={handleKeyDown}
            />
            {query && (
              <button
                type="button"
                className="search-clear-btn"
                onClick={() => setQuery("")}
              >
                <X size={12} />
              </button>
            )}
          </div>
          <button className="icon-btn" onClick={onClose} title="关闭 (Esc)">
            <X size={16} />
          </button>
        </div>

        <div className="gate-search-tabs">
          {(["all", "spot", "futures"] as const).map((tab) => (
            <button
              key={tab}
              type="button"
              className={`gate-tab ${filter === tab ? "active" : ""}`}
              onClick={() => setFilter(tab)}
            >
              {tab === "all" ? "全部" : tab === "spot" ? "现货" : "USDT 永续"}
            </button>
          ))}
          <button
            type="button"
            className="link-btn"
            onClick={() => onReset()}
            title="恢复默认 BTC / ETH 自选"
          >
            <RotateCcw size={11} /> 恢复默认
          </button>
        </div>

        {/* Selected Watchlist Reorder Strip */}
        <div className="selected-strip">
          {watchlistEntries.map((entry, idx) => (
            <div key={entry.id} className="selected-pill">
              <span>
                {entry.symbol}
                {entry.marketType === "futures" ? "永" : ""}
              </span>
              <button
                type="button"
                className="tiny-ctl"
                disabled={idx === 0}
                onClick={() => onReorder(entry.id, "up")}
                title="前移"
              >
                <ArrowUp size={9} />
              </button>
              <button
                type="button"
                className="tiny-ctl"
                disabled={idx === watchlistEntries.length - 1}
                onClick={() => onReorder(entry.id, "down")}
                title="后移"
              >
                <ArrowDown size={9} />
              </button>
              {watchlistEntries.length > 1 && (
                <button
                  type="button"
                  className="tiny-ctl del"
                  onClick={() => onRemove(entry.id)}
                  title="移除"
                >
                  <X size={9} />
                </button>
              )}
            </div>
          ))}
        </div>

        {!query.trim() && (
          <div className="gate-hot-bar">
            <Flame size={12} className="hot-ico" />
            <span>Gate 热门交易对（按 24h 成交额排序）</span>
          </div>
        )}

        {error && <div className="banner-error" style={{ margin: "0 12px 6px" }}>{error}</div>}

        <div className="gate-list-head">
          <span>交易对 / 24h 额</span>
          <span>最新价 / 24h 涨跌</span>
        </div>

        <div className="gate-market-list">
          {loading ? (
            <div className="empty-state" style={{ padding: "18px 12px", textAlign: "center" }}>
              正在拉取 Gate 全市场实时行情...
            </div>
          ) : items.length === 0 ? (
            <div className="empty-state" style={{ padding: "18px 12px", textAlign: "center" }}>
              未找到匹配「{query}」的 Gate 现货或永续合约
            </div>
          ) : (
            items.map((item, idx) => {
              const starred = isStarred(item.id);
              const isBusy = busyId === item.id;
              return (
                <div
                  key={item.id}
                  className={`gate-market-row ${idx === activeIdx ? "focused" : ""}`}
                  onMouseEnter={() => setActiveIdx(idx)}
                  onClick={() => !isBusy && toggleStar(item)}
                >
                  <div className="gate-row-left">
                    <button
                      type="button"
                      className={`star-btn ${starred ? "starred" : ""}`}
                      disabled={isBusy}
                      title={starred ? "移出自选" : "加入自选"}
                    >
                      <Star
                        size={14}
                        fill={starred ? "#facc15" : "none"}
                        color={starred ? "#facc15" : "#64748b"}
                      />
                    </button>
                    <div className="gate-sym-col">
                      <div className="gate-sym-line">
                        <strong>{item.symbol}</strong>
                        <span className="muted-mini">
                          {item.marketType === "spot" ? "/USDT" : "USDT"}
                        </span>
                        <span
                          className={`mkt-badge ${
                            item.marketType === "futures" ? "fut" : "spot"
                          }`}
                        >
                          {item.marketType === "futures" ? "永续" : "现货"}
                        </span>
                      </div>
                      <div className="muted-mini mono">24h 额 {fmtVol(item.volume24h)}</div>
                    </div>
                  </div>

                  <div className="gate-row-right mono">
                    <div className="gate-price">{fmtSmartPrice(item.price)}</div>
                    <div className={item.change24hPct >= 0 ? "up" : "down"}>
                      {item.change24hPct >= 0 ? "+" : ""}
                      {item.change24hPct.toFixed(2)}%
                    </div>
                  </div>
                </div>
              );
            })
          )}
        </div>

        <div className="gate-search-foot muted-mini">
          <span>
            <kbd>↑</kbd> <kbd>↓</kbd> 选择 · <kbd>Enter</kbd> 点星收藏/取消 · <kbd>Esc</kbd> 关闭
          </span>
        </div>
      </div>
    </div>
  );
};
