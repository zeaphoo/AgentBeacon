# 更新日志

本项目的重要变更记录在此文件中。

格式参考 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，
版本号遵循 [Semantic Versioning](https://semver.org/lang/zh-CN/)。

[English](CHANGELOG.md) | 中文

## [Unreleased]

### 修复

- **MLight 的「错误」红闪会持续整个时长。** 固件的 `_BLINK` 是有限时长动画且长度不固定（约 2–10 秒），手动覆盖 `alert` 30 秒会提前熄灭；而重发 `RED_BLINK` 又会在两段动画之间留下 2–3 秒的黑暗空档。现在改由 actor 直接驱动闪烁：先发 `RED_ON`，之后每 500 ms 交替 `RED_OFF` / `RED_ON`，灯效持续多久就闪多久。
- **MLight 的「需要关注」恢复橙色常亮。** 控制台一直把 `attention` 描述为「橙色常亮」，但 MLight 映射成 `YELLOW_BLINK`；1005 固件的 `_BLINK` 是有限时长动画（约十来秒），手动覆盖看起来远没到 30 秒就结束了。现在 MLight 的 `attention` 发 `YELLOW_ON`；`alert` 改由主机侧驱动闪烁（见上）。
- **蓝牙款 MLight 在控制台里按真实型号显示。** 走 `ble:` 链路的设备显示为「MLight 1005 蓝牙款（三灯珠）」/「MLight 1007 蓝牙款（单灯珠）」，不再只显示通用的「MLight 三灯珠」，一眼能看出是蓝牙版。

### 新增

- **MLight 蓝牙状态灯。** 新的 `MLight-1005-*` / `MLight-1007-*` 款会自动通过 BLE 发现，命令语法与 USB 款完全相同，控制台里当作普通灯具展示。它用私有 GATT 服务（`8f2d1007-…`，RX `8f2d2007-…`，TX `8f2d3007-…`），连上后要先做一次归属校验：先用 `STATUS` 读设备身份，再用 `BLE_CLAIM_<token>` 认领（灯已属于本机时回退到 `BLE_AUTH_<token>`）。32 位十六进制令牌只生成一次，保存在 `mlight.bluetooth_token`；已被别的电脑认领的灯需要长按蓝牙键 3 秒清除归属后重新认领。`MLight-1005-*` 映射到 `mlight-3led`，`MLight-1007-*` 映射到 `mlight-single`，`devices` 里写 `ble:<地址>` 的绑定同样有效。细节见 [`docs/MLight-ble-protocol.md`](docs/MLight-ble-protocol.md)。

## [0.3.3] - 2026-12-08

汇总 `0.3.2` 本来要发的内容（那个 tag 没能出包：macOS arm64 的 runner 一直分配不到，publish 被跳过），外加一处控制台轮询的修复。

### 修复

- **窗口卡死后，重新打开就能恢复。** Linux 上控制台的 web 视图（WebKitGTK）会假死，而服务与托盘都还正常 —— 托盘照样能启动/停止服务，浏览器打开 `127.0.0.1:6980` 也仍有实时数据，只有窗口不再刷新。以前关闭窗口只是把它藏起来，「打开控制台」又把同一张死画面端回来；现在重新打开会销毁重建窗口，用全新的 Web 进程重新加载页面，拿回来的永远是能用的界面。
- **「重新加载控制台」。** 托盘新增该菜单，不用退出应用就能重建窗口。
- **停止服务后不再留着过期页面。** 窗口改为真正销毁（原来是隐藏、页面留在内存里），下次启动一定是重新加载过的页面。
- **托盘的启动/停止不再卡住窗口。** 停止服务最多要等 3 秒优雅退出，这段等待不再发生在 UI 线程上。
- **控制台不会再被卡住的请求拖死。** `/api/v1/state` 轮询 5 秒超时，并且**同一时刻只保留一个请求**：以前每隐藏/显示一次窗口都可能多起一个并行请求，store 写入（以及整页复渲染）翻倍，请求悬住时还会在 WebKit 的网络进程里多挂一个永不 settle 的 fetch。服务恢复后页面自己就活了。
- **少掉很多无意义的重渲染。** 没有变化的 `304` 不再每秒通知整个 UI，灯具页的倒计时定时器也只在真的有手动覆盖时才跑。
- 弹窗遮罩不再使用全屏 `backdrop-filter`：软件光栅化下它会让 WebKit 每帧重绘整个页面。

如果窗口仍然卡住，那问题在渲染层：可以试 `WEBKIT_DISABLE_DMABUF_RENDERER=1 AgentBeaconApp`，必要时再加 `WEBKIT_DISABLE_COMPOSITING_MODE=1`（详见开发文档）。

## [0.3.2] - 2026-12-08

未发布：macOS arm64 的 runner 一直分配不到，没有产出 Release。请用 `0.3.3`。

### 修复

- **窗口卡死后，重新打开就能恢复。** Linux 上控制台的 web 视图（WebKitGTK）会假死，而服务与托盘都还正常 —— 托盘照样能启动/停止服务，浏览器打开 `127.0.0.1:6980` 也仍有实时数据，只有窗口不再刷新。以前关闭窗口只是把它藏起来，「打开控制台」又把同一张死画面端回来；现在重新打开会销毁重建窗口，用全新的 Web 进程重新加载页面，拿回来的永远是能用的界面。
- **「重新加载控制台」。** 托盘新增该菜单，不用退出应用就能重建窗口。
- **停止服务后不再留着过期页面。** 窗口改为真正销毁（原来是隐藏、页面留在内存里），下次启动一定是重新加载过的页面。
- **托盘的启动/停止不再卡住窗口。** 停止服务最多要等 3 秒优雅退出，这段等待不再发生在 UI 线程上。
- **控制台不会再被一个卡住的请求拖死。** `/api/v1/state` 轮询 5 秒超时后按退避重试，不再永远悬在一个不返回的请求上，服务恢复后页面自己就能活过来。
- 弹窗遮罩不再使用全屏 `backdrop-filter`：软件光栅化下它会让 WebKit 每帧重绘整个页面。

如果窗口仍然卡住，那问题在渲染层：可以试 `WEBKIT_DISABLE_DMABUF_RENDERER=1 AgentBeaconApp`，必要时再加 `WEBKIT_DISABLE_COMPOSITING_MODE=1`（详见开发文档）。

## [0.3.1] - 2026-12-03

### 变更

- **控制台布局更紧凑。** 卡片内边距 20 → 12px，页面纵向节奏 24 → 10px，列表行 8 → 6px，吸顶栏 40 → 36px，按钮 / 输入框 / 下拉 36 → 28px；字号与 `0.3.0` 一致。新默认窗口下的页面高度：首页 1082 → 976px，设置 1056 → 936px，灯具 866 → 800px。
- **默认控制台窗口变小。** 改为 1024×700（原 1200×800），最小 840×560 —— 内容宽度（`max-w-6xl`）本来就撑不满旧窗口。

### 修复

- **WebKit 下控制台滚动不再卡顿。** 去掉三处“每帧重绘”：品牌标识改用 96px 位图，不再是那个 376KB、约两万段曲线的 SVG（WebKit 每次重绘顶栏都要重新栅格化，favicon 也不再加载它）；背景两个光斑改用预算好的 `rgb()` 颜色，不再让软件光栅化逐像素做 `oklch` 色彩空间转换；吸顶栏压成 36px 单行（重绘成本随条带高度线性上升）。在 WebKitGTK + 软件光栅化、1200×800 @2x 下实测：首页滚动 47.2 → 59.0fps，500 行会话弹窗内滚动 34.9 → 58.2fps，鼠标划过时最明显的停顿从 127ms 降到 94ms。相关实测数据，以及“不要改成固定顶栏 + 内容区独立滚动”（没有硬件合成时这种布局只有 11fps）的原因，都写进了 `Layout.jsx` 的注释。

## [0.3.0] - 2026-11-21

### 修复

- Linux `.deb` 的预发布版本号改用 Debian 口径（`0.3.0~rc.1`，不再是 `0.3.0-rc.1`）。Debian 会把连字符后面的部分当成软件包**修订号**，旧写法因此排在正式版之后，`apt` 永远不会把预发布升级到正式版。Tauri 的 bundler 会原样写入 semver，所以 `scripts/package-linux-app.sh` 在打包后用 `dpkg-deb -R` → 改 `control` → `dpkg-deb -b` 重新打标签，产物名同步更新；AppImage 保持原样的 semver。
- 从 `0.3.0-rc.1` 升级现在可以直接 `apt install ./AgentBeacon_0.3.0_linux.deb`（`0.3.0~rc.1 < 0.3.0`）。机器上还装着 `0.2.0-rc.*` 的，因为那批包是旧规则打的，需要手动降级一次：`sudo apt install --allow-downgrades ./AgentBeacon_0.2.0_linux.deb`。

## [0.3.0-rc.1] - 2026-11-21

### 修复

- Linux `.deb` 的预发布版本号改为带 `~` 的形式（`0.3.0~rc.1`），不再是 `0.3.0-rc.1`。Debian 会把连字符后面的部分当成软件包**修订号**，这样它排在正式版 `0.3.0` 之后 —— 用 `0.3.0-rc.1` 时 `apt` 会认为预发布更新，永远不升级到正式版。Tauri 的 bundler 会原样写入 semver，因此 `scripts/package-linux-app.sh` 在打包后用 `dpkg-deb -R` → 改 `control` → `dpkg-deb -b` 重新打标签，产物名同步更新；AppImage 保持原样的 semver。
- 之前用旧规则装上的 `0.2.0-rc.*` 仍然排在 `0.2.0` 之后，需要手动降级一次：`sudo apt install --allow-downgrades ./AgentBeacon_0.2.0_linux.deb`。

## [0.2.0] - 2026-11-21

第一个稳定版本，汇总了 `0.1.0-rc.1` 以来的全部内容与 `0.2.0-rc.*` 预览版；下面的 rc 条目保留作历史记录。

### 新增

- **多灯控制。** 四种全局策略（`routing.strategy`）：`unified`（所有灯显示同一状态）、`auto_agent`（一个 Agent 一盏灯）、`manual_agent`（手动把 Agent 分到灯）、`auto_session`（同一个 Agent 的多个 session 分散到不同灯）。灯可以随时上下线，归属是粘性的，只在灯上线时重新平衡。
- **按优先级分散。** 灯的负载是 `(error 数, waiting 数, 活动数, 总数)` 这个向量，按字段顺序比较，已经报错的灯不再接新活。灯上线时先按同一等级摊开（`error` → `waiting` → `working`），再按总数摊平；搬动不会改变任何一盏灯的聚合状态，所以不会闪。
- **桌面应用。** Tauri 外壳：托盘菜单（打开控制台、启动/停止服务、关闭灯效、开机自启动、退出）、启动服务时的 splash 窗口、单实例处理，以及带重启与信号清理的服务监管。
- **Agent 集成。** 控制台页面列出所有检测到的 agent，支持一键安装/升级/卸载，首次启动会提示接入；覆盖 Pi、OpenCode、DeepSeek Harness、Claude Code、Codex CLI、Qoder CLI、Gemini CLI 家族（Gemini / Qwen Code / iFlow）、Google Antigravity、Grok Build、CodeBuddy、WorkBuddy、GitHub Copilot、ZCode 与 Hermes Agent。安装器只合并并标记自己的条目，卸载时只删这些条目。
- **设备支持。** AgentCore-Light（USB CDC、免 root 的蓝牙 SPP、BLE NUS）、AgentCore-Halo（自定义灯表，`BUSY` 显示橙色呼吸）、MLight（单灯 / 三灯珠）、PromLight（BLE HID）、YH50 RGY。蓝牙发现会先读 BlueZ 已知设备，再退到广播扫描。
- **电量模型。** 基于电压证据的充电判定（含静置基线）、中值滤波电压，以及厂商 App 的容量规则；`≈` 标记模型推算值，100% 只来自实测电压。
- **控制台。** 活动会话（含内存历史与详情弹窗）、可按 agent 与关键字过滤的 hook 日志弹窗、支持单设备/全局的手动灯效、设备配图（可用「显示设备图片」关闭）、硬件购买页与「如何工作」示意图。
- **诊断与 API。** `agent-beacon hook`（从 agent 的 hook 载荷推导状态，永远返回 0）、hook 日志（`GET/DELETE /api/v1/hooks`）、`GET /api/v1/state` 的 `Snapshot.revision` 与 ETag 支持，以及供脚本使用的 `/api/v1/stream`。

### 变更

- 新检测到的 agent **默认自动接入**（`integrations.auto_install`），首次启动提示里的开关跟随该值；已接入的插件无论如何都会随二进制版本升级。
- 默认会话 TTL 改为 1 小时（原 15 分钟），长时间构建、测试、装依赖不会让灯中途熄灭。
- 控制台改为轮询 `/api/v1/state`（前台 1 秒、后台 5 秒，未变化返回 `304`），不再持有 SSE 常驻连接。
- 每台设备的 actor 跑在独立 OS 线程 + current-thread runtime 上，阻塞的串口/蓝牙操作不会拖慢 API；SPP 发送加了超时。
- 设备发现放到独立扫描 worker；掉线设备在宽限期后移除，自动分配不再把新会话交给掉线的灯。
- 应用数据统一放到应用数据根（`net.quadhub.agent-beacon`），CLI、服务与桌面应用共用一份配置。
- 充电状态改为从电压推导，不再信任 `CHG` 引脚（部分固件常 1、部分常 0），`CHG` 只作诊断。
- 手动灯效时长由控制台本地记住。

### 修复

- Linux 下从托盘点「打开控制台」时，窗口真的会到前台并获得焦点（GTK 的窗口请求是异步的，抢焦点必须延后一轮主循环）。
- AgentCore 灯停止上报即判掉线：20 秒没有 `STATUS:`/`CHG:` 心跳或读端 EOF，不再一直显示“已连接”。
- 灯陆续上线后，堆在当时唯一在线那盏灯上的会话会摊开。
- Pi 扩展的 session id 与上报顺序，扩展重载时进行中的回合不再被误报为 `idle`。

### 移除

- mock 设备 profile 与 `mock.enabled`、`manual_override_default_secs` 配置字段，以及手写的充电启发式。

## [0.2.0-rc.9] - 2026-11-21

### 修复

- Linux 下桌面应用现在真的会把窗口提到前台并获得焦点。`show`/`unminimize`/`set_focus` 都是投递到 GTK 主循环的异步请求，而 tao 只有在“窗口当前已 visible 且未被标记为最小化”时才发出 Focus 请求 —— 三个调用写在同一个回调里时，`set_focus` 看到的是旧的（隐藏）状态，请求被直接丢掉；窗口虽然 map 出来了却没有被 activate，于是托盘菜单里点「打开控制台」只把窗口叫回来，不给焦点（有时还留在别的窗口后面）。现在把抢焦点延后一轮主循环，并在 Linux 上补一次延迟重试（WM 回传 deiconify 状态也是异步的）。
- splash 窗口已存在时也会重新提到前台，而不是直接返回：服务停止时点「打开控制台」不会再毫无反应。
- macOS / Windows 不受影响，它们的 `show`/`set_focus` 是同步原生调用。

## [0.2.0-rc.8] - 2026-11-21

### 变更

- 自动分配（按 Agent / 按 Session）改为按重要性分散，不再只看数量。灯的负载是 `(error 数, waiting 数, 活动单元数, 单元总数)` 这个向量，按字段顺序比较：已经报过错的灯不会因为“更空”而继续接新活。新的 session / agent 会落到“显示的东西最不重要”的那盏灯上，不会再出现 `waiting` 被屏上的 `error` 盖住。
- 灯上线后的重排先按同一等级摊开（`error` → `waiting` → `working`）：两盏在线灯在该等级上的单元数差 ≥ 2 时，把多的一盏上最久没更新的一个搬到少的一盏，搬完即停。两条 `error` session 现在会各占一盏灯，而不是挤在一盏、其它灯只显示 `working`。两个策略共用这套逻辑；`idle` 只参与后面按总数的摊平。

### 修复

- 搬动单元永远不会改变某盏灯的聚合状态：搬出的灯必定还留着同等级的至少一个单元，所以重新平衡时没有灯会掉状态或闪烁。

## [0.2.0-rc.7] - 2026-11-21

### 修复

- 灯重新上线后自动分配会重新平衡：原本全堆在当时唯一在线的灯上的会话，会在其它灯连上后摊开，不再是一盏灯满载、其它灯空着。
- 按 Session 分配现在先把**运行中**的会话摊到不同灯，再按数量摊平。只按数量摊平时搬走的总是 `idle` 的会话，于是两条 `working` 一直黏在同一盏灯上、另外两盏灯显示空闲，看着像没被用上。现在某盏灯背着两条以上活动会话、而另一盏灯一条活动会话都没有时，会把其中最不重要的一条（`rank` 最低、最久没更新）搬过去；活动会话数差小于 2 就不动，不会在两盏灯之间来回跳。
- AgentCore 灯停止上报即视为掉线：连续 `20` 秒没有 `STATUS:`/`CHG:` 心跳就判链路已断；读端 EOF 或读错误现在也会让 `is_connected()` 返回断开，避免控制台对已经不在的灯一直显示“已连接”。MLight/YH50 仍然靠写失败与串口枚举判断。

## [0.2.0-rc.6] - 2026-11-19

### 变更

- 默认会话 TTL 从 15 分钟改为 1 小时：agent 跑长时间 bash（构建、测试、装依赖）时常常十几分钟没有上报，旧默认值会让灯在任务还没结束时熄灭。事件仍可用 `ttl_secs`（30–86400）覆盖，`stop`/`idle` 上报依然会立即结束会话。

## [0.2.0-rc.5] - 2026-11-19

### 变更

- 自动分配（按 Agent / 按 Session）不再把新会话交给当前掉线的灯；15 秒宽限期只保留已有归属，反复瞬断的灯不会继续接活，它的会话会迁到在线的灯。
- 控制台改为轮询 `/api/v1/state`，不再持有 SSE 常驻连接：前台每秒一次、标签页在后台 5 秒一次，未变化时用 `If-None-Match` 拿 `304`，失败指数退避。这样不再占用浏览器同域连接槽位，多标签页/多窗口不会挤占其它请求。

### 新增

- `Snapshot.revision` 与 `GET /api/v1/state` 的 ETag 支持（内容未变返回 `304 Not Modified`）。
- `/api/v1/stream` 保留，供脚本与调试使用，控制台不再使用。

## [0.2.0-rc.4] - 2026-11-19

### 新增

- 硬件购买页（`docs/hardware-purchase.md`）：维护者自购并验收过的型号，README 设备表与控制台补充设备配图。
- 中英文 README 增加「How it works」示意图（SMIL 动画，`scripts/how-it-works-svg.py` 可重新生成）。
- AgentCore-Halo 自定义灯效表：连接时逐条下发 6 条 `LC:`，`BUSY` 橙色呼吸（`#FF6A00`）、`WAIT_CONFIRM` 橙色常亮，替代固件偏黄的 `#FFD400`；`AGENT_BEACON_HALO_LC` 可覆盖灯表做真机试验。
- 新增 `battery::BatteryModel`（crates/agent-beacon-lights）：静置基线 + 电压证据判定充电，电压中值滤波，并按容量/充电电流叠加电量模型（上限 99%）。

### 变更

- 充电状态不再信任 `CHG`：实测某些 AgentCore-Light 固件拔电后恒为 1、某些 Halo 固件恒为 0，因此只作为诊断信息放在悬停提示；充电改由“电压被拉低 / 小幅抬压持续 20 秒”判定，读数回到静置值 30 秒后撤销。
- 电量百分比按厂商上位机规则：最近 5 个电压样本取中值，窗口不稳定时保持上一次的值，模型推算值显示 `≈`，100% 只来自实测电压。
- 控制台当前灯效改用橙色 tone，灯效文案为橙色呼吸 / 橙色常亮。

### 移除

- 自造的 `ChargeTracker` / `PercentModel` 充电判定。
- `docs/hardware-checklist.md` 及其引用（实测结论保留在协议文档中）。

### 修复

- 设备卡片的手动灯效徽章不再显示不会跳动的倒计时，剩余时间仍在手动控制页。
- 顶部导航改为不透明背景，滚动时不再透出页面内容。

## [0.2.0-rc.3] - 2026-11-18

### 修复

- 设备 actor 改为每台设备独立 OS 线程 + current-thread runtime：串口/BLE 的打开、写超时、断链清理等同步阻塞不再占用主 tokio runtime，单台设备掉线不会拖慢 API/SSE。
- actor 停止改为协作式，`abort` 不再阻塞等待驱动 I/O；线程 panic 也能正确标记为已结束。
- 直连 SPP（RFCOMM）增加 1 秒发送超时，避免对端不读时设备线程永久卡住。

## [0.2.0-rc.2] - 2026-11-18

### 新增

- 新增 AgentCore-Halo 型号（`agentcore-halo`），与 AgentCore-Light 共用文本行协议，按产品名自动区分；控制台展示设备自报名、固件版本与电量。
- 控制台设备卡片、设备列表与「支持的型号」弹窗展示型号渲染图，非方形素材按原比例适配，未收录型号回落为通用图标。
- 设置页新增「显示设备图片」开关（默认开启），关闭后设备卡片、列表与支持型号弹窗改用通用图标。
- 活动会话卡片只展示最近 7 条，新增内存会话历史与「查看全部会话」详情弹窗。
- 设置页服务卡片新增事件日志弹窗，可按 agent 与关键词过滤；事件日志展示 agent 事件名与原始上报载荷。
- 新增 Google Antigravity 与 Grok Build 集成。Antigravity 在 `~/.gemini/config/hooks.json` 写受管的 `agent-beacon` 块（工具事件用 matcher 分组，其余事件直接放 handler）；Grok Build 使用独立的 `~/.grok/hooks/agent-beacon.json`，事件名与 Claude 式一致。
- 补齐 CodeBuddy、WorkBuddy、GitHub Copilot、Hermes、ZCode 等集成的品牌 Logo。

### 变更

- 设备发现改为独立扫描 worker；运行时离线设备保留 3 分钟后自动移除，蓝牙设备连上后才显示。
- 电量与充电状态变化时主动广播给控制台，避免界面读数滞后。
- 数据目录统一到应用数据根，Bundle ID 改为 `net.quadhub.agent-beacon`。
- 手动灯效的时长改为在控制台本地记住上次使用值，不再依赖全局配置（见「移除」）。

### 修复

- 充电状态改为看电压是否持续上升，不再信 `CHG` 引脚；电量优先按电压换算，`CHG` 只作为充电输入标志展示，不再直接显示成「USB 已接入」或「充电中」。
- 事件日志与最近会话弹窗在内容过少时保持最小高度，避免弹窗抖动。
- 「手动灯光控制」合并为单卡片，去掉成功横幅与独立「恢复自动」按钮；状态区改为与灯效同色系的面板：无覆盖时显示「无手动控制」与自动说明，有覆盖时显示灯效、倒计时和「结束手动控制」按钮。
- 首页手动控制提示改为按作用范围显示「全部/部分设备被手动控制」，颜色跟随被覆盖的灯效。

### 移除

- 移除「手动覆盖默认时长」配置项（`manual_override_default_secs`）：控制台改为在本地记住上次使用的时长，后端在未传 `duration_secs` 时固定使用 60 秒；旧配置中的遗留字段会被忽略。
- 移除 mock 设备概念：`mock` profile、`mock.enabled` 配置、mock 命令日志、控制台引用和无需硬件的 mock actor 全部删除。设备只来自真实发现。

## [0.2.0-rc.1] - 2026-11-10

### 新增

- 控制台新增「Agent 集成」页面：列出所有检测到的 agent 及其安装状态，支持一键安装/升级/卸载，以及「自动安装」开关。
- 首次启动提示：检测到已安装但未接入的 agent 时弹出，接入或跳过后写入 `integrations.onboarded`，不会重复打扰。
- 新增 `GET /api/v1/integrations`、`POST /api/v1/integrations/settings`、`POST /api/v1/integrations/install-all`，以及 `POST /api/v1/integrations/{target}/{install|upgrade|uninstall}`。
- 新增配置项 `integrations.auto_install`，服务启动时自动安装检测到的 agent。
- 新增 Claude Code、Codex CLI、Qoder CLI 以及 Gemini CLI 家族（Gemini / Qwen Code / iFlow）集成，可用 `agent-beacon integrate install <target>` 安装。
- 新增 CodeBuddy、WorkBuddy、GitHub Copilot、ZCode、Hermes Agent 集成。前三个写 Claude 式 `settings.json` hooks（GitHub Copilot 用 camelCase 事件名），ZCode 写 `~/.zcode/cli/config.json` 里的 `{ "type": "process" }` 条目，Hermes Agent 则是 `~/.hermes/plugins/agent-beacon/` 下的受管插件目录（`plugin.yaml` + python 模块）。
- 新增 `agent-beacon hook` 命令：从 stdin 或参数读取 agent 的 hook 载荷，按事件名推导状态并上报。它始终返回 0，服务未运行也不会阻塞 agent。
- 集成安装器改为合并写入：`settings.json` 的 hooks 与 `config.toml` 的 `notify` 会带标记保留，升级时原地更新，卸载时只删除自己的条目，不影响用户已有配置。
- 新增 hook 诊断日志：`agent-beacon hooks`、`GET/DELETE /api/v1/hooks`，并在服务日志中输出 `hook journal`。
- 新增 AgentCore-Light 设备协议文档（USB CDC / 蓝牙 SPP / BLE NUS），以及无需依赖的调试脚本 `scripts/agentcore_probe.py`。
- 新增 PromLight 硬件控制协议文档（BLE HID，`5E 5E` 二进制帧 / READ-WRITE-LED / 应答与错误码 / 持久参数 / 电量），供后续接入该设备时参照。

- 新增 AgentCore-Light 状态灯支持（`agentcore-light` profile）：文本行协议 + `HELLO` 握手、`IDLE`/`BUSY`/`SUCCESS`/`ERROR`/`WAIT_CONFIRM` 状态、`BRIGHTNESS_LEVEL`（百分比 ×3）与蜂鸣器映射，并有后台读线程消费设备的 `STATUS`/`CHG` 上报。
- AgentCore-Light 设备发现改为**先读 BlueZ 已知设备、再退回广播扫描**（每 10 s 一次，不触发 BLE 发现）：设备连上后就不再广播，只靠扫描永远发现不了「已经连着」的灯；顺带避免发现过程打断已有 LE 连接。
- 新增 AgentCore-Light 的 **SPP（RFCOMM）免 root 直连**：`spp:AA:BB:CC:DD:EE:FF[:通道]`，自己开 `AF_BLUETOOTH/BTPROTO_RFCOMM` socket，不依赖 `/dev/rfcomm*` 节点、不需要 root，作为 BLE 不可用时的兜底链路。
- `devices[{ port: "ble:…" / "spp:…" }]` 现在会被直接用作链路绑定：这两类端口系统不会枚举出来，之前写进配置也不会生效。BLE 优先于 SPP。
- 新增诊断工具 `--example bt_links`（已知设备，不扫描）与 `--example spp_probe`（SPP 直连握手）。
- 新增 AgentCore-Light 的 BLE（Nordic UART Service）链路：按广播名发现，连 NUS 后跑同一套文本协议；写入按 MTU 分片、无响应写不可用时降级为带响应写、通知去重，并有后台通知读取线程。
- `crates/agent-beacon-lights/examples` 新增 `ble_scan` / `ble_status` 诊断工具。
- AgentCore-Light 自动识别：USB CDC 按 `4C4A:4155`（Espressif `303A` 需产品名关键字）认定，蓝牙 SPP 端口先做一次 `HELLO` 握手确认后才挂 actor。

### 修复

- Pi 集成在扩展热重载时不再于运行中误报 `idle`；上报会携带 Pi session id，并按顺序发送（latest-wins）。

## [0.1.0-rc.1] - 2026-11-04

### 新增

- 新增 `agent-beacon` 服务：会话注册、状态聚合、语义灯效、HTTP API 与 SSE 推送。
- 支持 MLight 单灯珠/三灯珠和 YH50-RGY-J USB 状态灯，包括串口/libusb 传输、设备发现和每设备 actor。
- 提供 mock 设备，可在无硬件时验证「事件上报 → 聚合 → 设备命令」完整链路。
- 内置 Pi、OpenCode、DeepSeek Harness 集成，支持受管安装、旧文件迁移和自动升级。
- 新增 React Web 控制台，用于状态查看、手动灯光控制和服务配置。
- 新增 Tauri 桌面应用：启动页、托盘菜单、开机自启动和服务托管。
- 新增设备能力元数据（亮度、蜂鸣器）和设备特性徽章。
- 支持中文/English UI，首次启动按系统语言初始化，并可在导航栏切换。
- 支持浅色/深色主题、跟随系统主题和主题偏好持久化，状态色适配两种主题。
- 支持 Linux（deb/AppImage）、macOS（arm64/x86_64 dmg）和 Windows（NSIS、en-US/zh-CN MSI、便携 zip）发布打包。
- 新增 GitHub Actions CI 和 tag 驱动的 Release 工作流，自动生成 GitHub Release。
- 配置签名 secrets 后，macOS 发布产物会进行签名和公证。

### 变更

- MLight 亮度修改立即生效，并重放当前灯效命令而不插入 `OFF` 闪烁。
- MLight 默认亮度调整为 50%。
- 设置页改为 500ms 防抖自动保存，移除显式保存/重新载入按钮。
- 移除设置页的 mock 设备开关；仍可通过 `mock.enabled` 配置启用。
- 仪表盘聚合状态改为状态色 Hero 卡片：状态图标、低饱和背景和大号状态文字。
- 活动会话状态颜色统一按配置灯效映射显示；运行时长按秒/分钟/小时/天人性化展示。
- 服务信息移到设置页；移除 PID 和导航栏版本号。
- 导航名称改为「状态」，副标题改为「Agent 状态灯」。
- 服务日志、CLI help 和 CLI 输出统一为英文。
- 项目许可证从 MIT 切换为 Apache License 2.0。
- 文档拆分为产品 README 和开发文档，并提供中英文版本。

### 修复

- 修复 SSE 长连接导致 Ctrl+C/服务关停卡住的问题。
- 修复 Windows CI 的 LF 检出、MSYS 路径和桌面可执行文件检查顺序问题。
- Windows 打包现在同时生成 `en-US` 和 `zh-CN` MSI。
- 启用告警蜂鸣前增加响度与不适警告确认对话框。
- 统一聚合状态与活动会话的状态颜色，并实现服务运行时长实时显示。

[0.2.0-rc.3]: https://github.com/zeaphoo/AgentBeacon/releases/tag/v0.2.0-rc.3
[0.2.0-rc.2]: https://github.com/zeaphoo/AgentBeacon/releases/tag/v0.2.0-rc.2
[0.2.0-rc.1]: https://github.com/zeaphoo/AgentBeacon/releases/tag/v0.2.0-rc.1
[0.1.0-rc.1]: https://github.com/zeaphoo/AgentBeacon/releases/tag/v0.1.0-rc.1
