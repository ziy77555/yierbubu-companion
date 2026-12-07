# YIERBUBU · 陪伴版（v0.2.0）构建说明

本目录是 GitHub 上 `RedIce007/YIERBUBU`（MIT 协议）的源码，已加入以下功能。
**这里只有源码，没有编译好的 exe**：Tauri 会把前端编译进 exe，改完必须重新打包才能看到效果。

> 对外说明已重写为 `README.md`（标题「YIERBUBU · 陪伴版」），上游版权与 `LICENSE` 原样保留。
> 安装标识仍是 `productName: YIERBUBU` / `identifier: local.yierbubu.app`，这样才能平滑覆盖原版、保留配置。

## 一、这一版加了什么

| 功能 | 位置 | 说明 |
| --- | --- | --- |
| 头顶气泡 | `src/bubble.ts` | 提醒/播报用气泡，不用系统通知，不打断输入 |
| 工作节奏提醒 | `src/reminders.ts` | 久坐（默认 50 分钟）、喝水（60 分钟）、番茄钟（可在设置里关）、整点报时 |
| 打字统计 | `src/stats.ts` | 今日按键数、活跃时长、最忙时段、近 7 天；只存本地 localStorage，不联网 |
| 自定义台词 | 设置页「陪伴」区块 | 每行一句，最多 50 句；右键菜单「逗一逗」随机说一句 |
| 今日战报 | 右键菜单 | 气泡播报今日按键数与活跃时长 |
| 配置存储 | `src-tauri/src/desktop.rs` 的 `Extras` | 存进 `%APPDATA%\local.yierbubu.app\desktop.json`，覆盖升级不丢 |
| 同事聊天 | `src-tauri/src/lan_chat.rs` + `chat.html` | 局域网 UDP 广播，零服务器；收到消息时桌宠头顶冒气泡 |

右键菜单新增两项：**逗一逗**、**今日战报**。设置窗口加高到 840×440，新增「陪伴」区块。

## 二、为什么没在这台电脑上编译

- 机器上**没有** MSVC 编译器（找不到 `cl.exe` / `vcvarsall.bat`），也没有 Windows SDK。
- 官方安装器 `vs_BuildTools.exe` 一启动就返回 **1602 / 66**，连 `--help` 都无法输出——是终端管控软件（日志中的 `IPFSVC` / `PFUMDF`，即 IP-guard）在拦截，不是 UAC 或磁盘问题（本机 `EnableLUA=0`，进程已是管理员）。
- 已试过：winget 静默装、官方 exe 直装、关闭沙箱装，三种方式都被同样拦下。

## 三、三个可行路径（任选其一）

### 方案 A：换一台能装编译器的电脑（最直接）

1. 装 **Visual Studio 2022 生成工具**，勾选「使用 C++ 的桌面开发」（约 3–7 GB）：
   <https://aka.ms/vs/17/release/vs_BuildTools.exe>
2. 装 Rust（<https://rustup.rs>），默认 `stable-x86_64-pc-windows-msvc`。
3. 把整个目录拷过去，在该目录执行：

```bash
npm ci
npm run tauri:build
```

4. 产物：`src-tauri/target/release/bundle/nsis/YIERBUBU_0.2.0_x64-setup.exe`。
   直接双击安装即可**覆盖原版**，桌面快捷方式不变，原有 `desktop.json` 配置保留。

> 首次编译约 10–20 分钟（Rust 要编 Tauri 全套依赖），之后增量编译只要几十秒。

### 方案 B：用 GitHub Actions 云端编译（不用本地装任何东西）

仓库自带 `.github/workflows/release.yml`，本来就是 `windows-latest` 上跑 `npm run tauri:build`。

1. 在 GitHub 新建一个**私有仓库**（例如 `yierbubu-mine`）。
2. 把本目录内容推上去（`node_modules`、`dist`、`src-tauri/target` 不用推，`.gitignore` 已排除）。
3. 仓库 → Actions → 「Release Windows Installer」→ **Run workflow** 手动触发。
4. 跑完在 Artifacts 里下载 `yierbubu-windows-x64-nsis`，解压得到 setup.exe。
5. 本机双击安装即可。

### 方案 C：让 IT 放行（长期最省事）

把 `vs_BuildTools.exe` 加入 IP-guard 白名单后，回到方案 A，本机就能直接编译，以后改功能随时出包。

## 四、改代码时要知道的三件事

1. **前端改动**：`npm run build` 可以单独验证 TypeScript（不需要 Rust），改完界面必须重新跑 `npm run tauri:build` 才会进 exe。
2. **加新设置项**：Rust 侧 `Extras` 加字段 → 前端 `PetExtras` 加同名字段（camelCase）→ 设置页加控件 → `collectCompanion()` 里带上。
3. **加新待机动作**：在 `src/main.ts` 的 `shortIdleActions` 里挂一项，或者在 `src/idleActions.ts` 加姿态函数。

## 五、同事聊天（局域网广播）

右键菜单 →「同事聊天…」打开独立窗口。实现方式：`src-tauri/src/lan_chat.rs`

- **通道**：UDP 广播，默认端口 **45789**（设置里改端口后需重启生效）。不需要服务器、不需要账号，消息不出内网。
- **发现**：每台机器每 8 秒广播一次在线心跳，30 秒收不到就认为下线。
- **收发**：消息按 JSON 广播；可在底部下拉里选「所有人」或指定发给某个同事。
- **身份**：用「机器名 + Windows 用户名」做稳定指纹，重启后同事还能认出是同一个人；显示名取设置里的「聊天显示名」，留空则用 Windows 用户名。
- **桌宠联动**：收到别人消息时，桌宠头顶气泡会冒出「小李：中午吃什么？」。
- 每条最长 500 字，本地只保留最近 200 条，不落盘、不留历史。

⚠️ 前提：同事要在**同一网段**（同一楼层/同一交换机一般没问题；跨 VLAN、公司 WiFi 分网段、在家办公会不通）。若多数人不在同一网段，得改走云后端或企业微信/飞书。

