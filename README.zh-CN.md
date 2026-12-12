<p align="center">
  <img src="web/public/logo.svg" width="88" alt="AgentBeacon Logo" />
</p>

<h1 align="center">AgentBeacon</h1>

<p align="center">
  把编码 agent 的状态同步到 USB 状态灯。
</p>

<p align="center">
  <a href="https://github.com/zeaphoo/AgentBeacon/actions/workflows/ci.yml"><img src="https://github.com/zeaphoo/AgentBeacon/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/zeaphoo/AgentBeacon/actions/workflows/release.yml"><img src="https://github.com/zeaphoo/AgentBeacon/actions/workflows/release.yml/badge.svg" alt="Release" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-blue.svg" alt="License: Apache-2.0" /></a>
  <a href="README.md">English</a>
</p>

![AgentBeacon 控制台（中文界面）](docs/assets/dashboard-zh-CN.png)

## 项目简介

AgentBeacon 把编码 agent 的状态变成桌面上的一束光。

- **功能** — 聚合 Pi、Claude Code、Codex CLI、Gemini CLI 等 agent 的 `idle` / `working` / `waiting` / `error` 状态，并驱动状态灯。
- **跨平台** — 一套 Rust 服务 + React 控制台 + Tauri 桌面应用，覆盖 Linux / macOS / Windows。
- **多设备** — 支持 MLight、YH50-RGY-J、AgentCore-Light、PromLight，走 USB CDC、串口、蓝牙 SPP 与 BLE。

服务默认监听 `127.0.0.1:6980`，全本地运行 —— 无需账号，不上报遥测。

## 特性

- **实时 agent 状态** — 将 `idle`、`working`、`waiting`、`error` 会话聚合为一个语义状态。
- **USB 状态灯** — 支持 MLight 单灯珠/三灯珠（USB CDC 与新的蓝牙款）、YH50-RGY-J，支持热插拔发现与按设备覆盖型号。
- **设备能力** — 按设备和型号展示是否支持亮度调节、蜂鸣器等特性。
- **Web 控制台** — 状态总览、手动灯光控制、设置自动保存、灯具页的设备绑定与支持型号列表。
- **桌面应用** — 启动页、托盘菜单、开机自启动和本地服务托管，覆盖 Linux、macOS 与 Windows。
- **Agent 集成** — 为 Pi、OpenCode、DeepSeek Harness、Claude Code、Codex CLI、Qoder CLI、Gemini CLI 家族（Gemini / Qwen Code / iFlow）、Google Antigravity、Grok Build 等提供安装器管理的 hook 与插件；其他 agent 可通过 CLI 或 HTTP 接入。
- **Hook 诊断日志** — 保留最近的 hook 事件与状态迁移，可用 `agent-beacon hooks` 或 `GET /api/v1/hooks` 查看。
- **中英文与主题** — 中文/English、浅色/深色主题、按系统语言初始化、主题可跟随系统。
- **本地优先** — 服务默认监听 `127.0.0.1:6980`，不需要云端账号，不上报遥测。

## 工作原理

![AgentBeacon 工作原理：多个 Agent 的状态聚合后驱动多台状态灯](docs/assets/how-it-works-zh.svg)

多个 agent（Claude Code、Codex CLI、Pi…）把会话状态上报给本地服务。服务先聚合出一个全局状态，
再按「多灯控制策略」把 agent / 会话分到每台灯 —— 统一显示、按 Agent 自动分配、按 Agent 手动
分配、按 Session 自动分配（同一个 Agent 的多个会话分散到不同灯）。自动分配只把新会话交给
**当前已连接**的灯，掉线的灯会在 15 秒宽限期内保留原有归属，灯再回来就继续用；超过宽限才把
会话迁到在线的灯。每台灯再根据自己的实际状态渲染灯效，策略、分配结果与灯效映射都能在控制台里
按设备调整。

