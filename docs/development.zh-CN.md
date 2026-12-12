# 开发文档

[产品 README](../README.zh-CN.md) · [English](development.md)

本文档说明 AgentBeacon 的架构、本地开发、测试、打包和贡献流程。

## 架构

```text
agent hooks / CLI
        │ HTTP
        ▼
  agent-beacon 服务
  ├─ 会话注册与状态聚合
  ├─ 语义灯效映射
  ├─ 设备发现 + 每设备 actor
  ├─ HTTP API + SSE
  └─ 内嵌 Web 控制台（127.0.0.1:6980）
        │
        ├─ USB 状态灯（MLight / YH50）
        └─ SSE ──▶ React Web 控制台 / Tauri 桌面应用
```

### 目录结构

```text
crates/
  agent-beacon-core/     # 领域模型、配置、会话、灯效
  agent-beacon-lights/   # 设备发现、协议、传输、actor
  agent-beacon/          # axum API、SSE、内嵌资源、CLI、worker
web/                     # React + Vite + Tailwind + Zustand 控制台
desktop/src-tauri/       # Tauri 桌面壳（splash、托盘、服务托管）
docs/                    # 协议、接入文档、硬件验收清单
scripts/                 # 平台打包与版本辅助脚本
.github/workflows/       # CI 与 tag 驱动的 Release
```

### 数据流

1. Agent hook 或 CLI 向 `POST /api/v1/events` 上报事件。
2. 服务更新会话注册表并计算聚合状态。
3. 配置映射将聚合状态转换成语义灯效。
4. 每个设备 actor 将灯效展开为协议命令并写入设备。
5. Web 控制台通过 SSE 接收快照并渲染当前状态。

## 环境准备

- Rust 1.85+ 与 Cargo
- Node.js 22+ 与 pnpm 10+
- 平台依赖：
  - **Linux**：`libwebkit2gtk-4.1-dev`、`libayatana-appindicator3-dev`、`librsvg2-dev`、`libgtk-3-dev`、`libxdo-dev`、`patchelf`、`libudev-dev`、`libusb-1.0-0-dev`、`file`
  - **macOS**：Xcode Command Line Tools；macOS 10.14+ 无需安装 CH340 驱动
  - **Windows**：WebView2；YH50 串口回退需要 WCH CH340 驱动

## 本地开发

```bash
pnpm --dir web install

# 终端 1：服务监听 127.0.0.1:6980
pnpm dev:serve

# 终端 2：Vite 开发服务器 127.0.0.1:6973
pnpm dev:web
```

Vite 会把 `/api` 代理到服务端。打开 `http://127.0.0.1:6973`。

桌面壳开发：

```bash
pnpm tauri:dev
```

## 构建

```bash
pnpm build:web                 # 构建 Web 资源
cargo build -p agent-beacon    # 将 web/dist 编译进服务
cargo run -p agent-beacon      # 启动服务
```

服务会在 `http://127.0.0.1:6980` 提供内嵌控制台。

桌面应用：

```bash
pnpm tauri:build
```

或使用平台打包脚本：

```bash
pnpm package:linux   # deb + AppImage
pnpm package:mac     # macOS dmg（仅 macOS）
pnpm package:win     # NSIS/MSI + 便携 zip（仅 Windows Git Bash）
```

## 测试

```bash
cargo test --workspace
pnpm --dir web test
```

常用手工检查：

- `cargo run -p agent-beacon` 能启动服务。
- `agent-beacon status` 和 `agent-beacon devices` 输出英文诊断信息。
- `agent-beacon integrate list` 查看受管集成状态。

## 配置与 API

所有数据都放在以 Bundle ID `net.quadhub.agent-beacon` 命名的应用数据目录里：

