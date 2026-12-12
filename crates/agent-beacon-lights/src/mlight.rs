//! MLight 的 ASCII 文本行协议。
//!
//! 有线款（1003 / 1006 / 1007）走 USB CDC，只能写不能读；蓝牙款（1005 / 1007）
//! 走一套自定义 GATT 服务，命令相同，但先要用 `STATUS` 读设备身份，再用
//! `BLE_CLAIM_<token>` / `BLE_AUTH_<token>` 完成归属校验。

use agent_beacon_core::Effect;
use uuid::Uuid;

use crate::{CommandPlan, PlannedCommand};

const PRELUDE_MS: u64 = 350;
const COMPOSITE_GAP_MS: u64 = 300;
const SINGLE_PRELUDE_MS: u64 = 80;

/// MLight 固件的 `_BLINK` 是一段有限时长动画（实测 2–10 秒就停），靠重发
/// `RED_BLINK` 续命会在动画结束与下一次重发之间留下 2–3 秒的黑暗空档。
/// 所以告警闪烁改由主机侧驱动：每 500 ms 交替发 `RED_ON` / `RED_OFF`。
pub const ALERT_BLINK_PHASE_MS: u64 = 500;

// ── 蓝牙款（MLight-1005 / MLight-1007）的链路参数 ──────────────────────────

/// 蓝牙款的私有 GATT 服务（1005 / 1007 共用）。
pub const BLE_SERVICE: Uuid = Uuid::from_u128(0x8f2d1007_7e8f_4e45_9a54_a804eb761600);
/// 主机 → 灯（Write / Write Without Response）。
pub const BLE_RX: Uuid = Uuid::from_u128(0x8f2d2007_7e8f_4e45_9a54_a804eb761600);
/// 灯 → 主机（Notify）。
pub const BLE_TX: Uuid = Uuid::from_u128(0x8f2d3007_7e8f_4e45_9a54_a804eb761600);

/// 广播名 / 本地名前缀；厂商固件用 `MLight-1005-XXXX`、`MLight-1007-XXXX`。
pub const BLE_NAME_PREFIXES: [&str; 2] = ["mlight-1005-", "mlight-1007-"];
/// 归属令牌固定 32 个大写十六进制字符（厂商用 GUID 的 `N` 格式）。
pub const BLE_TOKEN_LEN: usize = 32;

/// 身份查询（`STATUS`）等待时间；厂商 Windows 版同样给 5 s。
pub const BLE_IDENTITY_TIMEOUT_MS: u64 = 5_000;
/// 归属校验（`BLE_CLAIM_` / `BLE_AUTH_`）等待时间。
pub const BLE_AUTH_TIMEOUT_MS: u64 = 5_000;

/// 广播名是否是 MLight 蓝牙款。
///
/// 固件名形如 `MLight-1005-3F2A`，大小写不敏感；只看前缀，后缀可能被系统截断。
pub fn is_bluetooth_name(name: &str) -> bool {
    let lowered = name.trim().to_lowercase();
    BLE_NAME_PREFIXES
        .iter()
        .any(|prefix| lowered.starts_with(prefix))
}

/// 蓝牙款的身份行（`STATUS` 的应答）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MlightStatus {
    /// 固件型号标识，例如 `1005-ESP32C3-1`、`1007-ESP32C3-1`。
    pub model: String,
    pub firmware: Option<u32>,
    /// 设备自报的 BLE MAC（`BLE_MAC`）。
    pub mac: String,
    /// 广播名（`BLE_NAME`），可能为空。
    pub name: String,
    pub seven_colors: bool,
    pub sound: bool,
    /// 灯是否处于配对（可认领）状态。
    pub pairing: bool,
    pub bluetooth_enabled: bool,
    pub powered: bool,
    pub raw: String,
}

impl MlightStatus {
    /// 单灯珠（`series-ws2812-1007`）只能显示一种颜色，组合命令要按单灯处理。
    pub fn is_single_led(&self) -> bool {
        self.model.starts_with("1007-") || self.model.starts_with("1006-")
    }
}

