# MLight 蓝牙款（1005 / 1007）BLE 控制协议

> 本文档描述**设备侧**蓝牙协议：GATT 服务、帧格式、身份查询、归属校验、命令与时序。
> 不涉及厂商上位机的内部接口。
>
> 依据：厂商 Windows 2.0 安装包中的 `MLight.Bluetooth.dll`（.NET，v1.4.3）反编译结果、
> 其 PowerShell 传输层，以及 macOS 2.0 版原生程序里的常量与字符串。文中标注「推断」
> 的部分尚未在真机逐条验证。

- 文档版本：v1.0
- 整理日期：2026-12-12

---

## 1. 概览

新的 MLight 蓝牙款把原来的 USB CDC 文本行协议搬到了 BLE 上：

| 项目 | 值 |
| --- | --- |
| 型号 | `1005`（三灯珠 WS2812，ESP32-C3，两个按键：开关键 + 蓝牙键）、`1007`（三颗串联同色，ESP32-C3/C6） |
| 广播名 | `MLight-1005-XXXX` / `MLight-1007-XXXX`（XXXX 为 MAC 末两字节的大写十六进制） |
| 传输 | 私有 GATT 服务（非 Nordic UART） |
| 编码 | ASCII 文本行，`LF`（`\n`）结尾 |
| 通信方向 | **双向**：命令走 RX 特征，设备的应答/上报走 TX 特征的 Notify |
| 命令集 | 与有线款相同：`OFF` / `<COLOR>_<MODE>` / `BRIGHTNESS_<n>` |

插着 USB 时设备**不广播**，要用蓝牙必须先拔掉 USB（与 AgentCore-Light 相同）。

---

## 2. GATT 服务

| 用途 | UUID | 属性 |
| --- | --- | --- |
| Service | `8f2d1007-7e8f-4e45-9a54-a804eb761600` | 主服务 |
| RX（主机 → 灯） | `8f2d2007-7e8f-4e45-9a54-a804eb761600` | Write / Write Without Response |
| TX（灯 → 主机） | `8f2d3007-7e8f-4e45-9a54-a804eb761600` | Notify |

`1005` 与 `1007` 共用同一套 UUID。厂商实现里写入按 **20 字节** 分片（不依赖协商后的
MTU）；macOS 版优先用 Write Without Response，特征不支持时才降级为带响应写。
接收端用逐字节的 `LineDecoder` 切行：忽略 `\r`，`\n` 结束一行，单行上限 8192 字节，
超长直接丢弃到下一个 `\n`。

---

## 3. 连接后的握手

> 官方说明书要求「首次连接按系统提示允许蓝牙权限或配对」；部分固件把 RX 特征标为
> 「需要加密」，未配对时写入会回到 `Insufficient Authentication` 一类的系统错误。
> 先让系统配对一次即可（Linux：`bluetoothctl pair <MAC>`；macOS / Windows：系统蓝牙设置里点一次）；
> AgentBeacon 不自己做配对 UI，但会把这类错误翻译成同样的提示。

厂商上位机的顺序是固定的（任何一步失败都不下发灯光命令）：

```
connect → discover services → subscribe TX → STATUS
        → 身份行（含 BLE_MAC / BLE_PAIRING …）
        → BLE_CLAIM_<token> 或 BLE_AUTH_<token>
        → OK BLE_CLAIM / OK BLE_AUTH
        → 才开始发 OFF / GREEN_ON / BRIGHTNESS_n …
```

### 3.1 身份查询

主机写入：

```
STATUS\n
```

设备在 TX 上 Notify 一行身份，格式为空格分隔的 `KEY=VALUE`（单行，实际约 200 字节）：

```
STATUS 1005-ESP32C3-1 LED_PIN=4 LEDS=3 BUZZER_PIN=3 RMT=READY \
       BLE_MAC=AA:BB:CC:DD:EE:01 FW_VERSION=13 COLOR_CAP=7 SOUND_CAP=10 \
       BLE_PAIRING=1 BLE_ENABLED=1 POWER=ON BLE_NAME=MLight-1005-EE01
```

