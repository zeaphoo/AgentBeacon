//! 蓝牙状态灯链路：AgentCore-Light 的 BLE（Nordic UART Service）与 MLight 蓝牙款。
//!
//! AgentCore 用 NUS 暴露同一套文本行协议：
//!
//! | 用途 | UUID |
//! | --- | --- |
//! | Service | `6e400001-b5a3-f393-e0a9-e50e24dcca9e` |
//! | RX（主机 → 设备，Write） | `6e400002-b5a3-f393-e0a9-e50e24dcca9e` |
//! | TX（设备 → 主机，Notify） | `6e400003-b5a3-f393-e0a9-e50e24dcca9e` |
//!
//! MLight 蓝牙款（`MLight-1005-*` / `MLight-1007-*`）用私有服务，命令语法相同，
//! 但连上后必须先读 `STATUS` 身份、再用 `BLE_CLAIM_<token>` / `BLE_AUTH_<token>`
//! 完成归属校验（细节见 [`crate::mlight`] 与 `docs/MLight-ble-protocol.md`）：
//!
//! | 用途 | UUID |
//! | --- | --- |
//! | Service | `8f2d1007-7e8f-4e45-9a54-a804eb761600` |
//! | RX（主机 → 设备，Write） | `8f2d2007-7e8f-4e45-9a54-a804eb761600` |
//! | TX（设备 → 主机，Notify） | `8f2d3007-7e8f-4e45-9a54-a804eb761600` |
//!
//! 与串口的两点差异：
//!
//! * AgentCore 的 BLE 不做 `HELLO` 握手，连上直接发命令（设备只回 `STATUS:` / `CHG:` 等上报）；
//!   MLight 蓝牙款则先 `STATUS` 读身份、再做 `BLE_CLAIM_` / `BLE_AUTH_` 归属校验；
//! * 写入要分片：AgentCore 按 `MTU-3`，MLight 与厂商实现一致固定 20 字节；
//!   不支持无响应写时降级为带响应写。
//!
//! `Transport` 是同步 trait，而 btleplug 是 async，因此这里把连接与读写放进一个
//! 专用后台线程里跑（自带 current-thread runtime），调用方通过 channel 交互：
//! 这样既不用在 actor 的 async 任务里 `block_on`（会 panic），也不会把 BLE 的
//! 通知流拖进主 runtime。
//!
//! 注意：设备插着 USB 时**不广播**，所以用 BLE 必须先拔掉 USB（协议文档 §2.3）。

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use btleplug::api::{
    Central, CharPropFlags, Characteristic, Manager as _, Peripheral as _, ScanFilter,
    ValueNotification, WriteType,
};
use btleplug::platform::{Adapter, Manager, Peripheral};
use futures_util::{Stream, StreamExt as _};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};
use uuid::Uuid;

use agent_beacon_core::DeviceProfile;

use crate::mlight;
use crate::transport::{split_lines, Transport};

pub const NUS_SERVICE: Uuid = Uuid::from_u128(0x6e400001_b5a3_f393_e0a9_e50e24dcca9e);
pub const NUS_RX: Uuid = Uuid::from_u128(0x6e400002_b5a3_f393_e0a9_e50e24dcca9e);
pub const NUS_TX: Uuid = Uuid::from_u128(0x6e400003_b5a3_f393_e0a9_e50e24dcca9e);

/// 蓝牙灯家族：两套完全不同的 GATT 服务。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BleModel {
    /// AgentCore-Light / Halo：Nordic UART Service。
    AgentCore,
    /// MLight 蓝牙款（`MLight-1005-*` / `MLight-1007-*`）：私有服务 + 归属校验。
    Mlight,
}

impl BleModel {
    pub fn protocol(self) -> BleProtocol {
        match self {
            BleModel::AgentCore => BleProtocol {
                model: self,
                service: NUS_SERVICE,
                rx: NUS_RX,
                tx: NUS_TX,
                handshake: BleHandshake::None,
            },
            BleModel::Mlight => BleProtocol {
                model: self,
                service: mlight::BLE_SERVICE,
                rx: mlight::BLE_RX,
                tx: mlight::BLE_TX,
                handshake: BleHandshake::None,
            },
        }
    }

    /// 这个型号下广播名对应的设备 profile；认不出名字时用该家族的代表型号。
    pub fn profile(self, name: Option<&str>) -> DeviceProfile {
        match self {
            BleModel::AgentCore => name
                .and_then(profile_for_name)
                .unwrap_or(DeviceProfile::AgentCore),
            BleModel::Mlight => name
                .and_then(mlight_profile_for_name)
                .unwrap_or(DeviceProfile::Mlight3Led),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            BleModel::AgentCore => "agentcore",
            BleModel::Mlight => "mlight",
        }
    }
}

