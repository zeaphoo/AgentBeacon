//! 诊断工具：连接蓝牙款 MLight（`MLight-1005-*` / `MLight-1007-*`）。
//!
//! 连接时会自动完成 `STATUS` 身份查询与 `BLE_CLAIM_` / `BLE_AUTH_` 归属校验，
//! 然后把身份行与 `OK`/`ERR` 应答打印出来，最后闪一下绿灯。
//!
//! ```bash
//! cargo run -p agent-beacon-lights --example mlight_ble -- AA:BB:CC:DD:EE:FF
//! cargo run -p agent-beacon-lights --example mlight_ble -- name:MLight-1005-3F2A <32-hex-token>
//! ```
//!
//! 不给令牌时现场生成一个：**如果灯已经属于本机，随机令牌会收到 `ERR BLE_OWNER`**，
//! 这时请把服务配置里的 `mlight.bluetooth_token` 传进来，或长按灯的蓝牙键清除归属。
//!
//! 设备插着 USB 时不广播，用之前先拔线（也是它出现在系统蓝牙列表里的前提）。

use std::thread::sleep;
use std::time::Duration;

use agent_beacon_lights::transport::Transport;

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(selector) = args.next() else {
        eprintln!("usage: mlight_ble <address|name:MLight-1005-XXXX> [32-hex-token]");
        std::process::exit(2);
    };
    let token = args
        .next()
        .unwrap_or_else(agent_beacon_lights::mlight::new_bluetooth_token);

    let mut transport = match agent_beacon_lights::ble::BleTransport::open_mlight(&selector, &token)
    {
        Ok(transport) => transport,
        Err(error) => {
            eprintln!("connect failed: {error}");
            std::process::exit(1);
        }
    };
    println!("connected: {}", transport.describe());

    for line in transport.drain_lines() {
        println!("< {line}");
    }

    for command in ["OFF", "GREEN_ON", "YELLOW_BREATH"] {
        let bytes = agent_beacon_lights::mlight::encode(command)
            .expect("example commands must be whitelisted");
        if let Err(error) = transport.write(&bytes) {
            eprintln!("write {command} failed: {error}");
            std::process::exit(1);
        }
        println!("> {command}");
        sleep(Duration::from_millis(400));
        for line in transport.drain_lines() {
            println!("< {line}");
        }
    }

    sleep(Duration::from_millis(600));
    for line in transport.drain_lines() {
        println!("< {line}");
    }
}