上位机的接受条件（与 `MLight.Bluetooth.dll` 的 `Protocol.Parse` 一致）：

| 字段 | 要求 | 说明 |
| --- | --- | --- |
| 型号标识 | 整行包含独立的 `1005-ESP32C3-1` | 1007 为 `1007-ESP32C3-1` |
| `LED_PIN` | `4`（1005）/ `28`（1007） | 与型号对应 |
| `LEDS` | `3` | 三灯珠 |
| `BUZZER_PIN` | `3`（1005）/ `27`（1007） | |
| `RMT` | `READY` | RMT 外设就绪 |
| `BLE_MAC` | `AA:BB:CC:DD:EE:FF` 形式且非全 0 / 全 FF | 设备身份 |
| `FW_VERSION` | 整数 | ≥ 13 且 `COLOR_CAP=7` 才支持七色 |
| `COLOR_CAP` | `7` 或 `3` | 7 = 红/黄/绿/青/蓝/紫/白 |
| `SOUND_CAP` | `10` = 支持蜂鸣器音效 | 1005/1007 都有 |
| `BLE_PAIRING` | `1` = 正在配对（可被认领） | |
| `BLE_ENABLED` | `1` | |
| `POWER` | `ON` / `OFF` | |
| `BLE_NAME` | 广播名 | 可能为空 |

以 `ERR` 开头的行一律不是身份行。读不到有效身份时上位机报 `BLE_IDENTITY`，
**不发送任何灯光命令**。

### 3.2 归属校验（claim / auth）

设备采用「先声明先拥有」：第一台成功认领的电脑成为灯的主人，其它电脑连接会被拒绝
（`ERR BLE_OWNER`），需要长按灯的蓝牙键 **3 秒** 清除归属（蓝灯闪烁）后重新认领。

主机发送（`<token>` 为 32 个大写十六进制字符，厂商用 GUID 的 `N` 格式）：

```
BLE_CLAIM_<token>\n     # 首次认领
BLE_AUTH_<token>\n      # 已认领后的身份校验
```

设备应答：

| 应答 | 含义 |
| --- | --- |
| `OK BLE_CLAIM` | 认领成功，令牌已保存 |
| `OK BLE_AUTH` | 校验通过 |
| `ERR BLE_OWNER` | 灯已属于其它电脑（或令牌不匹配） |
| `ERR BLE_STORE` | 设备保存归属失败 |
| `ERR BLE_...` | 其它错误，按错误码提示用户 |

等待应答的窗口约 5 秒。厂商 Windows 2.0 的反编译代码里这条路径总是先发 `BLE_CLAIM_`
（令牌匹配就成功，不匹配回 `ERR BLE_OWNER`）；macOS 版的常量里同时保留了 `BLE_AUTH_`。
AgentBeacon 的策略是**先 CLAIM、收到 `ERR BLE_OWNER` 再 AUTH**，这样无论灯是全新的、
已经属于本机，还是固件只接受 AUTH，都能连上。

> 令牌是**每台电脑一个**（不是每盏灯一个），保存在上位机配置里。
> 换电脑、清空配置或删除 `mlight.bluetooth_token` 后，需要长按灯的蓝牙键 3 秒清除归属再重新认领。

---

## 4. 命令

命令语法、颜色、模式与有线款完全一致，详见
[`MLight-serial-protocol.md`](MLight-serial-protocol.md)。摘要：

```
OFF
RED_ON | YELLOW_ON | GREEN_ON | CYAN_ON | BLUE_ON | PURPLE_ON | WHITE_ON
<COLOR>_OFF | <COLOR>_BLINK | <COLOR>_BREATH
BRIGHTNESS_<0..100>
```

差异：

1. **七色**：`FW_VERSION ≥ 13` 且 `COLOR_CAP=7` 时支持 `CYAN` / `BLUE` / `PURPLE` /
   `WHITE`；`COLOR_CAP=3` 的老固件只认 `RED` / `YELLOW` / `GREEN`。
