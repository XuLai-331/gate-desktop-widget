import React, { useState } from "react";
import {
  X,
  FileText,
  ShieldCheck,
  Unlink,
  Plus,
  Trash2,
  Users,
  BookOpen,
} from "lucide-react";
import { api } from "../api";
import type { AppSettings } from "../types";

const MACRO_OPTIONS: { id: string; label: string }[] = [
  { id: "DJI", label: "道琼斯" },
  { id: "SPX", label: "标普 500" },
  { id: "IXIC", label: "纳斯达克" },
  { id: "XAUUSD", label: "黄金 XAU" },
  { id: "XAGUSD", label: "白银 XAG" },
  { id: "WTI", label: "WTI 原油" },
  { id: "BRENT", label: "布伦特原油" },
  { id: "DXY", label: "美元指数" },
  { id: "US10Y", label: "美债 10Y" },
];

interface Props {
  settings: AppSettings;
  onClose: () => void;
  onSaved: (next: AppSettings) => void;
  onOpacityPreview: (opacity: number) => void;
  onOpenGuide: () => void;
}

export const SettingsModal: React.FC<Props> = ({
  settings,
  onClose,
  onSaved,
  onOpacityPreview,
  onOpenGuide,
}) => {
  const [opacity, setOpacity] = useState(settings.backgroundOpacity);
  const [apiKey, setApiKey] = useState("");
  const [apiSecret, setApiSecret] = useState("");
  const [enableUsdtPerp, setEnableUsdtPerp] = useState(settings.enableUsdtPerp);
  const [enableBtcPerp, setEnableBtcPerp] = useState(settings.enableBtcPerp);
  const [telegramChannel, setTelegramChannel] = useState(settings.telegramChannel);
  const [proxyUrl, setProxyUrl] = useState(settings.proxyUrl || "");
  const [autoStart, setAutoStart] = useState(settings.autoStart);
  const [autoCompactFs, setAutoCompactFs] = useState(settings.autoCompactOnFullscreen);
  const [enableSound, setEnableSound] = useState(settings.enableSound);
  const [enableOsNotify, setEnableOsNotify] = useState(settings.enableOsNotify);
  const [enabledMacros, setEnabledMacros] = useState<string[]>(
    settings.enabledMacros.length > 0
      ? settings.enabledMacros
      : ["DJI", "SPX", "IXIC", "XAUUSD", "WTI", "BRENT"]
  );
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);

  // Watched account form
  const [waLabel, setWaLabel] = useState("");
  const [waKey, setWaKey] = useState("");
  const [waSecret, setWaSecret] = useState("");
  const [waUsdt, setWaUsdt] = useState(true);
  const [waBtc, setWaBtc] = useState(false);
  const [waBusy, setWaBusy] = useState(false);

  // Hyperliquid public wallet form
  const [hlLabel, setHlLabel] = useState("");
  const [hlAddress, setHlAddress] = useState("");
  const [hlBusy, setHlBusy] = useState(false);

  const toggleMacro = (id: string) => {
    setEnabledMacros((prev) => {
      if (prev.includes(id)) {
        if (prev.length <= 1) return prev;
        return prev.filter((x) => x !== id);
      }
      return [...prev, id];
    });
  };

  const handleLoadFromFile = async () => {
    setError(null);
    setMessage(null);
    try {
      const path = await api.pickKeyTextFile();
      if (!path) return;
      const parsed = await api.parseKeyFile(path);
      setApiKey(parsed.apiKey);
      setApiSecret(parsed.apiSecret);
      setMessage("已从文本文件导入 Key 和 Secret，请点击「验证并保存」。");
    } catch (e) {
      setError(String(e));
    }
  };

  const handleSave = async () => {
    setSaving(true);
    setError(null);
    setMessage(null);
    try {
      const updated = await api.saveSettings({
        backgroundOpacity: opacity,
        enableUsdtPerp,
        enableBtcPerp,
        apiKey: apiKey.trim() || undefined,
        apiSecret: apiSecret.trim() || undefined,
        telegramChannel: telegramChannel.trim() || "jin10data",
        proxyUrl: proxyUrl.trim(),
        autoStart,
        autoCompactOnFullscreen: autoCompactFs,
        enableSound,
        enableOsNotify,
        enabledMacros,
      });
      onSaved(updated);
      onClose();
    } catch (e) {
      setError(String(e));
    } finally {
      setSaving(false);
    }
  };

  const handleDisconnect = async () => {
    setSaving(true);
    setError(null);
    try {
      const updated = await api.disconnectAccount();
      setApiKey("");
      setApiSecret("");
      onSaved(updated);
      setMessage("已断开主账户并从本机移除凭据。");
    } catch (e) {
      setError(String(e));
    } finally {
      setSaving(false);
    }
  };

  const handleAddWatched = async () => {
    setWaBusy(true);
    setError(null);
    setMessage(null);
    try {
      const updated = await api.addWatchedAccount({
        label: waLabel.trim(),
        apiKey: waKey.trim(),
        apiSecret: waSecret.trim(),
        enableUsdtPerp: waUsdt,
        enableBtcPerp: waBtc,
      });
      setWaLabel("");
      setWaKey("");
      setWaSecret("");
      onSaved(updated);
      setMessage("已验证并添加他人/观察账户，主界面将实时监控其仓位变化。");
    } catch (e) {
      setError(String(e));
    } finally {
      setWaBusy(false);
    }
  };

  const handleRemoveWatched = async (id: string) => {
    setError(null);
    try {
      const updated = await api.removeWatchedAccount(id);
      onSaved(updated);
    } catch (e) {
      setError(String(e));
    }
  };

  const handleAddHlWallet = async () => {
    setHlBusy(true);
    setError(null);
    setMessage(null);
    try {
      const updated = await api.addHyperliquidWallet(hlLabel.trim(), hlAddress.trim());
      setHlLabel("");
      setHlAddress("");
      onSaved(updated);
      setMessage("已添加 Hyperliquid 公开地址，主界面将实时监控其链上仓位。");
    } catch (e) {
      setError(String(e));
    } finally {
      setHlBusy(false);
    }
  };

  const handleRemoveHlWallet = async (id: string) => {
    setError(null);
    try {
      const updated = await api.removeHyperliquidWallet(id);
      onSaved(updated);
    } catch (e) {
      setError(String(e));
    }
  };

  const handleLater = () => {
    if (settings.firstRun) {
      api.markFirstRunDone().then(onSaved).catch(() => {});
    }
    onClose();
  };

  return (
    <div className="modal-backdrop">
      <div className="modal-card">
        <div className="modal-header">
          <div className="modal-title">
            <ShieldCheck size={15} />
            <span>Gate 行情 · 设置</span>
          </div>
          <div className="inline-actions">
            <button className="mini-btn" onClick={onOpenGuide} type="button">
              <BookOpen size={11} /> 图文教程
            </button>
            <button className="icon-btn" onClick={handleLater} title="关闭">
              <X size={15} />
            </button>
          </div>
        </div>

        <div className="modal-body">
          <section className="setting-section">
            <div className="section-label">显示与系统行为</div>
            <div className="slider-row">
              <span>背景不透明度</span>
              <input
                type="range"
                min={0}
                max={100}
                value={opacity}
                onChange={(e) => {
                  const val = Number(e.target.value);
                  setOpacity(val);
                  onOpacityPreview(val);
                }}
              />
              <span className="mono">{opacity}%</span>
            </div>

            <div className="checkbox-grid">
              <label className="checkbox-item">
                <input
                  type="checkbox"
                  checked={autoStart}
                  onChange={(e) => setAutoStart(e.target.checked)}
                />
                <span>开机自动启动</span>
              </label>
              <label className="checkbox-item">
                <input
                  type="checkbox"
                  checked={autoCompactFs}
                  onChange={(e) => setAutoCompactFs(e.target.checked)}
                />
                <span>前台全屏自动切精简</span>
              </label>
              <label className="checkbox-item">
                <input
                  type="checkbox"
                  checked={enableSound}
                  onChange={(e) => setEnableSound(e.target.checked)}
                />
                <span>预警提示音</span>
              </label>
              <label className="checkbox-item">
                <input
                  type="checkbox"
                  checked={enableOsNotify}
                  onChange={(e) => setEnableOsNotify(e.target.checked)}
                />
                <span>系统原生通知</span>
              </label>
            </div>
          </section>

          <section className="setting-section">
            <div className="section-label">美股指数 · 贵金属 · 原油与宏观</div>
            <div className="macro-chips">
              {MACRO_OPTIONS.map((m) => (
                <button
                  key={m.id}
                  type="button"
                  className={`macro-chip ${enabledMacros.includes(m.id) ? "active" : ""}`}
                  onClick={() => toggleMacro(m.id)}
                >
                  {m.label}
                </button>
              ))}
            </div>
          </section>

          <section className="setting-section">
            <div className="section-label">主账户（仅需 Gate API v4 只读权限）</div>
            {settings.hasCredentials ? (
              <div className="hint-text">
                已保存主账户凭据（{settings.apiKeyPreview}）。两栏留空可沿用现有凭据。
              </div>
            ) : (
              <div className="hint-text">
                填入 Gate API v4 只读 Key 和 Secret 即可显示持仓与止损单；也可点击「稍后连接」先看公开行情。
              </div>
            )}

            <label className="field-label">API Key</label>
            <input
              type="text"
              className="text-input"
              placeholder={settings.hasCredentials ? "留空沿用已保存 Key" : "粘贴 Gate API Key"}
              value={apiKey}
              onChange={(e) => setApiKey(e.target.value)}
              autoComplete="off"
            />

            <label className="field-label">API Secret</label>
            <input
              type="password"
              className="text-input"
              placeholder={
                settings.hasCredentials ? "留空沿用已保存 Secret" : "粘贴 Gate API Secret"
              }
              value={apiSecret}
              onChange={(e) => setApiSecret(e.target.value)}
              autoComplete="off"
            />

            <div className="inline-actions">
              <button className="btn-secondary" onClick={handleLoadFromFile} type="button">
                <FileText size={13} />
                <span>从文件读取</span>
              </button>
              <span className="muted-mini">支持 Key=... / Secret=... 两行 TXT</span>
            </div>

            <div className="checkbox-row">
              <label className="checkbox-item">
                <input
                  type="checkbox"
                  checked={enableUsdtPerp}
                  onChange={(e) => setEnableUsdtPerp(e.target.checked)}
                />
                <span>USDT 永续</span>
              </label>
              <label className="checkbox-item">
                <input
                  type="checkbox"
                  checked={enableBtcPerp}
                  onChange={(e) => setEnableBtcPerp(e.target.checked)}
                />
                <span>BTC 币本位</span>
              </label>
            </div>
            <div className="muted-mini">
              Gate CFD（手）和 Gate 股票（股）仓位会自动读取（需开启对应只读权限，无仓位时自动隐藏；仅看这两类时可取消上方永续勾选）。
            </div>
          </section>

          <section className="setting-section">
            <div className="section-label inline-title">
              <Users size={13} />
              <span>Hyperliquid 链上公开巨鲸仓位（免 API Key）</span>
            </div>
            <div className="hint-text">
              默认内置麻吉大哥（machibigbrother.eth），也可添加任意 Hyperliquid 0x 钱包地址实时追踪开平仓与爆仓价。
            </div>

            {settings.hyperliquidWallets.length > 0 && (
              <div className="rule-list">
                {settings.hyperliquidWallets.map((w) => (
                  <div key={w.id} className="rule-item">
                    <div>
                      <strong>{w.label}</strong>{" "}
                      <span className="muted-mini mono">
                        {w.address.slice(0, 6)}...{w.address.slice(-4)}
                      </span>
                    </div>
                    <button
                      className="icon-btn"
                      onClick={() => handleRemoveHlWallet(w.id)}
                      type="button"
                      title="移除该链上监控地址"
                    >
                      <Trash2 size={13} />
                    </button>
                  </div>
                ))}
              </div>
            )}

            <input
              type="text"
              className="text-input"
              placeholder="巨鲸备注名（例如：巨鲸A / 某交易员）"
              value={hlLabel}
              onChange={(e) => setHlLabel(e.target.value)}
            />
            <div className="add-coin-row">
              <input
                type="text"
                className="text-input mono"
                placeholder="0x 开头的 42 位 Hyperliquid 钱包地址"
                value={hlAddress}
                onChange={(e) => setHlAddress(e.target.value)}
              />
              <button
                className="btn-secondary"
                onClick={handleAddHlWallet}
                disabled={hlBusy}
                type="button"
              >
                <Plus size={13} />
                <span>添加</span>
              </button>
            </div>
          </section>

          <section className="setting-section">
            <div className="section-label inline-title">
              <Users size={13} />
              <span>他人 / 多账户仓位监控（只读授权）</span>
            </div>
            <div className="hint-text">
              添加朋友分享的只读 API Key 或子账户，本地加密保存并实时监控开平仓与止损状态。
            </div>

            {settings.watchedAccounts.length > 0 && (
              <div className="rule-list">
                {settings.watchedAccounts.map((w) => (
                  <div key={w.id} className="rule-item">
                    <div>
                      <strong>{w.label}</strong>{" "}
                      <span className="muted-mini mono">{w.apiKeyPreview}</span>
                    </div>
                    <button
                      className="icon-btn"
                      onClick={() => handleRemoveWatched(w.id)}
                      type="button"
                      title="移除该监控账户"
                    >
                      <Trash2 size={13} />
                    </button>
                  </div>
                ))}
              </div>
            )}

            <input
              type="text"
              className="text-input"
              placeholder="备注名（例如：朋友A / 实盘小号）"
              value={waLabel}
              onChange={(e) => setWaLabel(e.target.value)}
            />
            <input
              type="text"
              className="text-input"
              placeholder="对方只读 API Key"
              value={waKey}
              onChange={(e) => setWaKey(e.target.value)}
              autoComplete="off"
            />
            <input
              type="password"
              className="text-input"
              placeholder="对方只读 API Secret"
              value={waSecret}
              onChange={(e) => setWaSecret(e.target.value)}
              autoComplete="off"
            />
            <div className="inline-actions">
              <label className="checkbox-item">
                <input
                  type="checkbox"
                  checked={waUsdt}
                  onChange={(e) => setWaUsdt(e.target.checked)}
                />
                <span>USDT 永续</span>
              </label>
              <label className="checkbox-item">
                <input
                  type="checkbox"
                  checked={waBtc}
                  onChange={(e) => setWaBtc(e.target.checked)}
                />
                <span>BTC 币本位</span>
              </label>
              <button
                className="btn-secondary"
                onClick={handleAddWatched}
                disabled={waBusy}
                type="button"
                style={{ marginLeft: "auto" }}
              >
                <Plus size={13} />
                <span>{waBusy ? "验证中..." : "验证并添加"}</span>
              </button>
            </div>
          </section>

          <section className="setting-section">
            <div className="section-label">网络代理与快讯源（本地 TUN 留空即可）</div>
            <label className="field-label">自定义代理地址（可选，支持 http:// 或 socks5://）</label>
            <input
              type="text"
              className="text-input"
              placeholder="留空则直连 / 自动走本地 TUN"
              value={proxyUrl}
              onChange={(e) => setProxyUrl(e.target.value)}
            />
            <label className="field-label">金十快讯 Telegram 公开频道</label>
            <input
              type="text"
              className="text-input"
              placeholder="jin10data"
              value={telegramChannel}
              onChange={(e) => setTelegramChannel(e.target.value)}
            />
          </section>

          {error && <div className="banner-error">{error}</div>}
          {message && <div className="banner-info">{message}</div>}
        </div>

        <div className="modal-footer">
          {settings.hasCredentials ? (
            <button
              className="btn-danger"
              onClick={handleDisconnect}
              disabled={saving}
              type="button"
            >
              <Unlink size={13} />
              <span>断开主账户</span>
            </button>
          ) : (
            <div />
          )}

          <div className="footer-right">
            <button className="btn-secondary" onClick={handleLater} type="button">
              {settings.hasCredentials ? "关闭" : "稍后连接"}
            </button>
            <button
              className="btn-primary"
              onClick={handleSave}
              disabled={saving}
              type="button"
            >
              {saving ? "验证中..." : "验证并保存"}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