/// 一套 GATT 服务的参数与连上后的握手方式。
#[derive(Debug, Clone)]
pub struct BleProtocol {
    pub model: BleModel,
    pub service: Uuid,
    pub rx: Uuid,
    pub tx: Uuid,
    handshake: BleHandshake,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum BleHandshake {
    /// 连上就能发命令（AgentCore）。
    None,
    /// 先 `STATUS` 读身份，再 `BLE_CLAIM_` / `BLE_AUTH_`（MLight 蓝牙款）。
    Mlight { token: String },
}

impl BleProtocol {
    fn mlight(token: &str) -> Self {
        Self {
            handshake: BleHandshake::Mlight {
                token: token.to_string(),
            },
            ..BleModel::Mlight.protocol()
        }
    }
}

/// AgentCore-Light 广播名 / 本地名前缀；改名后仍是这个前缀（`SET_BT_NAME` 限制）。
pub const LIGHT_NAME_PREFIX: &str = "agentcore-light";
/// AgentCore-Halo 的广播名 / 本地名前缀（固件校验规则，见 `valid_bluetooth_name`）。
pub const HALO_NAME_PREFIX: &str = "agentcore-halo";
/// 兼容旧代码：默认按 AgentCore-Light 前缀处理。
pub const NAME_PREFIX: &str = LIGHT_NAME_PREFIX;
/// 经典蓝牙 Serial Port Profile：同一台设备的经典那条记录用这个服务，只能走 SPP。
pub const SPP_SERVICE: Uuid = Uuid::from_u128(0x0000_1101_0000_1000_8000_0080_5f9b_34fb);
/// 默认 MTU 分片大小（协议文档 §2.3）。
const DEFAULT_CHUNK: usize = 20;
const SCAN_TIMEOUT: Duration = Duration::from_secs(10);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const WRITE_TIMEOUT: Duration = Duration::from_secs(5);
/// 一次连接 + 身份查询 + 归属校验的总预算（扫描另算）。
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(20);
/// 同一条通知在 BlueZ 上会来两次，这个窗口内的重复行丢掉。
const DUPLICATE_WINDOW: Duration = Duration::from_millis(300);

/// 扫描到的一台蓝牙灯。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BleDiscovery {
    /// 形如 `aa:bb:cc:dd:ee:ff`；BLE 地址与经典蓝牙 SPP 地址不同（协议文档 §2.3）。
    pub address: String,
    pub name: Option<String>,
    /// 属于哪一套 GATT 服务（决定握手方式与 profile）。
    pub model: BleModel,
}

impl BleDiscovery {
    /// 设备 id：`ble:<address>`，与串口的 `serial:`/`port:` 命名区分开。
    pub fn device_id(&self) -> String {
        format!("ble:{}", self.address.to_lowercase())
    }

    /// 广播名对应的 profile（MLight 1007 是单灯珠，1005 是三灯珠）。
    pub fn profile(&self) -> DeviceProfile {
        self.model.profile(self.name.as_deref())
    }
}

pub fn name_matches(name: &str) -> bool {
    let name = name.to_lowercase();
    name.starts_with(LIGHT_NAME_PREFIX) || name.starts_with(HALO_NAME_PREFIX)
}

/// 按广播名判断是哪个型号；名字不属于 AgentCore 系列时返回 `None`。
///
/// Halo 与 Light 共用同一套文本行协议，但在界面/外观上是两种设备。
pub fn profile_for_name(name: &str) -> Option<DeviceProfile> {
    let name = name.to_lowercase();
    if name.starts_with(HALO_NAME_PREFIX) {
        Some(DeviceProfile::AgentCoreHalo)
    } else if name.starts_with(LIGHT_NAME_PREFIX) {
        Some(DeviceProfile::AgentCore)
    } else {
        None
    }
}

/// 按广播名判断 MLight 蓝牙款的型号：1007 是单灯珠（三颗串联同色），1005 是三灯珠。
pub fn mlight_profile_for_name(name: &str) -> Option<DeviceProfile> {
    let name = name.trim().to_lowercase();
    if name.starts_with("mlight-1007-") || name.starts_with("mlight-1006-") {
        Some(DeviceProfile::MlightSingle)
    } else if name.starts_with("mlight-1005-") {
        Some(DeviceProfile::Mlight3Led)
    } else {
        None
    }
}

/// 名字是否属于某一套 BLE 协议。
pub fn name_matches_model(name: &str, model: BleModel) -> bool {
    match model {
        BleModel::AgentCore => name_matches(name),
        BleModel::Mlight => mlight::is_bluetooth_name(name),
    }
}

/// 是不是一条可用的 BLE（NUS）链路。
///
/// 实测同一台设备会广播两条记录：经典蓝牙那条名字正好是 `AgentCore-Light`（无后缀），
/// BLE(NUS) 那条是 `AgentCore-Light-<suffix>`。经典记录连上也拿不到 NUS 特征，
/// 所以「名字完全等于 AgentCore-Light 且没广播 NUS service」的要跳过。
pub fn looks_like_ble(name: Option<&str>, advertises_nus: bool) -> bool {
    if advertises_nus {
        return true;
    }
    let Some(name) = name else {
        return false;
    };
    let trimmed = name.trim();
    if trimmed.eq_ignore_ascii_case("AgentCore-Light")
        || trimmed.eq_ignore_ascii_case("AgentCore-Halo")
    {
        return false;
    }
    name_matches(name)
}

/// BlueZ 里**已经有记录**的链路：不需要设备广播、也不需要扫描。
///
/// 这是「设备已经连上/配对过就扫不到」那个缺口的正解：设备不广播，但 BlueZ 的
/// `Device1` 对象一直在，`Adapter::peripherals()` 能直接列出来（Linux 后端就是
/// `get_devices_on_adapter`，返回该适配器上的全部设备，含经典蓝牙设备）。
///
/// macOS / Windows 上系统只把「本次发现过的」设备交给应用程序，这个函数通常返回空，
/// 调用方应当退回广播扫描。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KnownLink {
    /// 带 NUS 服务的 LE 设备：直接连 GATT。
    Ble(BleDiscovery),
    /// 经典蓝牙 + Serial Port 服务的设备：只能走 SPP（RFCOMM）。
    Spp {
        address: String,
        name: Option<String>,
    },
}

