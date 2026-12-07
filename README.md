<div align="center">
  <img src="src-tauri/icons/icon.png" alt="YIERBUBU 陪伴版" width="88" height="88" />
  <h1>YIERBUBU · 陪伴版</h1>
  <p>
    <strong>会陪你上班的桌面敲键盘宠物</strong><br />
    <sub>Rust + Tauri v2 + TypeScript Canvas 2D · 头顶气泡提醒 · 打字统计 · 局域网同事聊天 · 双角色交接换班</sub>
  </p>

  <p>
    <img src="https://img.shields.io/badge/Version-v0.2.0-f28ba6?style=flat-square" alt="Version v0.2.0" />
    <img src="https://img.shields.io/badge/Tauri-v2%20%2B%20Rust-c98660?style=flat-square&logo=tauri&logoColor=fff" alt="Tauri v2 + Rust" />
    <img src="https://img.shields.io/badge/Frontend-TypeScript%20%2B%20Canvas%202D-583a2e?style=flat-square&logo=typescript&logoColor=fff" alt="TypeScript + Canvas 2D" />
    <img src="https://img.shields.io/badge/Platform-Windows%2010%2F11%20%7C%20macOS-818cf8?style=flat-square" alt="Platform Windows & macOS" />
    <a href="./LICENSE"><img src="https://img.shields.io/badge/License-MIT-22c55e?style=flat-square" alt="MIT License" /></a>
  </p>

  <p>
    <a href="#whats-new"><strong>🆕 本版新增</strong></a> &nbsp;·&nbsp;
    <a href="#chat"><strong>💬 同事聊天</strong></a> &nbsp;·&nbsp;
    <a href="#features"><strong>✨ 原有玩法</strong></a> &nbsp;·&nbsp;
    <a href="#settings"><strong>⚙️ 设置与托盘</strong></a> &nbsp;·&nbsp;
    <a href="#quickstart"><strong>🛠️ 构建与安装</strong></a>
  </p>
</div>

