import React from "react";
import { BookOpen, ExternalLink, X } from "lucide-react";
import { api } from "../api";

interface Props {
  onClose: () => void;
}

export const GuideModal: React.FC<Props> = ({ onClose }) => {
  return (
    <div className="modal-backdrop">
      <div className="modal-card">
        <div className="modal-header">
          <div className="modal-title">
            <BookOpen size={15} />
            <span>Gate API 只读配置与使用指南</span>
          </div>
          <button className="icon-btn" onClick={onClose} title="关闭">
            <X size={15} />
          </button>
        </div>

        <div className="modal-body">
          <section className="setting-section">
            <div className="section-label">1. 在 Gate 官网创建 API v4 只读密钥</div>
            <ol className="guide-list">
              <li>登录 Gate 网页版，点击右上角头像 → 进入「API 管理」→ 点击「创建 API Key」。</li>
              <li>账户类型选择「交易账户」，使用 API v4，备注可填写「桌面行情只读」。</li>
              <li>权限仅勾选要查看的只读项：「永续合约 → 只读」、以及（如有）CFD / 股票「只读」，切勿勾选交易、转账或提现权限。</li>
              <li>建议绑定你当前电脑的公网出口 IP 白名单以进一步提升安全性。</li>
              <li>完成安全验证后，分别复制 Key 和 Secret 粘贴回本软件「设置」页，或保存为两行 TXT（<code>Key=...</code> 和 <code>Secret=...</code>）点击「从文件读取」。</li>
            </ol>
            <button
              className="btn-secondary"
              type="button"
              onClick={() => api.openExternalUrl("https://www.gate.com/myaccount/api_key_manage")}
            >
              <ExternalLink size={12} />
              <span>打开 Gate API 管理页</span>
            </button>
          </section>

          <section className="setting-section">
            <div className="section-label">2. 窗口模式与快捷操作</div>
            <ul className="guide-list">
              <li><strong>层级切换</strong>：普通 → 置顶（浮于最上层）→ 桌面（沉底贴在壁纸层）。</li>
              <li><strong>视图模式</strong>：全量 → 精简 → 极简（仅保留实时价格与涨跌幅，自动滚动轮换全部自选与大宗行情）。</li>
              <li><strong>锁定鼠标穿透</strong>：锁定后点击会直接穿透小组件操作后方窗口，按全局快捷键或右键系统托盘图标即可解锁。</li>
              <li><strong>网络与 TUN</strong>：如本机开启了 TUN 模式，代理地址留空即可直连；若使用普通代理端口，可在设置中填写 <code>http://</code> 或 <code>socks5://</code> 地址。</li>
            </ul>
          </section>

          <section className="setting-section">
            <div className="section-label">3. 键盘快捷键速查</div>
            <div className="shortcut-grid">
              <div><kbd>Cmd/Ctrl+Shift+G</kbd><span>全局显示 / 隐藏小组件</span></div>
              <div><kbd>Cmd/Ctrl+Shift+L</kbd><span>全局锁定 / 解锁鼠标穿透</span></div>
              <div><kbd>Cmd/Ctrl+Shift+M</kbd><span>全局切换全量 / 精简 / 极简</span></div>
              <div><kbd>1</kbd> / <kbd>2</kbd> / <kbd>3</kbd><span>直切全量 / 精简 / 极简模式</span></div>
              <div><kbd>M</kbd> / <kbd>T</kbd> / <kbd>L</kbd><span>循环视图 / 切换层级 / 锁定</span></div>
              <div><kbd>/</kbd> 或 <kbd>A</kbd><span>打开 Gate 全市场自选搜索</span></div>
              <div><kbd>R</kbd><span>立即刷新全部行情、持仓与快讯</span></div>
              <div><kbd>[</kbd> / <kbd>]</kbd><span>快速降低 / 提高背景透明度</span></div>
              <div><kbd>,</kbd> / <kbd>B</kbd> / <kbd>?</kbd><span>设置 / 提醒风控 / 使用指南</span></div>
              <div><kbd>Esc</kbd><span>关闭当前弹窗或搜索抽屉</span></div>
            </div>
          </section>
        </div>

        <div className="modal-footer">
          <div />
          <button className="btn-primary" onClick={onClose} type="button">
            我知道了
          </button>
        </div>
      </div>
    </div>
  );
};