impl KnownLink {
    /// 设备 id，与广播扫描保持一致（`ble:<address>` / `spp:<address>`）。
    pub fn device_id(&self) -> String {
        match self {
            Self::Ble(discovery) => discovery.device_id(),
            Self::Spp { address, .. } => format!("spp:{}", address.to_lowercase()),
        }
    }

    /// 传输层用的 port：`ble:<address>` 或 `spp:<address>`。
    pub fn port(&self) -> String {
        self.device_id()
    }

    pub fn address(&self) -> &str {
        match self {
            Self::Ble(discovery) => &discovery.address,
            Self::Spp { address, .. } => address,
        }
    }

    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Ble(discovery) => discovery.name.as_deref(),
            Self::Spp { name, .. } => name.as_deref(),
        }
    }

    /// 这条记录属于哪套 BLE 服务（SPP 记录固定按 AgentCore 处理）。
    pub fn model(&self) -> BleModel {
        match self {
            Self::Ble(discovery) => discovery.model,
            Self::Spp { .. } => BleModel::AgentCore,
        }
    }

    /// 这条记录对应的设备 profile。
    pub fn profile(&self) -> DeviceProfile {
        match self {
            Self::Ble(discovery) => discovery.profile(),
            Self::Spp { .. } => self
                .name()
                .and_then(profile_for_name)
                .unwrap_or(DeviceProfile::AgentCore),
        }
    }
}

/// 列出 BlueZ 已知的蓝牙灯链路（不扫描、不需要广播）。
pub fn known_links() -> Result<Vec<KnownLink>, String> {
    let runtime = runtime()?;
    runtime.block_on(async move {
        let adapter = first_adapter().await?;
        let peripherals = adapter
            .peripherals()
            .await
            .map_err(|error| format!("failed to list known Bluetooth devices: {error}"))?;
        let mut found = Vec::new();
        for peripheral in peripherals {
            let Some(properties) = peripheral.properties().await.ok().flatten() else {
                continue;
            };
            let name = properties
                .local_name
                .clone()
                .or_else(|| properties.advertisement_name.clone())
                .filter(|name| !name.trim().is_empty());
            let address = peripheral.address().to_string();
            let advertises_nus = properties.services.contains(&NUS_SERVICE);
            let advertises_mlight = properties.services.contains(&mlight::BLE_SERVICE);
            let advertises_spp = properties.services.contains(&SPP_SERVICE);
            if advertises_nus {
                found.push(KnownLink::Ble(BleDiscovery {
                    address,
                    name,
                    model: BleModel::AgentCore,
                }));
                continue;
            }
            if advertises_mlight || name.as_deref().is_some_and(mlight::is_bluetooth_name) {
                found.push(KnownLink::Ble(BleDiscovery {
                    address,
                    name,
                    model: BleModel::Mlight,
                }));
                continue;
            }
            // 经典蓝牙那条：名字恰好是 `AgentCore-Light`（或带 SPP 服务）。
            let classic = advertises_spp
                || name
                    .as_deref()
                    .is_some_and(|name| name.trim().eq_ignore_ascii_case("AgentCore-Light"));
            if classic && name.as_deref().is_some_and(name_matches) {
                found.push(KnownLink::Spp { address, name });
            }
        }
        found.sort_by_key(|link| link.device_id());
        found.dedup_by(|left, right| left.device_id() == right.device_id());
        Ok(found)
    })
}

/// 扫描一次广播，返回所有能识别的蓝牙灯（AgentCore 按名字/NUS，MLight 按名字/服务）。
///
/// 需要拔掉 USB：插着线时设备不广播，扫不到是正常的。
pub fn scan(timeout: Duration) -> Result<Vec<BleDiscovery>, String> {
    let runtime = runtime()?;
    runtime.block_on(async move {
        let adapter = first_adapter().await?;
        adapter
            .start_scan(ScanFilter::default())
            .await
            .map_err(|error| format!("failed to start BLE scan: {error}"))?;
        tokio::time::sleep(timeout).await;
        let peripherals = adapter
            .peripherals()
            .await
            .map_err(|error| format!("failed to list BLE peripherals: {error}"))?;
        let _ = adapter.stop_scan().await;

        let mut found = Vec::new();
        for peripheral in peripherals {
            let properties = peripheral.properties().await.ok().flatten();
            let name = properties
                .as_ref()
                .and_then(|properties| {
                    properties
                        .local_name
                        .clone()
                        .or_else(|| properties.advertisement_name.clone())
                })
                .filter(|name| !name.trim().is_empty());
            let services = properties.as_ref().map(|properties| &properties.services);
            let address = peripheral.address().to_string();

            let advertises_nus = services.is_some_and(|services| services.contains(&NUS_SERVICE));
            if looks_like_ble(name.as_deref(), advertises_nus) {
                found.push(BleDiscovery {
                    address: address.clone(),
                    name: name.clone(),
                    model: BleModel::AgentCore,
                });
                continue;
            }

            let advertises_mlight =
                services.is_some_and(|services| services.contains(&mlight::BLE_SERVICE));
            if advertises_mlight || name.as_deref().is_some_and(mlight::is_bluetooth_name) {
                found.push(BleDiscovery {
                    address,
                    name,
                    model: BleModel::Mlight,
                });
            }
        }
        Ok(found)
    })
}

/// 一次 BLE 连接：把 `Transport` 的同步接口桥接到后台线程里的 btleplug async 调用。
pub struct BleTransport {
    commands: UnboundedSender<Command>,
    lines: Arc<Mutex<Vec<String>>>,
    connected: Arc<AtomicBool>,
    address: String,
    worker: Option<std::thread::JoinHandle<()>>,
}

