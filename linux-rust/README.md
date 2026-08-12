# LibrePods Rust library

This package exposes LibrePods' Linux Bluetooth and AACP implementation as a
Rust library. The default feature set is headless: depending on the crate does
not compile or start the LibrePods GUI, tray, or media integration.

日本語のライブラリ仕様は [LIBRARY_SPEC.ja.md](LIBRARY_SPEC.ja.md) を参照してください。

## Dependency

From a neighboring checkout:

```toml
[dependencies]
librepods = { path = "../librepods/linux-rust" }
```

From the LibrePods fork after its `linux/rust` branch has been pushed:

```toml
[dependencies]
librepods = { git = "https://github.com/4rna-y/librepods.git", branch = "linux/rust" }
```

## AACP

The manager can be imported through either the stable crate-root facade or the
Bluetooth module path:

```rust
use librepods::{AACPManager, ControlCommandIdentifiers};

fn main() {
    let _manager = AACPManager::new();
    let _listening_mode = ControlCommandIdentifiers::ListeningMode;
}
```

Connection and commands are asynchronous and require a Tokio runtime:

```rust,no_run
use librepods::{AACPManager, Address, ControlCommandIdentifiers};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let address: Address = "00:11:22:33:44:55".parse()?;
    let mut manager = AACPManager::new();

    manager.connect(address).await?;
    manager.send_handshake().await?;
    manager.send_set_feature_flags_packet().await?;
    manager.send_notification_request().await?;
    manager
        .send_control_command(ControlCommandIdentifiers::ListeningMode, &[0x02])
        .await?;

    Ok(())
}
```

Build the existing desktop application explicitly:

```bash
cargo build --features application --bin librepods
```

LibrePods remains distributed under the repository's existing license terms;
see the root `LICENSE` and `README.md` files.