- Linux：`~/.local/share/net.quadhub.agent-beacon/`
- macOS：`~/Library/Application Support/net.quadhub.agent-beacon/`
- Windows：`%APPDATA%\net.quadhub.agent-beacon\`

服务独占写入的 `config.json`、桌面壳的 `desktop-prefs.json` 与 `agent-beacon.log` 都在这个目录，CLI、服务与桌面应用共用同一份数据根。旧版本写在 `~/.config/agent-beacon/` 的配置会在首次启动时复制过来。

默认监听 `127.0.0.1:6980`。可通过控制台或 `PUT /api/v1/config` 修改配置。

### HTTP API

| 方法 | 路径 | 用途 |
| --- | --- | --- |
| `GET` | `/api/v1/health` | 服务健康检查 |
| `GET` | `/api/v1/state` | 完整状态快照；带 `If-None-Match: "<revision>"` 且内容未变时返回 **304**（控制台每秒这样轮询） |
| `GET` | `/api/v1/stream` | SSE 快照与更新（脚本/调试用；控制台已改为轮询，避免占用浏览器连接槽位） |
| `GET` | `/api/v1/agents` | Agent 列表 |
| `GET` | `/api/v1/devices` | 设备列表 |
| `POST` | `/api/v1/devices/scan` | 触发设备发现 |
| `POST` | `/api/v1/events` | 上报 agent 事件 |
| `GET/DELETE` | `/api/v1/hooks` | 读取或清空最近的 hook/状态迁移诊断日志 |
| `DELETE` | `/api/v1/sessions` | 清空会话 |
| `GET` | `/api/v1/sessions?limit=N` | 内存中最近的会话记录（含已过期，不落盘） |
| `POST` | `/api/v1/control` | 应用手动灯效 |
| `POST` | `/api/v1/control/auto` | 恢复自动控制 |
| `GET/PUT` | `/api/v1/config` | 读取或更新配置 |
| `GET` | `/api/v1/integrations` | Agent 集成：检测到、已安装、待安装 |
| `POST` | `/api/v1/integrations/settings` | 只更新 `auto_install` / `onboarded` |
| `POST` | `/api/v1/integrations/install-all` | 安装所有检测到但尚未接入的 agent |
| `POST` | `/api/v1/integrations/{target}/{install\|upgrade\|uninstall}` | 操作单个集成 |

### CLI

```bash
agent-beacon serve
agent-beacon report --agent pi --state working --session default
agent-beacon status
agent-beacon devices
agent-beacon hooks --limit 100
agent-beacon integrate list
agent-beacon integrate install pi
agent-beacon integrate install claude-code
agent-beacon integrate upgrade
agent-beacon integrate uninstall pi
```

CLI help 与诊断输出使用英文。

### 集成安装方式

`agent-beacon integrate install` 由 `Target::kind()` 与各 target 的 hook 形态分发到以下写入方式：

| 类型 | 目标 | 写入内容 |
| --- | --- | --- |
| 文件插件 | `pi`、`opencode` | 带 `@agent-beacon-integration` / `@agent-beacon-version` 标记的 `.js` 插件 |
| Cordis patch | `dsh` | JS hook + `~/.dsh/cordis.patch.yml` 里的 `BEGIN/END` 块 |
| 插件目录 | `hermes` | `~/.hermes/plugins/agent-beacon/` 下的 `plugin.yaml` + python 模块，带 `# @agent-beacon-integration` / `# @agent-beacon-version` 标记 |
| JSON hooks（嵌套） | `claude-code`、`qoder`、`codebuddy`、`workbuddy`、`github-copilot`、`gemini`、`qwen`、`iflow` | 追加到 `settings.json` 的 `hooks`，命令尾部带 `# agent-beacon-hook:<target>:<version>` 标记；`github-copilot` 结构相同但事件名是 camelCase |
| JSON hooks（命名块） | `antigravity` | `~/.gemini/config/hooks.json` 里的受管 `agent-beacon` 块；工具事件用 `{ matcher, hooks }`，其余事件直接把 handler 放进事件数组 |
| JSON hooks（独立文件） | `grok` | 受管的 `~/.grok/hooks/agent-beacon.json`，内含 Claude 式 `hooks` 对象 |
| JSON hooks（process） | `zcode` | `~/.zcode/cli/config.json` 里的 `{ type: "process", command, enabled, timeoutMs }` 条目；命令不走 shell，标记放在 `--marker agent-beacon-hook:<target>:<version>` |
| Codex notify | `codex` | `config.toml` 里被 `# >>> agent-beacon-hook:codex` 注释包裹的 `notify` 数组 |

控制台同样可以安装（`POST /api/v1/integrations/...`）。`config.integrations.auto_install`（默认开启）让服务在启动时自动安装新检测到的 agent；`config.integrations.onboarded` 记录首次启动提示是否已处理。

JSON hooks 与 Codex 安装器采用合并写入：用户已有的 hook 与其它配置键保持不变，卸载时只删除带标记的条目。`integrate install` 不带目标时，会安装所有配置目录存在的目标。