enum Command {
    /// 写入一整行（调用方已在末尾带 `\n`），结果通过 channel 回传。
    Write(Vec<u8>, SyncSender<Result<(), String>>),
    Shutdown,
}

impl BleTransport {
    /// 连接指定地址（或广播名前缀匹配的第一台）AgentCore-Light。
    ///
    /// `selector` 可以是 `aa:bb:cc:dd:ee:ff`、`ble:aa:bb:...`，或 `name:AgentCore-Light-BLE`。
    pub fn open(selector: &str) -> Result<Self, String> {
        Self::open_with(selector, BleModel::AgentCore.protocol(), "agentcore-ble")
    }

    /// 连接 MLight 蓝牙款（`MLight-1005-*` / `MLight-1007-*`）。
    ///
    /// 连上后会先用 `STATUS` 读身份，再用 `token` 完成`BLE_CLAIM_` / `BLE_AUTH_` 归属校验；
    /// 手接失败直接返回错误，不会把别的蓝牙设备当成灯。
    pub fn open_mlight(selector: &str, token: &str) -> Result<Self, String> {
        let token = token.trim();
        if token.len() != mlight::BLE_TOKEN_LEN || !token.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err("mlight bluetooth token must be 32 hexadecimal characters".to_string());
        }
        Self::open_with(selector, BleProtocol::mlight(token), "mlight-ble")
    }

    fn open_with(selector: &str, protocol: BleProtocol, thread_name: &str) -> Result<Self, String> {
        let selector = selector.trim().to_string();
        let lines = Arc::new(Mutex::new(Vec::new()));
        let connected = Arc::new(AtomicBool::new(false));
        let (ready_tx, ready_rx) = sync_channel::<Result<String, String>>(1);
        let (commands, command_rx) = unbounded_channel();

        let worker_lines = lines.clone();
        let worker_connected = connected.clone();
        let worker = std::thread::Builder::new()
            .name(thread_name.to_string())
            .spawn(move || {
                run_worker(
                    selector,
                    protocol,
                    command_rx,
                    worker_lines,
                    worker_connected,
                    ready_tx,
                )
            })
            .map_err(|error| format!("failed to start BLE worker: {error}"))?;

        let budget = CONNECT_TIMEOUT + SCAN_TIMEOUT + HANDSHAKE_TIMEOUT;
        match ready_rx.recv_timeout(budget) {
            Ok(Ok(address)) => Ok(Self {
                commands,
                lines,
                connected,
                address,
                worker: Some(worker),
            }),
            Ok(Err(error)) => {
                let _ = worker.join();
                Err(error)
            }
            Err(RecvTimeoutError::Timeout) => Err(format!(
                "BLE connection timed out after {} s; the device only advertises while unplugged from USB",
                budget.as_secs()
            )),
            Err(RecvTimeoutError::Disconnected) => Err("BLE worker stopped unexpectedly".to_string()),
        }
    }

    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::Relaxed)
    }
}

impl Transport for BleTransport {
    fn write(&mut self, bytes: &[u8]) -> Result<(), String> {
        if !self.is_connected() {
            return Err(format!("BLE link to {} is down", self.address));
        }
        let (reply_tx, reply_rx) = sync_channel(1);
        self.commands
            .send(Command::Write(bytes.to_vec(), reply_tx))
            .map_err(|_| "BLE worker is gone".to_string())?;
        // 等一次 BLE 写入的确认；`write()` 是同步接口，这里短暂阻塞调用方。
        match reply_rx.recv_timeout(WRITE_TIMEOUT) {
            Ok(result) => result,
            Err(_) => Err("BLE write timed out".to_string()),
        }
    }

    fn describe(&self) -> String {
        format!("ble:{}", self.address)
    }

    fn drain_lines(&mut self) -> Vec<String> {
        self.lines
            .lock()
            .map(|mut lines| std::mem::take(&mut *lines))
            .unwrap_or_default()
    }

    fn is_connected(&self) -> bool {
        BleTransport::is_connected(self)
    }
}

impl Drop for BleTransport {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Shutdown);
        if let Some(worker) = self.worker.take() {
            // 后台线程会在退出前 `disconnect()`；这里等它收尾，避免连接泄漏。
            let _ = worker.join();
        }
    }
}

fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("failed to create BLE runtime: {error}"))
}

async fn first_adapter() -> Result<Adapter, String> {
    let manager = Manager::new()
        .await
        .map_err(|error| format!("Bluetooth is unavailable: {error}"))?;
    let mut adapters = manager
        .adapters()
        .await
        .map_err(|error| format!("failed to list Bluetooth adapters: {error}"))?;
    if adapters.is_empty() {
        return Err("no Bluetooth adapter found".to_string());
    }
    Ok(adapters.remove(0))
}