2. **组合命令**：与有线款一样，`A_ON+B_ON` 由主机展开成多条逐条发送；三灯珠机型可以
   多色并存，单灯珠机型（`1007`）只保留最后一条动画命令。
3. **时序**：切换状态前先 `OFF`，等 350 ms；组合命令之间 300 ms。蓝牙链路更慢，
   带响应写时每条分片后还要留 ~10 ms，重复下发同样会重置呼吸相位。
4. **可读回**：蓝牙款会回 `OK` / `ERR` / `STATUS`，但灯光命令本身没有逐条 ACK；
   链路是否健康仍靠写失败与 Notify 流是否结束判断。
5. **`_BLINK` 是有限时长动画**：1005 固件收到 `X_BLINK` 后只闪一段（现场观察约十来秒）就
   停下；厂商上位机因此在**自动**灯效里会在 `X_BLINK` 之后补一条 `X_ON`
   （`bluetooth-ws2812-1005` / `series-ws2812-1006` 专属逻辑），手动预览则只发 `X_BLINK`。
   AgentBeacon 的处理：
   * 「需要关注」用 `YELLOW_ON`（橙色常亮），与产品文案一致，能持续整个手动覆盖时长；
   * 「错误」不用固件 `_BLINK`：主机先发 `RED_ON`，然后每 **500 ms** 交替发
     `RED_OFF` / `RED_ON`，由 actor 在灯效持续期间循环。这样没有依赖固件动画时长的
     暗场空档，手动覆盖 30 秒、持续的错误状态都能一直闪下去。

---

## 5. 与上位机的对应关系

| 上位机行为 | 说明 |
| --- | --- |
| 连接前扫描 | 只认广播名 `MLight-1005-*` / `MLight-1007-*`；设备连接后停止广播 |
| 记住设备 | 按 `BLE_MAC`（协议身份）与系统配对记录双重匹配 |
| 手动断开 | 停止 BLE 链路；USB 在线时优先走 USB |
| 断链 | Notify 流结束或写入失败即视为掉线，退避后重连并重放当前灯效 |
| 固件信息 | `FW_VERSION`、`BLE_NAME` 来自身份行 |

AgentBeacon 的实现：

* 传输层：`crates/agent-beacon-lights/src/ble.rs`（`BleModel::Mlight`）；
* 协议常量与身份解析：`crates/agent-beacon-lights/src/mlight.rs`；
* 令牌：配置项 `mlight.bluetooth_token`（32 位十六进制，首次使用时自动生成并落盘）；
* profile：`MLight-1005-*` → `mlight-3led`，`MLight-1007-*` → `mlight-single`；
* 也可以在 `devices` 里显式绑定：`{ "port": "ble:AA:BB:CC:DD:EE:FF", "profile": "mlight-3led" }`。

---

## 6. 已知限制与待验证项

| 项 | 说明 / 验证方法 |
| --- | --- |
| 令牌不可读回 | 设备不告诉主机当前主人是谁；只能靠 `ERR BLE_OWNER` 判断 |
| 1007 的 LED 语义 | 文档按「三颗串联同色」处理（只发最后一条动画命令），待真机确认 |
| 分片大小 | 厂商固定 20 字节；AgentBeacon 对 MLight 蓝牙款同样固定 20 字节 |
| Write 类型 | 特征支持无响应写时优先用无响应写；部分适配器可能要求带响应写 |
| 加密配对 | 系统层配对失败时厂商会提示「需要加密配对」；协议本身不要求输入 PIN |
| 长按蓝牙键 3 秒 | 说明书原文「长按 3 秒重置蓝牙」，蓝灯闪烁后回控制页重新连接；本文按此描述实现提示 |
| 首次连接的系统配对 | 说明书要求「首次连接按系统提示允许蓝牙权限或配对」；拒绝后会出现加密/权限类错误 |
