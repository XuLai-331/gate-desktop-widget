import React, { useState } from "react";
import { Bell, Plus, Trash2, X } from "lucide-react";
import type { PriceAlertRule, RiskConfig, TriggeredNotice } from "../types";

interface Props {
  config: RiskConfig;
  watchlist: string[];
  notices: TriggeredNotice[];
  onClose: () => void;
  onSave: (next: RiskConfig) => Promise<void>;
  onClearNotices: () => void;
}

export const AlertsModal: React.FC<Props> = ({
  config,
  watchlist,
  notices,
  onClose,
  onSave,
  onClearNotices,
}) => {
  const symbols = watchlist.length > 0 ? watchlist : ["BTC", "ETH"];
  const [draft, setDraft] = useState<RiskConfig>(config);
  const [symbol, setSymbol] = useState<string>(symbols[0]);
  const [condition, setCondition] = useState<"above" | "below">("above");
  const [targetInput, setTargetInput] = useState("");
  const [saving, setSaving] = useState(false);

  const addRule = () => {
    const price = Number(targetInput);
    if (!Number.isFinite(price) || price <= 0) return;
    const rule: PriceAlertRule = {
      id: `${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
      symbol,
      condition,
      targetPrice: price,
      enabled: true,
      triggeredAt: null,
    };
    setDraft((prev) => ({ ...prev, priceRules: [rule, ...prev.priceRules] }));
    setTargetInput("");
  };

  const toggleRule = (id: string) => {
    setDraft((prev) => ({
      ...prev,
      priceRules: prev.priceRules.map((r) =>
        r.id === id ? { ...r, enabled: !r.enabled, triggeredAt: null } : r
      ),
    }));
  };

  const removeRule = (id: string) => {
    setDraft((prev) => ({
      ...prev,
      priceRules: prev.priceRules.filter((r) => r.id !== id),
    }));
  };

  const handleSave = async () => {
    setSaving(true);
    try {
      await onSave(draft);
      onClose();
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="modal-backdrop">
      <div className="modal-card">
        <div className="modal-header">
          <div className="modal-title">
            <Bell size={15} />
            <span>提醒和风控</span>
          </div>
          <button className="icon-btn" onClick={onClose} title="关闭">
            <X size={15} />
          </button>
        </div>

        <div className="modal-body">
          <section className="setting-section">
            <div className="section-label">自选币种价格提醒（单次触发后自动关闭）</div>
            <div className="rule-form">
              <select
                className="select-input"
                value={symbol}
                onChange={(e) => setSymbol(e.target.value)}
              >
                {symbols.map((s) => (
                  <option key={s} value={s}>
                    {s}
                  </option>
                ))}
              </select>
              <select
                className="select-input"
                value={condition}
                onChange={(e) => setCondition(e.target.value as "above" | "below")}
              >
                <option value="above">涨到 ≥</option>
                <option value="below">跌到 ≤</option>
              </select>
              <input
                type="number"
                className="text-input"
                placeholder="目标价格"
                value={targetInput}
                onChange={(e) => setTargetInput(e.target.value)}
              />
              <button className="btn-primary icon-only" onClick={addRule} type="button">
                <Plus size={14} />
              </button>
            </div>

            {draft.priceRules.length === 0 ? (
              <div className="muted-mini">暂无价格提醒规则</div>
            ) : (
              <div className="rule-list">
                {draft.priceRules.map((r) => (
                  <div key={r.id} className="rule-item">
                    <label className="checkbox-item">
                      <input
                        type="checkbox"
                        checked={r.enabled}
                        onChange={() => toggleRule(r.id)}
                      />
                      <span className="mono">
                        {r.symbol} {r.condition === "above" ? "≥" : "≤"}{" "}
                        {r.targetPrice.toLocaleString()}
                      </span>
                    </label>
                    <div className="rule-right">
                      {r.triggeredAt && <span className="tag-muted">已触发</span>}
                      <button
                        className="icon-btn"
                        onClick={() => removeRule(r.id)}
                        type="button"
                      >
                        <Trash2 size={13} />
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </section>

          <section className="setting-section">
            <div className="section-label">仓位风控与变动提醒</div>
            <label className="checkbox-item">
              <input
                type="checkbox"
                checked={draft.enableLiqWarn}
                onChange={(e) =>
                  setDraft((prev) => ({ ...prev, enableLiqWarn: e.target.checked }))
                }
              />
              <span>开启距估算强平价预警</span>
            </label>
            <div className="slider-row">
              <span>强平距离阈值</span>
              <input
                type="range"
                min={1}
                max={30}
                step={0.5}
                value={draft.liqDistanceWarnPct}
                onChange={(e) =>
                  setDraft((prev) => ({
                    ...prev,
                    liqDistanceWarnPct: Number(e.target.value),
                  }))
                }
              />
              <span className="mono">{draft.liqDistanceWarnPct.toFixed(1)}%</span>
            </div>

            <label className="checkbox-item">
              <input
                type="checkbox"
                checked={draft.enableDirectionAlert}
                onChange={(e) =>
                  setDraft((prev) => ({
                    ...prev,
                    enableDirectionAlert: e.target.checked,
                  }))
                }
              />
              <span>四周期综合方向变化时提醒（同轮去重）</span>
            </label>

            <label className="checkbox-item">
              <input
                type="checkbox"
                checked={draft.enableWatchedPosAlert}
                onChange={(e) =>
                  setDraft((prev) => ({
                    ...prev,
                    enableWatchedPosAlert: e.target.checked,
                  }))
                }
              />
              <span>他人 / 观察账户开平仓或仓位变动时提醒</span>
            </label>
          </section>

          <section className="setting-section">
            <div className="section-header-inline">
              <span className="section-label">近期触发记录</span>
              {notices.length > 0 && (
                <button className="link-btn" onClick={onClearNotices} type="button">
                  清空
                </button>
              )}
            </div>
            {notices.length === 0 ? (
              <div className="muted-mini">暂无触发记录</div>
            ) : (
              <div className="notice-log">
                {notices.slice(0, 8).map((n) => (
                  <div key={n.id} className={`notice-row level-${n.level}`}>
                    <span className="mono">{n.time}</span>
                    <strong>{n.title}</strong>
                    <span>{n.detail}</span>
                  </div>
                ))}
              </div>
            )}
          </section>
        </div>

        <div className="modal-footer">
          <div />
          <div className="footer-right">
            <button className="btn-secondary" onClick={onClose} type="button">
              取消
            </button>
            <button className="btn-primary" onClick={handleSave} disabled={saving} type="button">
              {saving ? "保存中..." : "保存风控"}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