/// 解析一行设备身份；不是 MLight 身份行时返回 `None`。
///
/// 只认含有型号标识（`1005-ESP32C3-1` / `1007-ESP32C3-1`）且 `RMT=READY`、
/// `BLE_MAC` 合法的行 —— 与厂商上位机保持一致，避免把 `ERR …` 当成身份。
pub fn parse_status(line: &str) -> Option<MlightStatus> {
    let line = line.trim();
    if line.is_empty() || line.len() > 8192 {
        return None;
    }
    if line.to_ascii_uppercase().starts_with("ERR") {
        return None;
    }

    let mut model: Option<&str> = None;
    let mut fields: Vec<(&str, &str)> = Vec::new();
    for token in line.split_whitespace() {
        // 型号标识：`1005-ESP32C3-1`、`1007-ESP32C6-1` …；固件升级换芯片时仍能识别。
        let looks_like_model =
            token.starts_with("100") && token.contains("-ESP32C") && token.ends_with("-1");
        if looks_like_model && model.is_none() {
            model = Some(token);
            continue;
        }
        if let Some((key, value)) = token.split_once('=') {
            fields.push((key, value));
        }
    }
    let model = model?;
    let field = |name: &str| {
        fields
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| *value)
            .unwrap_or("")
    };

    if !field("RMT").eq_ignore_ascii_case("READY") {
        return None;
    }
    let mac = field("BLE_MAC").to_ascii_uppercase();
    if !valid_mac(&mac) || mac == "00:00:00:00:00:00" || mac == "FF:FF:FF:FF:FF:FF" {
        return None;
    }

    Some(MlightStatus {
        model: model.to_string(),
        firmware: field("FW_VERSION").parse().ok(),
        mac,
        name: field("BLE_NAME").to_string(),
        seven_colors: field("COLOR_CAP") == "7",
        sound: field("SOUND_CAP") == "10",
        pairing: field("BLE_PAIRING") == "1",
        bluetooth_enabled: field("BLE_ENABLED") == "1",
        powered: field("POWER").eq_ignore_ascii_case("ON"),
        raw: line.to_string(),
    })
}

fn valid_mac(value: &str) -> bool {
    let parts: Vec<&str> = value.split(':').collect();
    parts.len() == 6
        && parts
            .iter()
            .all(|part| part.len() == 2 && part.chars().all(|c| c.is_ascii_hexdigit()))
}

/// 归属令牌：32 个大写十六进制字符。
pub fn new_bluetooth_token() -> String {
    let mut bytes = [0u8; 16];
    if getrandom::fill(&mut bytes).is_err() {
        // 极端环境下没有系统随机源：退化成时间 + 进程号 + 地址，仍保证 32 位十六进制。
        // 对一盏需要物理靠近才能连接的灯来说足够，且不会阻塞启动。
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or_default();
        let pid = u128::from(std::process::id());
        let local = &now as *const u128 as u128;
        let seed = now ^ (pid << 64) ^ local.rotate_left(17);
        bytes.copy_from_slice(&seed.to_le_bytes());
    }
    bytes.iter().map(|byte| format!("{byte:02X}")).collect()
}

/// 首次认领：设备把令牌记为自己的主人。
pub fn claim_command(token: &str) -> String {
    format!("BLE_CLAIM_{token}")
}

/// 已认领后的身份校验。
pub fn auth_command(token: &str) -> String {
    format!("BLE_AUTH_{token}")
}

/// 需要主机周期性重放的灯效。
///
/// 目前只有 `alert`（红色闪烁）需要：固件的 `_BLINK` 会自己停，且停止时间不固定，
/// 重发会在中间留下黑暗空档。这里改由主机侧驱动闪烁：交替 `RED_OFF` / `RED_ON`，
/// 每步 500 ms，actor 在灯效持续期间循环发送。
pub fn repeat_steps(effect: Effect) -> Option<Vec<crate::RepeatStep>> {
    if effect != Effect::Alert {
        return None;
    }
    Some(vec![
        crate::RepeatStep {
            bytes: encode("RED_OFF").expect("内置命令必须通过白名单"),
            delay_ms: ALERT_BLINK_PHASE_MS,
        },
        crate::RepeatStep {
            bytes: encode("RED_ON").expect("内置命令必须通过白名单"),
            delay_ms: ALERT_BLINK_PHASE_MS,
        },
    ])
}