> [!IMPORTANT]
> 本项目基于 **[RedIce007/YIERBUBU](https://github.com/RedIce007/YIERBUBU)**（MIT License, Copyright © 2026 RedIce007）改造而来。
> 角色美术、动画系统与原有交互均由原作者完成，本版只在其之上叠加了**陪伴提醒、打字统计与局域网聊天**。
> 原作者版权声明与 `LICENSE` 完整保留，未做任何移除。

<br />

<a id="whats-new"></a>

## 🆕 本版新增了什么

| 新增能力 | 说明 | 代码位置 |
| --- | --- | --- |
| 💬 **头顶气泡** | 所有提醒只走桌宠头顶气泡，**不弹系统通知、不抢焦点**，气泡会轻微压住耳朵，像贴着脑袋说话 | `src/bubble.ts` |
| ⏰ **工作节奏提醒** | 久坐、喝水、番茄钟、整点报时，间隔可调，久坐与休息时桌宠会**顺势伸个懒腰** | `src/reminders.ts` |
| ⌨️ **打字统计** | 复用原版全局键盘钩子，统计今日按键数、活跃时长、最忙时段与近 7 天，**只存本机、不联网** | `src/stats.ts` |
| 🎭 **自定义台词** | 每行一句、最多 50 句，右键「逗一逗」随机说一句，可替换成你自己的口头禅 | `settings.html` |
| 📊 **今日战报** | 右键「今日战报」，气泡播报「今天敲了 3200 下，活跃 4 小时，最忙 10 点」 | `src/main.ts` |
| 💬 **局域网同事聊天** | 同网段 UDP 广播自动发现同事，零服务器零配置；别人发消息时桌宠头顶直接冒气泡「小李：中午吃什么？」 | `src-tauri/src/lan_chat.rs`、`chat.html`、`src/chat.ts` |
| 💾 **配置持久化** | 新设置全部并入 `desktop.json` 的 `Extras` 结构，**覆盖升级不丢** | `src-tauri/src/desktop.rs` |

<a id="chat"></a>

### 💬 局域网同事聊天是怎么工作的

- 走 **UDP 广播**（默认端口 `45789`），同一网段的机器会自动互相发现，不需要服务器、不需要账号、**消息不出内网**。
- 有同事在线就列在聊天窗口顶部（带绿点），可**群发**，也可在底部下拉里选**单独发给某个人**。
- 身份默认取「机器名 + Windows 用户名」哈希，重启后同事还认得你；也可在设置里改成自定义昵称。
- 每条消息上限 500 字，**不落盘、不留历史**，窗口关掉即清空。
- ⚠️ 局限：跨 VLAN、在家办公、手机热点下广播收不到，这类场景需要换云后端，目前没做。

<br />

<a id="features"></a>

## ✨ 原有玩法（来自上游，全部保留）

<table>
  <tr>
    <td align="center" width="50%" valign="top">
      <img src="docs/demos/hero-yier-typing.webp" alt="一二实时敲键、粉光透视按键投影、连击爆汗与揉头互动演示" width="100%" />
      <br />
      <strong>🐼 一二 · 实时敲键 × 粉光投影 × 爆汗 &amp; 揉头</strong>
      <br />
      <sub>全局键鼠实时同步 · 连续速打 3 秒触发努力爆汗 · 左键按头软弹揉头</sub>
    </td>
    <td align="center" width="50%" valign="top">
      <img src="docs/demos/hero-character-switch.webp" alt="一二与布布双角色 4.7 秒专属交接换班动画演示" width="100%" />
      <br />
      <strong>🔄 一二 ↔ 布布 · 4.7s 专属交接换班动画</strong>
      <br />
      <sub>跳下转椅跑动击掌交接 · 一二粉白键帽粉光 / 布布经典灰键帽白光</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%" valign="top">
      <img src="docs/demos/demo-entrance-exit.webp" alt="开机出场与托盘退出下班动画演示" width="100%" />
      <br />
      <strong>✨ 开机「粗现」出场 × 🚪 托盘「蹬桌下班」退场</strong>
      <br />
      <sub>启动时从键盘后探头出现就座 · 退出时皱眉一脚蹬飞键盘，手写「下班」离场</sub>
    </td>
    <td align="center" width="50%" valign="top">
      <img src="docs/demos/demo-idle-fishing-phone.webp" alt="长待机自动轮换：转椅摸鱼与偷偷玩手机演示" width="100%" />
      <br />
      <strong>🐟 长待机轮换：转椅摸鱼 × 📱 偷偷玩手机</strong>
      <br />
      <sub>无操作满 2 分钟自动轮换：滑离工位翘脚拍大鱼，或左右放风偷偷低头刷手机</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%" valign="top">
      <img src="docs/demos/demo-idle-drinks.webp" alt="短待机随机小憩：喝热茶与吸珍珠奶茶演示" width="100%" />
      <br />
      <strong>☕ 短待机小憩：喝热茶 × 🧋 吸珍珠奶茶</strong>
      <br />
      <sub>闲置 25–45 秒随机触发：端起热茶吹气啜饮，或举起珍珠奶茶猛吸「滋~」</sub>
    </td>
    <td align="center" width="50%" valign="top">
      <img src="docs/demos/demo-sleep-settings.webp" alt="深夜趴桌打瞌睡惊醒以及独立设置窗与系统托盘预览" width="100%" />
      <br />
      <strong>💤 深夜趴睡惊醒 × ⚙️ 独立设置窗 &amp; 托盘控制</strong>
      <br />
      <sub>深夜或久坐不动自动趴桌飘 Zzz，键鼠一动立即惊醒回工位</sub>
    </td>
  </tr>
</table>

- **⌨️ 全局键鼠同步 + 视线追踪 + 疾速爆汗**：焦点在其他应用时，桌宠依然实时跟敲按键、滑动鼠标并随键位方向转动视线；连续快速敲击超过 3 秒会冒汗。
- **✨ 3D 透视按键投影（默认关闭）**：按键沿原透视向上放大并伴随立体光柱淡出，一二为粉光、布布为白光。
- **🫶 治愈揉头、捏脸 & 自由拖拽**：拖头顶软弹揉头，拖脸颊触发捏脸互动，拖身体或键盘自由摆放，轻点键帽直接敲键。
- **🐟 9 种生态待机彩蛋 + 仪式感出入场**：喝热茶、喝珍珠奶茶、伸懒腰、吹口哨、补妆、抠鼻屎、转椅摸鱼、放风玩手机、深夜趴睡。
- **🪶 轻量原生体验**：透明无边框、不占任务栏、多屏位置记忆、防越界缩放，尊重系统 `prefers-reduced-motion`。

---

<a id="settings"></a>

## ⚙️ 设置与系统托盘

<table>
  <tr>
    <td width="50%" valign="top">
      <strong>🎛️ 原有设置项</strong>
      <ul>
        <li><strong>角色切换</strong>：「一二」与「布布」实时交接切换</li>
        <li><strong>无级缩放</strong>：<code>25%</code> – <code>150%</code>，自动夹紧防止越出屏幕</li>
        <li><strong>始终置顶</strong> / <strong>按键投影</strong>（默认关闭）/ <strong>键鼠方向</strong>（正向或转向桌宠）</li>
        <li><strong>在全屏应用上方显示</strong>（仅 macOS，默认关闭）</li>
      </ul>
      <strong>🆕「陪伴」区块（本版新增）</strong>
      <ul>
        <li><strong>桌宠怎么称呼你</strong>：气泡里的称呼，留空则用默认</li>
        <li><strong>久坐提醒</strong>：默认 <code>50</code> 分钟，填 <code>0</code> 关闭</li>
        <li><strong>喝水提醒</strong>：默认 <code>60</code> 分钟，填 <code>0</code> 关闭</li>
        <li><strong>番茄钟</strong>：默认关闭，可设专注 <code>25</code> / 休息 <code>5</code> 分钟</li>
        <li><strong>整点报时</strong>：默认关闭</li>
        <li><strong>打字统计</strong>：默认开启，关掉即停止记录</li>
        <li><strong>逗一逗时说的话</strong>：每行一句，最多 50 句</li>
      </ul>
    </td>
    <td width="50%" valign="top">
      <strong>🖱️ 右键桌宠菜单</strong>
      <ul>
        <li><strong>💬 同事聊天</strong>：打开局域网聊天窗口（本版新增）</li>
        <li><strong>💬 逗一逗</strong>：随机说一句你设定的台词（本版新增）</li>
        <li><strong>📊 今日战报</strong>：气泡播报今日打字数据（本版新增）</li>
        <li><strong>设置…</strong>：唤起独立设置窗口</li>
        <li><strong>隐藏桌宠 / 暂停键鼠响应 / 鼠标穿透 / 重置位置 / 退出</strong></li>
      </ul>
      <strong>📌 系统托盘 / 菜单栏</strong>
      <ul>
        <li>设置、显示/隐藏、暂停/恢复、开/关穿透、重置位置、退出</li>
      </ul>
    </td>
  </tr>
</table>

> [!NOTE]
> **隐私**：其他窗口获得焦点时，所有键鼠输入仍由前台应用正常接收，桌宠只在本机内存中使用动作事件驱动动画，**不记录也不上传输入内容**。
> 打字统计只写入本机 `localStorage`；同事聊天的消息不落盘、关闭窗口即消失。
> 配置保存在 `%APPDATA%\local.yierbubu.app\desktop.json`（macOS 为 `~/Library/Application Support/local.yierbubu.desktop/desktop.json`）。

---

<a id="quickstart"></a>

## 🛠️ 构建与安装

前置环境：**Node.js 18+**、**Rust (`cargo`)**；Windows 打包还需要 **MSVC 生成工具**（VS Build Tools 的「使用 C++ 的桌面开发」工作负载）。

```bash
# 安装依赖
npm install

# 桌面开发模式（改完立刻看效果，Tauri v2，占用 1420 端口）
npm run tauri:dev

# 只在浏览器里预览界面（不需要 Rust）
npm run dev

# 只校验 TypeScript 与 Vite 产物
npm run build
```

### 方式一：GitHub Actions 云端出包（推荐，本机无需任何编译环境）

仓库自带 `.github/workflows/release.yml`，在 `windows-latest` 上编译：

1. 把本仓库推到你的 GitHub（公开或私有都可以）。
2. 进入 **Actions** → 左侧 **Release Windows Installer** → **Run workflow**。
3. 跑完在 **Artifacts** 下下载 `yierbubu-windows-x64-nsis`，解压得到 `YIERBUBU_0.2.0_x64-setup.exe`。

### 方式二：本机编译

```bash
npm run tauri:build
```

产物路径：

```text
src-tauri/target/release/bundle/nsis/YIERBUBU_<版本>_x64-setup.exe      # Windows
src-tauri/target/release/bundle/macos/YIERBUBU.app                     # macOS
src-tauri/target/release/bundle/dmg/YIERBUBU_<版本>_<架构>.dmg          # macOS
```

### 覆盖安装与升级

- 安装包会装到独立目录、自动创建快捷方式，并在「已安装的应用」中注册卸载项。
- 直接运行新版安装程序即可 **覆盖升级，`desktop.json` 中的设置与你的台词全部保留**。
- 本版**刻意沿用** `productName: YIERBUBU` 与 `identifier: local.yierbubu.app`，所以能平滑覆盖上游原版，不会出现两份共存。

### macOS 首次授权

首次开启全局键鼠同步时，从菜单栏或右键桌宠进「设置…」→「全局键鼠同步」→「请求授权」，再到 **系统设置 → 隐私与安全性 → 输入监控** 中允许 `YIERBUBU`。本地构建为 ad-hoc 临时签名，重新构建后授权会失效，可执行 `tccutil reset ListenEvent local.yierbubu.desktop` 后重新授权。

---

## 📄 开源协议与致谢

本项目沿用 **[MIT License](./LICENSE)**，允许修改、改名、商用与闭源分发，需保留原作者版权声明。

- 上游项目：[RedIce007/YIERBUBU](https://github.com/RedIce007/YIERBUBU) — 角色美术、动画引擎、键鼠同步与全部原有交互
- 本版改造：陪伴提醒、打字统计、自定义台词、局域网同事聊天