/// 扫描并连接目标设备，返回 (peripheral, RX 特征, TX 特征, 实际地址)。
async fn connect(
    selector: &str,
    protocol: &BleProtocol,
) -> Result<(Peripheral, Characteristic, Characteristic, String), String> {
    let adapter = first_adapter().await?;

    // 先看 BlueZ 已经认识的设备：设备连上之后就不再广播，只靠扫描是永远扫不到的。
    let known = adapter
        .peripherals()
        .await
        .map_err(|error| format!("failed to list known Bluetooth devices: {error}"))?;
    let mut target = None;
    let mut fallback = None;
    for peripheral in known {
        if !matches_selector(&peripheral, selector, protocol).await {
            continue;
        }
        if advertises(&peripheral, protocol).await {
            target = Some(peripheral);
            break;
        }
        // 系统记着这条链路但广播里没有 service UUID（已连接过的设备常见）：
        // 先当备用，真正连上后特征不存在会被拒绝。
        fallback.get_or_insert(peripheral);
    }
    if target.is_none() {
        target = fallback;
    }
    if let Some(peripheral) = target {
        return connect_peripheral(peripheral, protocol, selector).await;
    }

    adapter
        .start_scan(ScanFilter::default())
        .await
        .map_err(|error| format!("failed to start BLE scan: {error}"))?;

    let deadline = Instant::now() + SCAN_TIMEOUT;
    let mut target = None;
    while Instant::now() < deadline {
        let peripherals = adapter
            .peripherals()
            .await
            .map_err(|error| format!("failed to list BLE peripherals: {error}"))?;
        // 名字匹配可能命中同一台设备的其它广播；优先挑广播了目标 service 的那条。
        let mut fallback = None;
        for peripheral in peripherals {
            if !matches_selector(&peripheral, selector, protocol).await {
                continue;
            }
            if advertises(&peripheral, protocol).await {
                target = Some(peripheral);
                break;
            }
            fallback.get_or_insert(peripheral);
        }
        if target.is_none() {
            target = fallback;
        }
        if target.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    let _ = adapter.stop_scan().await;

    let peripheral = target.ok_or_else(|| {
        format!(
            "{selector} not found in BLE scan; the device stops advertising while USB is plugged in"
        )
    })?;
    connect_peripheral(peripheral, protocol, selector).await
}

/// 设备是否广播了目标服务（名字不可靠时这是唯一的硬证据）。
async fn advertises(peripheral: &Peripheral, protocol: &BleProtocol) -> bool {
    peripheral
        .properties()
        .await
        .ok()
        .flatten()
        .is_some_and(|properties| properties.services.contains(&protocol.service))
}

/// 连接选定的设备、发现服务并订阅 TX。
async fn connect_peripheral(
    peripheral: Peripheral,
    protocol: &BleProtocol,
    selector: &str,
) -> Result<(Peripheral, Characteristic, Characteristic, String), String> {
    peripheral
        .connect_with_timeout(CONNECT_TIMEOUT)
        .await
        .map_err(|error| {
            explain_ble_error(
                protocol.model,
                format!("failed to connect to {selector}: {error}"),
            )
        })?;
    peripheral
        .discover_services_with_timeout(CONNECT_TIMEOUT)
        .await
        .map_err(|error| {
            explain_ble_error(
                protocol.model,
                format!("failed to discover BLE services: {error}"),
            )
        })?;

    let characteristics: BTreeSet<Characteristic> = peripheral.characteristics();
    let find = |uuid: Uuid, role: &str| {
        characteristics
            .iter()
            .find(|characteristic| {
                characteristic.uuid == uuid && characteristic.service_uuid == protocol.service
            })
            .cloned()
            .ok_or_else(|| {
                format!(
                    "device has no {} characteristic ({role})",
                    protocol.model.as_str()
                )
            })
    };
    let rx = find(protocol.rx, "RX/write")?;
    let tx = find(protocol.tx, "TX/notify")?;
    peripheral.subscribe(&tx).await.map_err(|error| {
        explain_ble_error(
            protocol.model,
            format!(
                "failed to subscribe to {} TX: {error}",
                protocol.model.as_str()
            ),
        )
    })?;
    let address = peripheral.address().to_string().to_lowercase();
    Ok((peripheral, rx, tx, address))
}

/// 蓝牙错误补充提示：MLight 蓝牙款的 RX 特征要求加密链路，未配对时写入会失败。
///
/// 厂商上位机会弹“需要加密配对”并引导手动配对；AgentBeacon 不做自己的配对 UI，
/// 这里把系统层错误翻译成一行可执行的提示，写进设备的 `last_error`。
fn explain_ble_error(model: BleModel, error: impl std::fmt::Display) -> String {
    let text = error.to_string();
    let lowered = text.to_lowercase();
    let needs_encryption = model == BleModel::Mlight
        && (lowered.contains("encrypt")
            || lowered.contains("authentic")
            || lowered.contains("unauthorized")
            || lowered.contains("not permitted")
            || lowered.contains("insufficient")
            || text.contains("80650005")
            || text.contains("8065000F"));
    if needs_encryption {
        format!(
            "{text}; the MLight Bluetooth model needs an encrypted link — pair the lamp once in the system Bluetooth settings (Linux: bluetoothctl pair <MAC>)"
        )
    } else {
        text
    }
}

async fn matches_selector(peripheral: &Peripheral, selector: &str, protocol: &BleProtocol) -> bool {
    let selector = selector.trim();
    if let Some(name) = selector.strip_prefix("name:") {
        let name = name.to_lowercase();
        let local = peripheral
            .properties()
            .await
            .ok()
            .flatten()
            .and_then(|properties| properties.local_name.or(properties.advertisement_name))
            .unwrap_or_default()
            .to_lowercase();
        return local.starts_with(&name) || name_matches_model(&local, protocol.model);
    }
    let address = selector
        .strip_prefix("ble:")
        .unwrap_or(selector)
        .to_lowercase();
    peripheral.address().to_string().to_lowercase() == address
}

/// 后台线程：连接、可选的身份/归属握手、订阅通知、按命令写入。
fn run_worker(
    selector: String,
    protocol: BleProtocol,
    mut commands: UnboundedReceiver<Command>,
    lines: Arc<Mutex<Vec<String>>>,
    connected: Arc<AtomicBool>,
    ready: SyncSender<Result<String, String>>,
) {
    let Ok(runtime) = runtime() else {
        let _ = ready.send(Err("failed to create BLE runtime".to_string()));
        return;
    };
    runtime.block_on(async move {
        let (peripheral, rx, tx, address) = match connect(&selector, &protocol).await {
            Ok(parts) => parts,
            Err(error) => {
                let _ = ready.send(Err(error));
                return;
            }
        };
        let mut notifications = match peripheral.notifications().await {
            Ok(stream) => stream,
            Err(error) => {
                let _ = ready.send(Err(format!(
                    "failed to read {} notifications: {error}",
                    protocol.model.as_str()
                )));
                let _ = peripheral.disconnect().await;
                return;
            }
        };

        let chunk_size = write_chunk_size(&peripheral, protocol.model);
        let write_type = write_type(&rx);

        // MLight 蓝牙款：先读身份，再完成归属校验；失败就不当作灯。
        if let BleHandshake::Mlight { token } = &protocol.handshake {
            let mut pending = Vec::new();
            let result = mlight_handshake(
                &peripheral,
                &rx,
                &mut notifications,
                chunk_size,
                write_type,
                token,
                &mut pending,
            )
            .await;
            if let Ok(mut shared) = lines.lock() {
                shared.extend(pending.drain(..));
                if shared.len() > 200 {
                    let excess = shared.len() - 200;
                    shared.drain(..excess);
                }
            }
            if let Err(error) = result {
                let _ = ready.send(Err(explain_ble_error(protocol.model, error)));
                let _ = peripheral.unsubscribe(&tx).await;
                let _ = peripheral.disconnect().await;
                return;
            }
        }

        connected.store(true, Ordering::Relaxed);
        let _ = ready.send(Ok(address));

        let mut buffer = Vec::new();
        // BlueZ 会把同一条通知投递两次；短窗口内的重复行丢掉。
        let mut last_line: Option<(String, Instant)> = None;

        loop {
            tokio::select! {
                command = commands.recv() => match command {
                    None | Some(Command::Shutdown) => break,
                    Some(Command::Write(bytes, reply)) => {
                        let result = write_all(&peripheral, &rx, &bytes, chunk_size, write_type)
                            .await
                            .map_err(|error| explain_ble_error(protocol.model, error));
                        if result.is_err() {
                            connected.store(false, Ordering::Relaxed);
                        }
                        let _ = reply.send(result);
                    }
                },
                notification = notifications.next() => {
                    let Some(notification) = notification else {
                        // 设备断链时通知流会结束。
                        connected.store(false, Ordering::Relaxed);
                        break;
                    };
                    let new_lines = split_lines(&mut buffer, &notification.value);
                    if !new_lines.is_empty() {
                        if let Ok(mut shared) = lines.lock() {
                            shared.extend(new_lines.into_iter().filter(|line| {
                                let duplicate = last_line.as_ref().is_some_and(|(previous, at)| {
                                    previous == line && at.elapsed() < DUPLICATE_WINDOW
                                });
                                if !duplicate {
                                    last_line = Some((line.clone(), Instant::now()));
                                }
                                !duplicate
                            }));
                            if shared.len() > 200 {
                                let excess = shared.len() - 200;
                                shared.drain(..excess);
                            }
                        }
                    }
                }
            }
        }

        connected.store(false, Ordering::Relaxed);
        let _ = peripheral.unsubscribe(&tx).await;
        let _ = peripheral.disconnect().await;
    });
}

/// MLight 蓝牙款的连接后握手：`STATUS` 读身份 → `BLE_CLAIM_` / `BLE_AUTH_`。
///
/// 与厂商 Windows / macOS 上位机一致：
/// * 身份行必须包含型号标识且 `RMT=READY`、`BLE_MAC` 合法，否则拒绝下发任何命令；
/// * 先尝试 `BLE_CLAIM_<token>`（首次认领），设备回 `ERR BLE_OWNER` 时再试
///   `BLE_AUTH_<token>`（已属于本机）；两者都只接受 `OK BLE_CLAIM` / `OK BLE_AUTH`；
/// * 设备回 `ERR BLE_...` 时直接把错误码当作失败原因，交给 actor 重试/退避。
#[allow(clippy::too_many_arguments)]
async fn mlight_handshake(
    peripheral: &Peripheral,
    rx: &Characteristic,
    notifications: &mut (impl Stream<Item = ValueNotification> + Unpin),
    chunk_size: usize,
    write_type: WriteType,
    token: &str,
    pending: &mut Vec<String>,
) -> Result<mlight::MlightStatus, String> {
    let mut buffer = Vec::new();
    handshake_write(peripheral, rx, b"STATUS\n", chunk_size, write_type).await?;

    let deadline = Instant::now() + Duration::from_millis(mlight::BLE_IDENTITY_TIMEOUT_MS);
    let mut identity = None;
    while Instant::now() < deadline {
        let next = tokio::time::timeout(Duration::from_millis(200), notifications.next()).await;
        let lines = match next {
            Ok(Some(notification)) => split_lines(&mut buffer, &notification.value),
            Ok(None) => return Err("BLE link closed during the MLight identity query".to_string()),
            Err(_) => continue,
        };
        for line in lines {
            if let Some(status) = mlight::parse_status(&line) {
                identity = Some(status);
            }
            pending.push(line);
        }
        if identity.is_some() {
            break;
        }
    }
    let identity = identity.ok_or_else(|| {
        "BLE_IDENTITY: device did not report a valid 1005/1007 identity; no light commands were sent"
            .to_string()
    })?;

    let attempts = [mlight::claim_command(token), mlight::auth_command(token)];

    let mut last_error = None;
    for (index, command) in attempts.iter().enumerate() {
        handshake_write(
            peripheral,
            rx,
            format!("{command}\n").as_bytes(),
            chunk_size,
            write_type,
        )
        .await?;
        match wait_for_auth_reply(notifications, &mut buffer, pending).await {
            AuthReply::Ok => return Ok(identity),
            AuthReply::Error(code) => {
                last_error = Some(code.clone());
                // 设备已属于本机时 CLAIM 会回 ERR BLE_OWNER，改用 AUTH 再试一次。
                if code == "BLE_OWNER" && index + 1 < attempts.len() {
                    continue;
                }
                break;
            }
        }
    }
    Err(format!(
        "BLE_AUTH: {}",
        last_error.unwrap_or_else(|| "device rejected the bluetooth token".to_string())
    ))
}

enum AuthReply {
    Ok,
    Error(String),
}

async fn wait_for_auth_reply(
    notifications: &mut (impl Stream<Item = ValueNotification> + Unpin),
    buffer: &mut Vec<u8>,
    pending: &mut Vec<String>,
) -> AuthReply {
    let deadline = Instant::now() + Duration::from_millis(mlight::BLE_AUTH_TIMEOUT_MS);
    while Instant::now() < deadline {
        let next = tokio::time::timeout(Duration::from_millis(200), notifications.next()).await;
        let lines = match next {
            Ok(Some(notification)) => split_lines(buffer, &notification.value),
            Ok(None) => return AuthReply::Error("BLE_DISCONNECTED".to_string()),
            Err(_) => continue,
        };
        for line in lines {
            let trimmed = line.trim();
            if trimmed == "OK BLE_CLAIM" || trimmed == "OK BLE_AUTH" {
                pending.push(line);
                return AuthReply::Ok;
            }
            if let Some(code) = trimmed.strip_prefix("ERR ") {
                if code.starts_with("BLE_") {
                    let code = code.to_string();
                    pending.push(line);
                    return AuthReply::Error(code);
                }
            }
            pending.push(line);
        }
    }
    AuthReply::Error("BLE_AUTH_TIMEOUT".to_string())
}

/// 握手写入的统一时限：系统弹配对窗口时不能无限等下去。
const HANDSHAKE_WRITE_TIMEOUT: Duration = Duration::from_secs(5);

fn write_chunk_size(peripheral: &Peripheral, model: BleModel) -> usize {
    // MLight 厂商实现固定按 20 字节分片（不依赖协商后的 MTU），这里与其保持一致。
    if model == BleModel::Mlight {
        return DEFAULT_CHUNK;
    }
    // `mtu()` 在部分平台连上之前是 0；默认按 20 字节分片。
    let mtu = usize::from(peripheral.mtu());
    if mtu > DEFAULT_CHUNK + 3 {
        mtu - 3
    } else {
        DEFAULT_CHUNK
    }
}

fn write_type(characteristic: &Characteristic) -> WriteType {
    if characteristic
        .properties
        .contains(CharPropFlags::WRITE_WITHOUT_RESPONSE)
    {
        WriteType::WithoutResponse
    } else {
        // 链路不支持无响应写时降级为带响应写（协议文档 §2.3）。
        WriteType::WithResponse
    }
}

async fn write_all(
    peripheral: &Peripheral,
    characteristic: &Characteristic,
    bytes: &[u8],
    chunk_size: usize,
    write_type: WriteType,
) -> Result<(), String> {
    for chunk in bytes.chunks(chunk_size.max(1)) {
        peripheral
            .write(characteristic, chunk, write_type)
            .await
            .map_err(|error| format!("BLE write failed: {error}"))?;
        if write_type == WriteType::WithResponse {
            // 带响应写需要给设备留一点处理时间。
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
    Ok(())
}

/// 握手阶段的一次写入：带 5 秒上限，避免系统配对窗口把 actor 卡死。
async fn handshake_write(
    peripheral: &Peripheral,
    characteristic: &Characteristic,
    bytes: &[u8],
    chunk_size: usize,
    write_type: WriteType,
) -> Result<(), String> {
    tokio::time::timeout(
        HANDSHAKE_WRITE_TIMEOUT,
        write_all(peripheral, characteristic, bytes, chunk_size, write_type),
    )
    .await
    .map_err(|_| {
        "BLE write timed out after 5 s; if the system is asking to pair the lamp, confirm the prompt"
            .to_string()
    })?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nus_uuids_match_the_protocol_document() {
        assert_eq!(
            NUS_SERVICE.to_string(),
            "6e400001-b5a3-f393-e0a9-e50e24dcca9e"
        );
        assert_eq!(NUS_RX.to_string(), "6e400002-b5a3-f393-e0a9-e50e24dcca9e");
        assert_eq!(NUS_TX.to_string(), "6e400003-b5a3-f393-e0a9-e50e24dcca9e");
    }

    #[test]
    fn recognises_device_names() {
        assert!(name_matches("AgentCore-Light-BLE"));
        assert!(name_matches("agentcore-light-desk"));
        assert!(name_matches("AgentCore-Halo-BLE"));
        assert!(!name_matches("Mi Band"));
        assert!(!name_matches(""));
    }

    #[test]
    fn advertised_name_maps_to_a_profile() {
        assert_eq!(
            profile_for_name("AgentCore-Halo-BLE"),
            Some(DeviceProfile::AgentCoreHalo)
        );
        assert_eq!(
            profile_for_name("AgentCore-Light-BLE"),
            Some(DeviceProfile::AgentCore)
        );
        assert_eq!(profile_for_name("Some speaker"), None);
    }

    #[test]
    fn skips_the_classic_advertisement_of_the_same_device() {
        // 实测：经典蓝牙那条正好叫 AgentCore-Light，连上也没有 NUS 特征。
        assert!(!looks_like_ble(Some("AgentCore-Light"), false));
        assert!(looks_like_ble(Some("AgentCore-Light-BLE"), false));
        assert!(looks_like_ble(Some("AgentCore-Light-Desk"), false));
        assert!(looks_like_ble(Some("AgentCore-Light"), true));
        assert!(!looks_like_ble(Some("Mi Band"), false));
        assert!(!looks_like_ble(None, false));
    }

    #[test]
    fn mlight_uuids_and_names_match_the_protocol() {
        assert_eq!(
            mlight::BLE_SERVICE.to_string(),
            "8f2d1007-7e8f-4e45-9a54-a804eb761600"
        );
        assert_eq!(
            mlight::BLE_RX.to_string(),
            "8f2d2007-7e8f-4e45-9a54-a804eb761600"
        );
        assert_eq!(
            mlight::BLE_TX.to_string(),
            "8f2d3007-7e8f-4e45-9a54-a804eb761600"
        );
        assert!(name_matches_model("MLight-1005-3F2A", BleModel::Mlight));
        assert!(name_matches_model("mlight-1007-1a2b", BleModel::Mlight));
        assert!(!name_matches_model("MLight-1005-3F2A", BleModel::AgentCore));
        assert!(!name_matches_model("AgentCore-Light-BLE", BleModel::Mlight));
    }

    #[test]
    fn mlight_names_map_to_three_or_single_led_profiles() {
        assert_eq!(
            mlight_profile_for_name("MLight-1005-3F2A"),
            Some(DeviceProfile::Mlight3Led)
        );
        assert_eq!(
            mlight_profile_for_name("MLight-1007-3F2A"),
            Some(DeviceProfile::MlightSingle)
        );
        assert_eq!(mlight_profile_for_name("MLight"), None);
        assert_eq!(
            BleModel::Mlight.profile(Some("MLight-1007-3F2A")),
            DeviceProfile::MlightSingle
        );
        // 名字被系统截断/丢失时按三灯珠处理，与 USB 款的默认一致。
        assert_eq!(BleModel::Mlight.profile(None), DeviceProfile::Mlight3Led);
    }

    #[tokio::test]
    async fn mlight_auth_replies_are_parsed() {
        fn notification(text: &str) -> ValueNotification {
            ValueNotification {
                uuid: mlight::BLE_TX,
                service_uuid: mlight::BLE_SERVICE,
                value: text.as_bytes().to_vec(),
            }
        }

        let mut buffer = Vec::new();
        let mut pending = Vec::new();
        let mut ok = futures_util::stream::iter([notification("OK BLE_CLAIM\n")]);
        assert!(matches!(
            wait_for_auth_reply(&mut ok, &mut buffer, &mut pending).await,
            AuthReply::Ok
        ));

        let mut err = futures_util::stream::iter([notification("ERR BLE_OWNER\n")]);
        match wait_for_auth_reply(&mut err, &mut buffer, &mut pending).await {
            AuthReply::Error(code) => assert_eq!(code, "BLE_OWNER"),
            AuthReply::Ok => panic!("ERR 行不应被当作成功"),
        }
        assert!(pending.iter().any(|line| line == "OK BLE_CLAIM"));
    }

    #[test]
    fn encryption_errors_get_a_pairing_hint() {
        let hint = explain_ble_error(
            BleModel::Mlight,
            "failed to connect: GATT error: Insufficient Authentication",
        );
        assert!(hint.contains("bluetoothctl pair"), "{hint}");

        // AgentCore 没有加密要求，不要乱加提示。
        let plain = explain_ble_error(
            BleModel::AgentCore,
            "failed to connect: GATT error: Insufficient Authentication",
        );
        assert!(!plain.contains("bluetoothctl pair"), "{plain}");
    }

    #[test]
    fn device_id_is_address_scoped() {
        let discovery = BleDiscovery {
            address: "AA:BB:CC:DD:EE:FF".to_string(),
            name: Some("AgentCore-Light-BLE".to_string()),
            model: BleModel::AgentCore,
        };
        assert_eq!(discovery.device_id(), "ble:aa:bb:cc:dd:ee:ff");
        assert_eq!(discovery.profile(), DeviceProfile::AgentCore);

        let mlight = BleDiscovery {
            address: "AA:BB:CC:DD:EE:01".to_string(),
            name: Some("MLight-1005-EE01".to_string()),
            model: BleModel::Mlight,
        };
        assert_eq!(mlight.device_id(), "ble:aa:bb:cc:dd:ee:01");
        assert_eq!(mlight.profile(), DeviceProfile::Mlight3Led);
    }

    #[test]
    fn scan_without_bluetooth_reports_an_error_instead_of_panicking() {
        // 无蓝牙适配器的环境（CI）应当返回 Err。
        match scan(Duration::from_millis(100)) {
            Ok(devices) => {
                for device in devices {
                    let known = device
                        .name
                        .as_deref()
                        .is_some_and(|name| name_matches_model(name, device.model));
                    assert!(known, "只有能识别的蓝牙灯才会被返回：{device:?}");
                }
            }
            Err(error) => assert!(!error.is_empty()),
        }
    }
}