动画是矢量 SVG（SMIL），放大不糊、体积只有 150 KB 左右；由 `python3 scripts/how-it-works-svg.py --lang zh` 生成，改策略或设备后重新跑一次即可。

## 支持的设备

| 图片 | 型号 | 连接方式 | 亮度调节 | 蜂鸣器 | 推荐 | 购买 | 说明 |
| --- | --- | --- | :---: | :---: | :---: | --- | --- |
| — | `mlight-single` | USB CDC / BLE | ✅ | — | — | — | 单灯珠 RGB 状态灯（仅技术 profile，无独立商品链接）；蓝牙灯 `MLight-1007-*` 也归到这里 |
| <img src="docs/assets/mlight.png" height="48" alt="MLight" /> | `mlight-3led` | USB CDC / BLE | ✅ | — | ✅ | [淘宝](https://item.taobao.com/item.htm?id=1086328824173&skuId=6321112478105) | 三灯珠 RGB 状态灯；新的蓝牙款广播名为 `MLight-1005-XXXX` |
| — | `yh50-rgy-j` | USB 串口 / libusb | — | ✅ | — | — | 三色 LED + 蜂鸣器 |
| <img src="docs/assets/agentcore-light.png" height="48" alt="AgentCore-Light" /> | `agentcore-light` | USB CDC / 蓝牙 SPP / BLE(NUS) | ✅ | ✅ | — | [淘宝](https://item.taobao.com/item.htm?id=1059050729014&skuId=6102524545314) | 文本行协议状态灯；按 VID `4C4A:4155`、Espressif `303A` + 产品名、蓝牙 SPP 端口 + `HELLO` 握手、或带 NUS service 的 BLE 广播自动识别 |
| <img src="docs/assets/agentcore-halo.png" height="48" alt="AgentCore-Halo" /> | `agentcore-halo` | USB CDC / 蓝牙 SPP / BLE(NUS) | ✅ | ✅ | ✅ | [淘宝](https://item.taobao.com/item.htm?id=1095793862793&skuId=6317726979193) | Halo 桌面灯，协议与 Light 相同；按 `AgentCore-Halo` / `AgentCore-Halo-BLE` 名字识别，显示设备名、固件与电量（Light 同样显示电量） |

推荐列是维护者的选择：`mlight-3led`（三灯珠，状态最直观）与 `agentcore-halo`（USB / 蓝牙双接入、带电量）。其余购买链接与实拍图见 [硬件购买链接](docs/hardware-purchase.md)。

MLight 蓝牙款（`MLight-1005-*` / `MLight-1007-*`）用私有 GATT 服务（`8f2d1007-…`）跑同一套
文本行协议，但连上后要先做一次归属校验：服务先用 `STATUS` 读身份，再用
`BLE_CLAIM_<token>` 认领（已属于本机时用 `BLE_AUTH_<token>` 校验）。令牌只生成一次，
保存在配置 `mlight.bluetooth_token` 里。细节见 [`docs/MLight-ble-protocol.md`](docs/MLight-ble-protocol.md)；
被 AgentBeacon 认领后，厂商 App 需要长按灯的蓝牙键 3 秒清除归属才能重新控制。

Web 控制台会在每个已连接设备上显示对应的能力徽章。AgentCore 系列还会显示设备自报名（如 `AgentCore-Halo-BLE`）、固件版本，以及 `agentcore-light` / `agentcore-halo` 从 `CHG:` 上报里读到的电量。两个型号的协议差异见 [`docs/AgentCore-Halo-serial-protocol.md`](docs/AgentCore-Halo-serial-protocol.md)。

### AgentCore-Light 的 USB 与蓝牙接入

AgentCore-Light 在 USB CDC 或蓝牙 SPP 上跑同一套文本行协议（`HELLO` / `STATUS` / `IDLE` / `BUSY` / …），自动识别规则：

- **USB CDC** —— 按 `4C4A:4155` 直接认定；早期 Espressif 固件（`303A`）还要求产品名或序列号里带 `agentcore` / `jieli` / `ac696`，避免把别的 ESP32 开发板当成灯。
- **蓝牙 SPP** —— 任何蓝牙串口（`SerialPortType::BluetoothPort`，或端口名含 `bluetooth` / `jl_spp` / `rfcomm` / `标准串行`）都会先做一次 `HELLO` 握手，只有回 `HELLO:OK` 的才认作灯。Windows 的 COM 口没有 USB 元数据，用配置显式绑定：

  ```json
  { "devices": [{ "port": "COM5", "profile": "agentcore-light" }] }
  ```

  蓝牙只需配对一次（`bluetoothctl pair <MAC>`）。也可以直接绑定 RFCOMM 地址 `spp:AA:BB:CC:DD:EE:FF`，**不需要 root、也不需要 `/dev/rfcomm*` 节点**：

  ```json
  { "devices": [{ "port": "spp:AF:C3:A4:E1:D8:95", "profile": "agentcore-light" }] }
  ```
- **BLE（NUS）** —— 连 Nordic UART Service，跑的仍是同一套文本协议（写入按 MTU 分片、通知去重）。

发现顺序按可靠性排：USB CDC（插着线）→ **BlueZ 已认识的设备**（配对过就够，不广播、不扫描）→ SPP（RFCOMM）→ 广播扫描兜底。这点很关键：设备一旦被连上就不再广播，只靠扫描永远发现不了一台「已经连着」的灯。已有 BLE 灯连接时后台仍暂停广播扫描（BlueZ 的发现过程会打断 LE 连接）。诊断工具：`cargo run -p agent-beacon-lights --example bt_links`（已知设备，不扫描）、`--example spp_probe -- AA:BB:CC:DD:EE:FF`、`--example ble_scan`、`--example ble_status -- name:AgentCore-Light-BLE`；`--example agentcore_watch -- ble:AA:BB:CC:DD:EE:FF 20` 原样打印一段时间内的上报。详见[协议文档](docs/AgentCore-Light-serial-protocol.md)。

## 界面

主界面包含四个区域：

- **状态** — 当前聚合状态、活动会话、已连接设备和实时服务运行时长。
- **灯具** — 临时覆盖自动灯效（灯效、时长、作用设备）、设备列表与按设备覆盖型号绑定，支持型号列表通过按钮在可滚动对话框中查看；自动记住上次使用的时长。
- **设置** — 状态映射、灯光行为（亮度、退出关灯、告警蜂鸣）、设备配图开关和本地服务信息。
- **Agent 集成** — 所有检测到的 agent 及其安装状态，支持一键安装/升级/卸载与「自动安装」开关（默认开启）。

导航栏可直接切换语言和主题。当前聚合状态卡片使用状态色作为低饱和背景，并用更大的图标和文字突出当前状态。

## 快速开始

1. 从 [Releases](https://github.com/zeaphoo/AgentBeacon/releases) 下载对应平台的安装包：
   - Linux：`.deb` 或 `.AppImage`
   - macOS：arm64 / x86_64 `.dmg`
   - Windows：NSIS 安装包、MSI 或便携 `.zip`
2. 启动 **AgentBeacon**（或运行 `agent-beacon` 后打开 `http://127.0.0.1:6980`）。
3. 插入 MLight 或 YH50-RGY-J 状态灯，设备会自动发现。
4. 安装 agent 集成：

   ```bash
   agent-beacon integrate install pi           # Pi
   agent-beacon integrate install opencode     # OpenCode
   agent-beacon integrate install dsh          # DeepSeek Harness
   agent-beacon integrate install claude-code  # Claude Code
   agent-beacon integrate install codex        # Codex CLI
   agent-beacon integrate install gemini       # Gemini CLI（qwen、iflow 同理）
   agent-beacon integrate install antigravity  # Google Antigravity
   agent-beacon integrate install grok         # Grok Build
   agent-beacon integrate install qoder        # Qoder CLI
   agent-beacon integrate install codebuddy    # CodeBuddy（同理 workbuddy）
   agent-beacon integrate install github-copilot  # GitHub Copilot
   agent-beacon integrate install hermes       # Hermes Agent
   agent-beacon integrate install zcode        # ZCode
   ```

   `agent-beacon integrate install` 不带目标时会安装所有检测到的 agent；`agent-beacon integrate list` 可查看已安装、内置与可用状态。

   也可以在控制台完成：**Agent 集成**页面会列出所有检测到的 agent 及其安装状态，支持一键安装/升级/卸载，以及「自动安装」开关；首次启动时控制台会提示接入检测到的 agent。

5. 打开控制台查看状态、试用灯光控制或调整设置。

从源码构建、打包、测试和架构说明见[开发文档](docs/development.zh-CN.md)。

## Agent 集成

| Agent | 接入方式 | 文档 |
| --- | --- | --- |
| Pi | Extension | [Pi](docs/integrations/pi.md) |
| OpenCode | Plugin | [OpenCode](docs/integrations/opencode.md) |
| DeepSeek Harness | Cordis plugin | [DeepSeek Harness](docs/integrations/dsh.md) |
| Claude Code | `settings.json` hooks | [Claude Code](docs/integrations/claude-code.md) |
| Qoder CLI | `settings.json` hooks | [Qoder CLI](docs/integrations/qoder.md) |
| Gemini CLI · Qwen Code · iFlow | `settings.json` hooks | [Gemini 家族](docs/integrations/gemini.md) |
| Google Antigravity | `hooks.json` 生命周期 hooks | [Antigravity](docs/integrations/antigravity.md) |
| Grok Build | `~/.grok/hooks` 生命周期 hooks | [Grok Build](docs/integrations/grok.md) |
| CodeBuddy | `settings.json` hooks（Claude 式） | [CodeBuddy](docs/integrations/codebuddy.md) |
| WorkBuddy | `settings.json` hooks（CodeBuddy 运行时） | [WorkBuddy](docs/integrations/workbuddy.md) |
| GitHub Copilot | `settings.json` hooks（camelCase 事件） | [GitHub Copilot](docs/integrations/github-copilot.md) |
| ZCode | `config.json` process hooks | [ZCode](docs/integrations/zcode.md) |
| Hermes Agent | 插件目录（`plugin.yaml` + python） | [Hermes Agent](docs/integrations/hermes.md) |
| Codex CLI | `config.toml` `notify` | [Codex CLI](docs/integrations/codex.md) |
| 其他 agent | `agent-beacon report` 或 `POST /api/v1/events` | [开发文档 HTTP API](docs/development.zh-CN.md#http-api) |

内置集成随服务分发，可通过 CLI 安装或升级。

## 文档

- [开发文档](docs/development.zh-CN.md) — 架构、环境准备、构建、测试、发布与贡献
- [English documentation](README.md)
- [更新日志](CHANGELOG.zh-CN.md) · [English changelog](CHANGELOG.md)
- [MLight 协议](docs/MLight-serial-protocol.md)
- [MLight 蓝牙协议](docs/MLight-ble-protocol.md)
- [YH50-RGY-J 协议](docs/YH50-RGY-J-serial-protocol.md)
- [AgentCore-Light 协议](docs/AgentCore-Light-serial-protocol.md)
- [PromLight 协议（BLE HID）](docs/PromLight-ble-hid-protocol.md)
- [AgentPulse 协议（USB 串口 / BLE）](docs/AgentPulse-serial-protocol.md)
- [硬件购买链接](docs/hardware-purchase.md)

## 项目状态

自 `0.2.0` 起，HTTP API、配置字段与打包方式视为稳定：新功能进入 minor 版本，破坏性变更只在大版本里发生。预发布版本（`-rc.N`）在转正前仍可能调整。

## 许可证

本项目使用 [Apache License 2.0](LICENSE) 许可。