所有 hook 都调用 `agent-beacon hook`：它读取 agent 载荷（JSON hooks 走 stdin，Codex notify 走最后一个参数），提取会话 ID、事件名与工具名，在 `--state auto` 时推导状态，然后上报到 `/api/v1/events`。它同时识别 Claude 式 `session_id` / `tool_name` 与 Antigravity 式 `conversationId` / `toolCall.name`，并且始终返回 0，服务不在时不会阻塞 agent。

### 设备发现与保留策略

发现逻辑跑在独立 worker 里（`crates/agent-beacon/src/worker.rs`），与每台设备的 actor 解耦：每 2 s 枚举串口，每 5 s 读一遍 BlueZ 已知设备（不触发发现，不会打断 LE 连接），每 15 s 扫一次 BLE 广播——只有确实有 BLE 设备连着时才跳过扫描。新识别到的设备会立刻尝试连接。

可见性只有一条规则：**连上过才显示**，离线满 3 分钟（`OFFLINE_RETENTION_MS`）再从列表移除。

- 有线设备：端口一被枚举就显示（插着但打不开也会看到错误）。
- 蓝牙候选（BlueZ 记录、配置里的 `ble:` / `spp:` 链路、广播）**不会预先登记**：actor 在后台连接，第一次连上的瞬间设备才出现，所以陈旧的配对记录永远不会占着一个“未连接”的位置。
- actor 一直后台重试（退避封顶：有线 30 s、蓝牙 60 s），灯一回来就连上并重新出现，不用等发现周期。如果广播扫到某个一直连不上的地址，会额外踢一次重连（最多每 20 s 一次）。

配置与运行时设备分开：`devices[]` 绑定与 `routing.manual` 让配置过的灯即使不在场也留在设置页。`ble:` / `spp:` 绑定在没有 label/亮度/蜂鸣覆盖、没有分配 Agent、设备也不在线时，会在启动 90 s 后（之后每 30 s）自动清理，避免陈旧配对记录越积越多。

### 排查灯效变化

服务在内存中保留最近 2000 条 hook 事件与状态迁移记录。每条记录包含收到的状态、agent 的原始事件名（`PreToolUse`、`tool_call` 等）、原始请求体、是否被接受，以及变化前后的聚合状态与灯效；TTL 过期、手动覆盖、配置修改和无法解析的上报也会记录。

```bash
agent-beacon hooks --limit 100
agent-beacon hooks --limit 100 --json
curl -s 'http://127.0.0.1:6980/api/v1/hooks?limit=100'
curl -X DELETE http://127.0.0.1:6980/api/v1/hooks   # 不重启服务即可清空
```

如果运行中灯先短暂变绿再变黄，查看两条 `working` 记录之间是否夹着一条 `idle`。记录里的 `agent/session`、来源 `message` 和毫秒时间戳可以定位是哪个 hook 发出的。记录同时以 `info` 级别写入服务日志，关键字为 `hook journal`。

### 桌面窗口卡死（Linux）

症状是：托盘菜单还能点，「启动服务 / 停止服务」也有效，浏览器打开 `127.0.0.1:6980` 照样有数据，但窗口内容不再刷新、点什么都没反应。这时候卡住的是 WebKitGTK 的 Web 进程，不是服务和 Rust 侧——GTK 主循环、`agent-beacon` 子进程、Web 进程三者是分开的，只有渲染/网络进程僵死时表现就是这个样子。

- 托盘「重新加载控制台」会把当前窗口**销毁重建**（也就是换一个全新的 Web 进程），页面会真正重新加载；「打开控制台」在窗口是隐藏状态时同样走这条路径，所以关掉窗口再打开一定能恢复，不会再把那一帧旧画面端出来。
- 想定位是不是渲染层的问题，可以先用环境变量启动客户端排除：`WEBKIT_DISABLE_DMABUF_RENDERER=1 AgentBeaconApp`，仍卡再试 `WEBKIT_DISABLE_COMPOSITING_MODE=1 AgentBeaconApp`（WebKitGTK 2.42+ 的 DMA-BUF 渲染在部分 GPU 驱动上会整窗卡住；两者都会退回软件合成，和内部控制台实测用的那条路径一致）。
- 控制台自己的范围也做了兜底：`/api/v1/state` 单次请求 5 秒超时，网络进程卡住时不会再让轮询循环悬在一个永不 settle 的 `fetch` 上；轮询只保留**一条链**，切前后台不会再多起一条并行请求（也不会多一遍整页复渲染）；全屏 `backdrop-filter` 也从弹窗遮罩上去掉了（软件光栅化下每帧要重画整页）。
- 「启动服务 / 停止服务」不再在 GTK 主线程里等子进程退出（最多 3 秒），点菜单不会再把窗口冻一下。