/// 主机侧白名单：只允许协议文档列出的命令。
pub fn validate_command(command: &str) -> bool {
    if command == "OFF" {
        return true;
    }
    if let Some(level) = command.strip_prefix("BRIGHTNESS_") {
        return level
            .parse::<u8>()
            .map(|value| value <= 100)
            .unwrap_or(false);
    }
    let Some((color, mode)) = command.split_once('_') else {
        return false;
    };
    matches!(color, "RED" | "YELLOW" | "GREEN") && matches!(mode, "ON" | "OFF" | "BLINK" | "BREATH")
}

/// 把一条命令编码为 `LF` 结尾的 ASCII；非法命令返回 `None`。
pub fn encode(command: &str) -> Option<Vec<u8>> {
    if !validate_command(command) {
        return None;
    }
    let mut bytes = command.as_bytes().to_vec();
    bytes.push(b'\n');
    Some(bytes)
}

pub fn brightness_command(level: u8) -> Vec<u8> {
    let level = level.min(100);
    format!("BRIGHTNESS_{level}\n").into_bytes()
}

fn command(label: &str, delay_ms: u64) -> PlannedCommand {
    PlannedCommand {
        delay_ms,
        bytes: encode(label).expect("内置命令必须通过白名单"),
        label: label.to_string(),
    }
}

fn profile_name(three_led: bool) -> &'static str {
    if three_led {
        "mlight-3led"
    } else {
        "mlight-single"
    }
}

fn targets(effect: Effect, three_led: bool) -> Vec<&'static str> {
    match effect {
        Effect::Off => Vec::new(),
        Effect::Calm => vec!["GREEN_ON"],
        // 产品语义（控制台文案）是“橙色常亮”；用 `_BLINK` 在 1005 固件上是
        // 一段有限时长的闪烁，手动覆盖还没到时长就先停了（实测约十来秒）。
        Effect::Attention => vec!["YELLOW_ON"],
        // 红色闪烁由 actor 侧循环切 `RED_ON` / `RED_OFF`（见 `repeat_steps`），
        // 不依赖固件 `_BLINK` 的有限动画。
        Effect::Alert => vec!["RED_ON"],
        Effect::Busy if three_led => vec!["GREEN_ON", "YELLOW_BREATH"],
        Effect::Busy => vec!["YELLOW_ON", "YELLOW_BREATH"],
    }
}

fn target_delay(effect: Effect, three_led: bool, index: usize) -> u64 {
    if index == 0 {
        COMPOSITE_GAP_MS
    } else if !three_led && effect == Effect::Busy && index == 1 {
        SINGLE_PRELUDE_MS
    } else {
        COMPOSITE_GAP_MS
    }
}

/// 语义灯效 → MLight 命令计划。
///
/// 每次切换都以 `OFF` 清场，等待 350ms 再发新命令；组合命令间隔 300ms。
pub fn plan(effect: Effect, three_led: bool) -> CommandPlan {
    let profile = profile_name(three_led);
    let dedupe_key = format!("{profile}:{}", effect.as_str());

    if effect == Effect::Off {
        return CommandPlan {
            dedupe_key,
            commands: vec![command("OFF", 0)],
        };
    }

    let mut commands = vec![command("OFF", 0)];
    for (index, target) in targets(effect, three_led).iter().enumerate() {
        let delay = if index == 0 {
            PRELUDE_MS
        } else if !three_led && effect == Effect::Busy && index == 1 {
            SINGLE_PRELUDE_MS
        } else {
            COMPOSITE_GAP_MS
        };
        commands.push(command(target, delay));
    }

    CommandPlan {
        dedupe_key,
        commands,
    }
}

/// 仅重放当前灯效状态，不带 `OFF` 清场。
///
/// 用于亮度调整：先下发 `BRIGHTNESS_n`，再重放当前状态，避免灯效被重置或闪烁。
pub fn replay(effect: Effect, three_led: bool) -> CommandPlan {
    let profile = profile_name(three_led);
    let dedupe_key = format!("{profile}:{}:replay", effect.as_str());
    let mut commands = Vec::new();
    for (index, target) in targets(effect, three_led).iter().enumerate() {
        commands.push(command(target, target_delay(effect, three_led, index)));
    }
    CommandPlan {
        dedupe_key,
        commands,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whitelist_matches_protocol() {
        for valid in [
            "OFF",
            "RED_ON",
            "YELLOW_BREATH",
            "GREEN_BLINK",
            "BRIGHTNESS_0",
            "BRIGHTNESS_100",
        ] {
            assert!(validate_command(valid), "{valid} 应通过");
            assert!(encode(valid).unwrap().ends_with(b"\n"));
        }
        for invalid in [
            "FOO",
            "BLUE_ON",
            "RED_",
            "BRIGHTNESS_101",
            "red_on",
            "RED_ON\r",
        ] {
            assert!(!validate_command(invalid), "{invalid} 不应通过");
            assert!(encode(invalid).is_none());
        }
    }

    #[test]
    fn replay_keeps_current_state_without_off() {
        let plan = replay(Effect::Busy, true);
        let labels: Vec<&str> = plan.commands.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(labels, vec!["GREEN_ON", "YELLOW_BREATH"]);
        assert!(plan.commands.iter().all(|c| c.label != "OFF"));
        assert_eq!(plan.commands[0].delay_ms, COMPOSITE_GAP_MS);

        let off = replay(Effect::Off, true);
        assert!(off.commands.is_empty());
    }

    #[test]
    fn brightness_uses_lf_only() {
        assert_eq!(brightness_command(60), b"BRIGHTNESS_60\n".to_vec());
        assert_eq!(brightness_command(255), b"BRIGHTNESS_100\n".to_vec());
    }

    #[test]
    fn attention_is_steady_orange() {
        for three_led in [true, false] {
            let plan = plan(Effect::Attention, three_led);
            let labels: Vec<_> = plan.commands.iter().map(|c| c.label.as_str()).collect();
            assert_eq!(labels, ["OFF", "YELLOW_ON"]);
            // 控制台把 attention 描述为“橙色常亮”；`_BLINK` 在 1005 固件上是有限时长，
            // 手动覆盖还没到设定时长就会先停。
            assert!(plan.commands.iter().all(|c| !c.label.ends_with("_BLINK")));
        }
    }

    #[test]
    fn alert_blink_is_driven_by_the_host() {
        // 固件 `_BLINK` 会自己停且时间不固定，重发会留下暗场；改为主机交替开关。
        let steps = repeat_steps(Effect::Alert).expect("alert 需要主机闪烁");
        let labels: Vec<String> = steps
            .iter()
            .map(|step| String::from_utf8(step.bytes.clone()).unwrap())
            .collect();
        assert_eq!(labels, ["RED_OFF\n", "RED_ON\n"]);
        assert!(steps
            .iter()
            .all(|step| step.delay_ms == ALERT_BLINK_PHASE_MS));
        assert!(
            (200..=1_000).contains(&ALERT_BLINK_PHASE_MS),
            "闪烁节奏要肉眼可见"
        );

        for effect in [Effect::Off, Effect::Calm, Effect::Busy, Effect::Attention] {
            assert!(repeat_steps(effect).is_none(), "{effect:?} 不需要主机闪烁");
        }
    }

    #[test]
    fn alert_plan_starts_with_steady_red_for_the_host_to_toggle() {
        let plan = plan(Effect::Alert, true);
        let labels: Vec<&str> = plan.commands.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(labels, ["OFF", "RED_ON"]);
        assert!(plan.commands.iter().all(|c| !c.label.ends_with("_BLINK")));
    }

    #[test]
    fn three_led_busy_is_composite() {
        let plan = plan(Effect::Busy, true);
        let labels: Vec<_> = plan.commands.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(labels, ["OFF", "GREEN_ON", "YELLOW_BREATH"]);
        let delays: Vec<_> = plan.commands.iter().map(|c| c.delay_ms).collect();
        assert_eq!(delays, [0, 350, 300]);
        assert_eq!(plan.dedupe_key, "mlight-3led:busy");
    }

    #[test]
    fn single_led_busy_keeps_only_last_animation() {
        let plan = plan(Effect::Busy, false);
        let labels: Vec<_> = plan.commands.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(labels, ["OFF", "YELLOW_ON", "YELLOW_BREATH"]);
        let delays: Vec<_> = plan.commands.iter().map(|c| c.delay_ms).collect();
        assert_eq!(delays, [0, 350, 80]);
    }

    #[test]
    fn off_is_a_single_command() {
        let plan = plan(Effect::Off, true);
        assert_eq!(plan.commands.len(), 1);
        assert_eq!(plan.commands[0].bytes, b"OFF\n".to_vec());
    }

    const STATUS_1005: &str = concat!(
        "STATUS 1005-ESP32C3-1 LED_PIN=4 LEDS=3 BUZZER_PIN=3 RMT=READY ",
        "BLE_MAC=AA:BB:CC:DD:EE:01 FW_VERSION=13 COLOR_CAP=7 SOUND_CAP=10 ",
        "BLE_PAIRING=1 BLE_ENABLED=1 POWER=ON BLE_NAME=MLight-1005-EE01"
    );

    #[test]
    fn parses_the_bluetooth_identity_line() {
        let status = parse_status(STATUS_1005).expect("应当识别为 MLight 身份");
        assert_eq!(status.model, "1005-ESP32C3-1");
        assert_eq!(status.mac, "AA:BB:CC:DD:EE:01");
        assert_eq!(status.firmware, Some(13));
        assert_eq!(status.name, "MLight-1005-EE01");
        assert!(status.seven_colors);
        assert!(status.sound);
        assert!(status.pairing);
        assert!(status.bluetooth_enabled);
        assert!(status.powered);
        assert!(!status.is_single_led());
    }

    #[test]
    fn rejects_non_identity_lines() {
        let line = STATUS_1005.to_string();
        for bad in [
            "".to_string(),
            "OK BLE_CLAIM".to_string(),
            "ERR BLE_OWNER".to_string(),
            line.replace("RMT=READY", "RMT=BUSY"),
            line.replace("AA:BB:CC:DD:EE:01", "00:00:00:00:00:00"),
            line.replace("1005-ESP32C3-1", "1008-MATRIX-1"),
            "STATUS 1005-ESP32C3-1 RMT=READY BLE_MAC=ZZ:BB:CC:DD:EE:01".to_string(),
        ] {
            assert!(parse_status(&bad).is_none(), "不应识别：{bad}");
        }
    }

    #[test]
    fn one_thousand_and_seven_is_single_led() {
        let line = concat!(
            "STATUS 1007-ESP32C3-1 LED_PIN=28 LEDS=3 BUZZER_PIN=27 RMT=READY ",
            "BLE_MAC=AA:BB:CC:DD:EE:02 FW_VERSION=2 COLOR_CAP=7 SOUND_CAP=10 ",
            "BLE_PAIRING=0 BLE_ENABLED=1 POWER=ON BLE_NAME=MLight-1007-EE02"
        );
        let status = parse_status(line).expect("1007 也是 MLight");
        assert!(status.is_single_led());
        assert!(!status.pairing);
    }

    #[test]
    fn recognises_bluetooth_names() {
        assert!(is_bluetooth_name("MLight-1005-3F2A"));
        assert!(is_bluetooth_name("mlight-1007-1a2b"));
        assert!(!is_bluetooth_name("MLight-1005"));
        assert!(!is_bluetooth_name("MLight"));
        assert!(!is_bluetooth_name("AgentCore-Light-BLE"));
    }

    #[test]
    fn token_is_thirty_two_uppercase_hex_characters() {
        let token = new_bluetooth_token();
        assert_eq!(token.len(), BLE_TOKEN_LEN);
        assert!(token.chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(token, token.to_uppercase());
        assert_ne!(token, new_bluetooth_token(), "每次生成的令牌应不同");
        assert_eq!(claim_command(&token), format!("BLE_CLAIM_{token}"));
        assert_eq!(auth_command(&token), format!("BLE_AUTH_{token}"));
    }
}