### 状态模型

- Agent 状态：`idle`、`working`、`waiting`、`error`
- 会话键：`(agent, session)`；省略 `session` 时为 `{agent}:default`
- 默认 TTL：3600 秒（1 小时；长时间 bash/构建期间没有 hook 也不会让灯提前熄灭）；事件可用 `ttl_secs`（30–86400）覆盖
- 聚合优先级：`error > waiting > working > idle`；无会话为 `none`
- 默认映射：`none → off`、`idle → calm`、`working → busy`、`waiting → attention`、`error → alert`

## 硬件协议

- [MLight 串口协议](MLight-serial-protocol.md)
- [MLight 蓝牙协议（1005 / 1007）](MLight-ble-protocol.md)
- [YH50-RGY-J 串口协议](YH50-RGY-J-serial-protocol.md)
- [AgentCore-Light 协议（USB / 蓝牙 SPP / BLE）](AgentCore-Light-serial-protocol.md)
- [PromLight 协议（BLE HID）](PromLight-ble-hid-protocol.md)
- [AgentPulse 协议（USB 串口 / BLE）](AgentPulse-serial-protocol.md)

设备发现优先使用 USB 序列号而不是端口名，因此重插后绑定仍可保留。设置页支持按设备覆盖型号。

## Agent 集成

集成资源位于 `crates/agent-beacon/assets/integrations/`。服务支持 Pi、OpenCode、DeepSeek Harness 插件的安装、升级与旧文件迁移。各 agent 的接入方式见[集成文档](integrations/)。

## CI 与发布

CI 在推送到 `main` 和 PR 时运行：

- Rust workspace 测试
- Web 测试与生产构建
- Ubuntu / macOS / Windows 桌面编译检查

Release 工作流由 `v*` tag 触发，构建：

- Linux：`deb` 与 `AppImage`
- macOS：arm64 / x86_64 `dmg`
- Windows：NSIS、en-US/zh-CN MSI、便携 zip

手动 `workflow_dispatch` 只构建并上传 artifacts，不创建 GitHub Release。

### 发布流程

1. 更新 `Cargo.toml`、`package.json`、`web/package.json`、`desktop/src-tauri/tauri.conf.json` 中的版本号。
2. 在 `CHANGELOG.md` 和 `CHANGELOG.zh-CN.md` 添加发布条目。
3. 提交发布改动。
4. 创建并推送 annotated tag：

   ```bash
   git tag -a v0.3.1 -m "AgentBeacon v0.3.1"
   git push origin v0.3.1
   ```

Release 工作流会校验 tag 与清单版本一致，提取中英文 changelog 内容，然后发布 GitHub Release。macOS 签名/公证使用仓库 secrets（`MAC_CERT_P12_BASE64`、`MAC_CERT_PASSWORD`、`MAC_SIGN_IDENTITY`、`MAC_NOTARY_API_KEY_ID`、`MAC_NOTARY_API_ISSUER_ID`、`MAC_NOTARY_API_KEY_P8_BASE64`）。Windows MSI 即使在预发布版本也会使用数字 ProductVersion。

Linux `.deb` 的预发布版本号会被改写成带 `~` 的形式（`0.2.0~rc.9`）。Tauri 的 bundler 会把 semver 原样写进控制文件，而 Debian 会把 `0.2.0-rc.9` 里的 `-rc.9` 当成软件包修订号 —— 这样它排在正式版 `0.2.0` **之后**，`apt` 永远不会把 rc 升级成正式版。`scripts/package-linux-app.sh` 在打包后重新打标签；AppImage 保持原样的 semver。

## 贡献

1. Fork 仓库并创建聚焦的分支。
2. 保持改动范围清晰，补充或更新测试。
3. 运行 `cargo test --workspace` 和 `pnpm --dir web test`。
4. 提交信息尽量使用清晰的 Conventional Commit 风格。
5. 提交 PR，说明行为变化和验证方式。

提交前请确认日志与 CLI 输出保持英文，并检查 UI 的中英文和浅色/深色主题。

## 许可证

Apache License 2.0，详见 [LICENSE](../LICENSE)。
